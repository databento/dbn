//! The [`RecordBuf`] struct for owning a DBN record of a dynamic type.
//!
//! `RecordBuf` is a stack-allocated buffer that can hold any DBN record type. It
//! provides owned, dynamically-typed storage for records, complementing
//! [`RecordRef`] (borrowed, dynamic) and concrete types like [`MboMsg`](crate::MboMsg)
//! (owned, static).
//!
//! A `RecordBuf` always holds a valid record. Use `Option<RecordBuf>` where absence
//! is needed.
//!
//! The const-generic parameter `CAP` controls the maximum record size the buffer can
//! hold. It defaults to [`MAX_RECORD_LEN`], which fits any current DBN record type. The
//! header type parameter `H` defaults to [`RecordHeader`] for v1-v3 records; v4 records
//! use [`v4::RecordHeader`].
//!
//! # When to use which type
//!
//! - [`RecordRef`]: borrowing a record of unknown type (zero-copy)
//! - [`RecordBuf`]: owning a record of unknown type (stack-allocated)
//! - [`RecordEnum`](crate::RecordEnum) / [`RecordRefEnum`](crate::RecordRefEnum): exhaustive pattern matching
//!   over all known record types
//! - Concrete types (`MboMsg`, `TradeMsg`, etc.): when the type is known at compile time

use std::{fmt::Debug, hash, io::IoSlice, mem};

use crate::{
    record::{HasRType, Record, RecordHeader, RecordHeaderKind},
    rtype_dispatch, v4, RType, RecordMut, RecordRef, RecordRefMut, MAX_RECORD_LEN,
};

/// An owned buffer that holds a DBN record of a dynamic type.
///
/// The const-generic parameter `CAP` controls the byte capacity of the buffer,
/// defaulting to [`MAX_RECORD_LEN`]. The header type `H` defaults to [`RecordHeader`].
/// A `RecordBuf` always contains a valid record; use `Option<RecordBuf>` to represent
/// the absence of a record.
///
/// # Examples
/// ```
/// use dbn::{MboMsg, RecordBuf, RecordRef, TradeMsg};
///
/// let mbo = MboMsg::default();
/// let buf: RecordBuf = RecordBuf::from(mbo);
///
/// assert!(buf.has::<MboMsg>());
/// assert!(!buf.has::<TradeMsg>());
///
/// if let Some(mbo) = buf.get::<MboMsg>() {
///     println!("{mbo:?}");
/// }
/// ```
// TODO: once `generic_const_exprs` stabilizes, replace the union with
// `NonZeroU8 + [u8; CAP - 1]` for niche optimization on `Option<RecordBuf>`.
#[derive(Clone)]
#[cfg_attr(feature = "trivial_copy", derive(Copy))]
#[repr(align(8))]
pub struct RecordBuf<const CAP: usize = MAX_RECORD_LEN, H: RecordHeaderKind = RecordHeader>(
    Repr<CAP, H>,
);

#[derive(Clone, Copy)]
union Repr<const CAP: usize, H: RecordHeaderKind> {
    hd: H,
    buf: [u8; CAP],
}

impl<const CAP: usize, H: RecordHeaderKind> RecordBuf<CAP, H> {
    /// Returns the compile-time capacity of the buffer, i.e. the size of the largest
    /// record it can hold.
    pub const fn capacity() -> usize {
        CAP
    }

    /// Returns an immutable reference to the record as a [`RecordRef`].
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordBuf, RecordRef};
    ///
    /// let buf: RecordBuf = RecordBuf::from(MboMsg::default());
    /// let rec_ref: RecordRef = buf.as_rec_ref();
    /// assert!(rec_ref.has::<MboMsg>());
    /// ```
    pub fn as_rec_ref(&self) -> RecordRef<'_, H> {
        // SAFETY: `RecordBuf` always holds a valid record with a valid header.
        unsafe { RecordRef::new(self.as_ref()) }
    }

    /// Returns a mutable reference to the record as a [`RecordRefMut`].
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordBuf, RecordRefMut};
    ///
    /// let mut buf: RecordBuf = RecordBuf::from(MboMsg::default());
    /// let mut rec_mut: RecordRefMut = buf.as_rec_ref_mut();
    /// rec_mut.get_mut::<MboMsg>().unwrap().order_id = 99;
    /// assert_eq!(buf.get::<MboMsg>().unwrap().order_id, 99);
    /// ```
    pub fn as_rec_ref_mut(&mut self) -> RecordRefMut<'_, H> {
        // SAFETY: `RecordBuf` always holds a valid record with a valid header.
        unsafe { RecordRefMut::new(self.raw_buf_mut()) }
    }

    /// Upgrades the record from type `F` to type `T` in place.
    ///
    /// # Errors
    /// This function returns an error if the buffer doesn't contain a record of type `F`.
    ///
    /// # Examples
    /// ```
    /// use dbn::{v1, v3, RecordBuf};
    ///
    /// let def = v1::InstrumentDefMsg::default();
    /// let mut buf: RecordBuf = RecordBuf::from(def);
    /// buf.upgrade::<v1::InstrumentDefMsg, v3::InstrumentDefMsg>().unwrap();
    /// assert!(buf.has::<v3::InstrumentDefMsg>());
    /// ```
    pub fn upgrade<F, T>(&mut self) -> crate::Result<()>
    where
        F: HasRType<Header = H>,
        T: HasRType<Header = H>,
        T: for<'a> From<&'a F>,
    {
        let upgraded = T::from(self.try_get::<F>()?);
        self.set(upgraded);
        Ok(())
    }

    /// Copies the given record into the buffer, replacing any previous contents.
    ///
    /// The buffer receives only `T`'s own bytes, so its header length becomes
    /// `size_of::<T>()`. A copy of a DBN version 4 base struct whose header describes
    /// extensions becomes a base-only record. To keep the extensions, copy from a
    /// [`v4::ResolvedRef`], [`v4::Ref`] or [`RecordRef`] with [`TryFrom`].
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordBuf, TradeMsg};
    ///
    /// let mbo = MboMsg::default();
    /// let mut buf: RecordBuf = RecordBuf::from(mbo);
    /// assert!(buf.has::<MboMsg>());
    ///
    /// let trade = TradeMsg::default();
    /// buf.set(trade);
    /// assert!(buf.has::<TradeMsg>());
    /// ```
    pub fn set<T>(&mut self, other: T)
    where
        T: HasRType<Header = H>,
    {
        const {
            assert!(
                mem::size_of::<T>() <= CAP,
                "record size exceeds buffer capacity",
            );
        }
        let bytes = other.as_ref();
        // SAFETY: `bytes` is `T`'s own bytes and the compile-time assert guarantees
        // `size_of::<T>() <= CAP`, so the buffer holds the whole copy its header
        // describes.
        unsafe {
            self.0.buf[..bytes.len()].copy_from_slice(bytes);
            self.0.buf[bytes.len()..].fill(0);
            self.0.hd.rewrite_record_size(bytes.len());
        }
    }

    /// Returns `true` if the buffer holds a record of type `T`.
    pub fn has<T: HasRType<Header = H>>(&self) -> bool {
        T::has_rtype(self.header().raw_rtype())
    }

    /// Returns a reference to the inner record of type `T`, or `None` if the buffer
    /// holds a different record type.
    ///
    /// # Panics
    /// This function panics if the rtype matches `T` but the encoded length is less
    /// than the size of `T`. Use [`try_get()`](Self::try_get) to handle this gracefully.
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordBuf};
    ///
    /// let mbo = MboMsg::default();
    /// let buf: RecordBuf = RecordBuf::from(mbo);
    ///
    /// if let Some(rec) = buf.get::<MboMsg>() {
    ///     println!("{rec:?}");
    /// }
    /// ```
    pub fn get<T: HasRType<Header = H>>(&self) -> Option<&T> {
        if self.has::<T>() {
            assert!(
                self.header().record_size() >= mem::size_of::<T>(),
                "Malformed `{}` record: expected length of at least {} bytes, found {} bytes. \
                Confirm the DBN version in the Metadata header and the version upgrade policy",
                std::any::type_name::<T>(),
                mem::size_of::<T>(),
                self.header().record_size()
            );
            // SAFETY: checked rtype and size. `Repr` is a union starting at the same
            // address, and `RecordBuf` is aligned to 8 bytes.
            Some(unsafe { std::mem::transmute::<&Repr<CAP, H>, &T>(&self.0) })
        } else {
            None
        }
    }

    /// Returns a mutable reference to the inner record of type `T`, or `None` if the
    /// buffer holds a different record type.
    ///
    /// # Panics
    /// This function panics if the rtype matches `T` but the encoded length is less
    /// than the size of `T`. Use [`try_get_mut()`](Self::try_get_mut) to handle this
    /// gracefully.
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordBuf};
    ///
    /// let mut buf: RecordBuf = RecordBuf::from(MboMsg::default());
    /// buf.get_mut::<MboMsg>().unwrap().order_id = 42;
    /// assert_eq!(buf.get::<MboMsg>().unwrap().order_id, 42);
    /// ```
    pub fn get_mut<T: HasRType<Header = H>>(&mut self) -> Option<&mut T> {
        if self.has::<T>() {
            assert!(
                self.header().record_size() >= mem::size_of::<T>(),
                "Malformed `{}` record: expected length of at least {} bytes, found {} bytes. \
                Confirm the DBN version in the Metadata header and the version upgrade policy",
                std::any::type_name::<T>(),
                mem::size_of::<T>(),
                self.header().record_size()
            );
            // SAFETY: checked rtype and size.
            Some(unsafe { std::mem::transmute::<&mut Repr<CAP, H>, &mut T>(&mut self.0) })
        } else {
            None
        }
    }

    /// Like [`get()`](Self::get), but returns an error instead of panicking when the
    /// rtype matches but the length is insufficient.
    ///
    /// # Errors
    /// This function returns an error if the buffer doesn't hold a `T`, or if the rtype
    /// matches but the length is too short (e.g. an older version of the record).
    ///
    /// # Examples
    /// ```
    /// use dbn::{v1, v3, RecordBuf};
    ///
    /// let def = v1::InstrumentDefMsg::default();
    /// let buf: RecordBuf = RecordBuf::from(def);
    ///
    /// // v1 is too short for v3
    /// assert!(buf.try_get::<v3::InstrumentDefMsg>().is_err());
    /// // v1 works
    /// buf.try_get::<v1::InstrumentDefMsg>().unwrap();
    /// ```
    pub fn try_get<T: HasRType<Header = H>>(&self) -> crate::Result<&T> {
        if self.has::<T>() {
            if self.header().record_size() >= mem::size_of::<T>() {
                // SAFETY: checked rtype and size.
                Ok(unsafe { std::mem::transmute::<&Repr<CAP, H>, &T>(&self.0) })
            } else {
                Err(crate::Error::conversion::<T>(format_args!(
                    "{:?} has insufficient length, may be an earlier version of this record",
                    self.header()
                )))
            }
        } else {
            Err(crate::Error::conversion::<T>(format_args!(
                "{:?} has incorrect rtype",
                self.header()
            )))
        }
    }

    /// Like [`get_mut()`](Self::get_mut), but returns an error instead of panicking when
    /// the rtype matches but the length is insufficient.
    ///
    /// # Errors
    /// This function returns an error if the buffer doesn't hold a `T`, or if the rtype
    /// matches but the length is too short.
    pub fn try_get_mut<T: HasRType<Header = H>>(&mut self) -> crate::Result<&mut T> {
        if self.has::<T>() {
            if self.header().record_size() >= mem::size_of::<T>() {
                // SAFETY: checked rtype and size.
                Ok(unsafe { std::mem::transmute::<&mut Repr<CAP, H>, &mut T>(&mut self.0) })
            } else {
                Err(crate::Error::conversion::<T>(format_args!(
                    "{:?} has insufficient length, may be an earlier version of this record",
                    self.header()
                )))
            }
        } else {
            Err(crate::Error::conversion::<T>(format_args!(
                "{:?} has incorrect rtype",
                self.header()
            )))
        }
    }

    /// Returns a reference to the inner record of type `T` without checking the rtype.
    ///
    /// For a safe alternative, see [`get()`](Self::get).
    ///
    /// # Safety
    /// The caller must ensure the buffer holds a record of type `T`.
    pub unsafe fn get_unchecked<T: HasRType<Header = H>>(&self) -> &T {
        debug_assert!(self.header().record_size() >= mem::size_of::<T>());
        // SAFETY: caller guarantees the buffer holds a `T`; `debug_assert` checks size.
        // Union field access and raw pointer dereference.
        self.0.buf.as_ptr().cast::<T>().as_ref().unwrap_unchecked()
    }

    /// Returns a mutable reference to the inner record of type `T` without checking the
    /// rtype.
    ///
    /// For a safe alternative, see [`get_mut()`](Self::get_mut).
    ///
    /// # Safety
    /// The caller must ensure the buffer holds a record of type `T`.
    pub unsafe fn get_unchecked_mut<T: HasRType<Header = H>>(&mut self) -> &mut T {
        debug_assert!(self.header().record_size() >= mem::size_of::<T>());
        // SAFETY: caller guarantees the buffer holds a `T`; `debug_assert` checks size.
        // Union field access and raw pointer dereference.
        self.0
            .buf
            .as_mut_ptr()
            .cast::<T>()
            .as_mut()
            .unwrap_unchecked()
    }

    /// Returns a reference to the common record header at the start of every record.
    pub fn header(&self) -> &H {
        // SAFETY: `RecordBuf` always holds a valid record. The `hd` field of the union
        // is always valid because every record starts with a header.
        unsafe { &self.0.hd }
    }

    /// Returns a mutable slice of the full buffer (`CAP` bytes), suitable for use as a
    /// raw write target (e.g. reading record bytes directly from a decoder). After writing,
    /// the caller must ensure the header's `length` field correctly reflects the record size.
    pub fn raw_buf_mut(&mut self) -> &mut [u8; CAP] {
        // SAFETY: the union's `buf` field covers the full `CAP` bytes.
        unsafe { &mut self.0.buf }
    }
}

impl<const CAP: usize> RecordBuf<CAP, RecordHeader> {
    /// Returns a [`crate::RecordRefEnum`] for exhaustive pattern matching.
    ///
    /// # Errors
    /// Returns an error if the rtype does not correspond to any known DBN record type.
    pub fn as_enum(&self) -> crate::Result<crate::RecordRefEnum<'_>> {
        crate::RecordRefEnum::try_from(self.as_rec_ref())
    }
}

impl<const CAP: usize> Record for RecordBuf<CAP, RecordHeader> {
    type Header = RecordHeader;

    fn record_size(&self) -> usize {
        self.header().record_size()
    }

    fn rtype(&self) -> crate::Result<crate::RType> {
        self.header().rtype()
    }

    fn raw_rtype(&self) -> u16 {
        self.header().rtype as u16
    }

    fn publisher_id(&self) -> u16 {
        self.header().publisher_id
    }

    fn publisher(&self) -> crate::Result<crate::Publisher> {
        self.header().publisher()
    }

    fn instrument_id(&self) -> u64 {
        self.header().instrument_id as u64
    }

    fn raw_ts_event(&self) -> u64 {
        self.header().ts_event
    }

    fn raw_index_ts(&self) -> u64 {
        fn raw_index_ts<T: HasRType>(t: &T) -> u64 {
            t.raw_index_ts()
        }
        // An unrecognized rtype falls back to `ts_event`. Checking up front avoids the
        // conversion error the dispatch allocates for it and this would discard.
        if RType::try_from(self.header().rtype).is_err() {
            return self.header().ts_event;
        }
        rtype_dispatch!(self, raw_index_ts()).unwrap_or_else(|_| self.header().ts_event)
    }
}

impl<const CAP: usize> RecordMut for RecordBuf<CAP, RecordHeader> {
    fn header_mut(&mut self) -> &mut RecordHeader {
        // SAFETY: same as `header()`.
        unsafe { &mut self.0.hd }
    }
}

impl<const CAP: usize> Record for RecordBuf<CAP, crate::v4::RecordHeader> {
    type Header = crate::v4::RecordHeader;

    fn record_size(&self) -> usize {
        self.header().record_size()
    }

    fn rtype(&self) -> crate::Result<crate::RType> {
        self.header().rtype()
    }

    fn raw_rtype(&self) -> u16 {
        self.header().rtype
    }

    fn publisher_id(&self) -> u16 {
        self.header().publisher_id
    }

    fn publisher(&self) -> crate::Result<crate::Publisher> {
        self.header().publisher()
    }

    fn instrument_id(&self) -> u64 {
        self.header().instrument_id
    }

    fn raw_ts_event(&self) -> u64 {
        self.header().ts_event
    }

    fn raw_index_ts(&self) -> u64 {
        fn raw_index_ts<T: HasRType>(t: &T) -> u64 {
            t.raw_index_ts()
        }
        crate::macros::v4_rtype_dispatch!(self, raw_index_ts()).unwrap_or(self.header().ts_event)
    }
}

impl<const CAP: usize> RecordMut for RecordBuf<CAP, crate::v4::RecordHeader> {
    fn header_mut(&mut self) -> &mut crate::v4::RecordHeader {
        // SAFETY: same as `header()`.
        unsafe { &mut self.0.hd }
    }
}

impl<const CAP: usize, H: RecordHeaderKind> AsRef<[u8]> for RecordBuf<CAP, H> {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: `buf` is always fully initialized (every constructor writes all bytes).
        // `record_size()` comes from the header `length` field, which `raw_buf_mut()` lets
        // safe code set beyond the buffer, so it's clamped to `CAP`.
        unsafe {
            std::slice::from_raw_parts(self.0.buf.as_ptr(), self.header().record_size().min(CAP))
        }
    }
}

impl<T, const CAP: usize> From<T> for RecordBuf<CAP, T::Header>
where
    T: HasRType,
{
    /// Creates a `RecordBuf` by copying the record into the buffer. The record type `T`
    /// must fit within `CAP`; this is enforced at compile time. Like
    /// [`set()`](RecordBuf::set), the buffer's header length becomes `size_of::<T>()`.
    fn from(value: T) -> Self {
        let mut buf = Self(Repr { buf: [0u8; CAP] });
        buf.set(value);
        buf
    }
}

impl<'a, const CAP: usize, H: RecordHeaderKind> From<&'a RecordBuf<CAP, H>> for IoSlice<'a> {
    fn from(rec: &'a RecordBuf<CAP, H>) -> Self {
        Self::new(rec.as_ref())
    }
}

impl<const A: usize, const B: usize, H: RecordHeaderKind> PartialEq<RecordBuf<B, H>>
    for RecordBuf<A, H>
{
    fn eq(&self, other: &RecordBuf<B, H>) -> bool {
        self.as_ref() == other.as_ref()
    }
}

impl<const CAP: usize, H: RecordHeaderKind> Eq for RecordBuf<CAP, H> {}

impl<const CAP: usize, H: RecordHeaderKind> hash::Hash for RecordBuf<CAP, H> {
    fn hash<S: hash::Hasher>(&self, state: &mut S) {
        self.as_ref().hash(state);
    }
}

impl<const CAP: usize, H: RecordHeaderKind> PartialEq<RecordRef<'_, H>> for RecordBuf<CAP, H> {
    fn eq(&self, other: &RecordRef<'_, H>) -> bool {
        *self.as_ref() == *other.as_ref()
    }
}

impl<const CAP: usize, H: RecordHeaderKind> PartialEq<RecordRefMut<'_, H>> for RecordBuf<CAP, H> {
    fn eq(&self, other: &RecordRefMut<'_, H>) -> bool {
        *self.as_ref() == *other.as_ref()
    }
}

impl<const CAP: usize> Debug for RecordBuf<CAP, RecordHeader> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn fmt_rec<T: HasRType + Debug>(t: &T, debug: &mut std::fmt::DebugStruct) {
            debug.field("buf", &t);
        }
        let mut debug = f.debug_struct("RecordBuf");
        match rtype_dispatch!(self, fmt_rec(&mut debug)) {
            Ok(_) => debug.finish(),
            Err(_) => debug.field("hd", self.header()).finish_non_exhaustive(),
        }
    }
}

impl<const CAP: usize> Debug for RecordBuf<CAP, crate::v4::RecordHeader> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn fmt_rec<T: HasRType + Debug>(t: &T, debug: &mut std::fmt::DebugStruct) {
            debug.field("buf", &t);
        }
        let mut debug = f.debug_struct("RecordBuf");
        match crate::macros::v4_rtype_dispatch!(self, fmt_rec(&mut debug)) {
            Some(_) => debug.finish(),
            None => debug.field("hd", self.header()).finish_non_exhaustive(),
        }
    }
}

impl<const CAP: usize, H: RecordHeaderKind> TryFrom<RecordRef<'_, H>> for RecordBuf<CAP, H> {
    type Error = crate::Error;

    /// Creates a `RecordBuf` by copying bytes from a [`RecordRef`].
    ///
    /// # Errors
    /// Returns an error if the record is too large for the buffer's capacity.
    fn try_from(rec_ref: RecordRef<'_, H>) -> Result<Self, Self::Error> {
        let record_size = rec_ref.header().record_size();
        if record_size > CAP {
            Err(crate::Error::conversion::<Self>(format_args!(
                "{rec_ref:?} is too long for the RecordBuf's capacity"
            )))
        } else {
            let mut buf = [0; CAP];
            buf[..record_size].copy_from_slice(rec_ref.as_ref());
            Ok(Self(Repr { buf }))
        }
    }
}

impl<const CAP: usize> TryFrom<v4::ResolvedRef<'_>> for RecordBuf<CAP, v4::RecordHeader> {
    type Error = crate::Error;

    /// Creates a `RecordBuf` by copying the whole record, extensions included.
    ///
    /// # Errors
    /// Returns an error if the record is too large for the buffer's capacity.
    #[inline]
    fn try_from(rec: v4::ResolvedRef<'_>) -> Result<Self, Self::Error> {
        Self::try_from(v4::RecordRef::from(rec))
    }
}

impl<const CAP: usize, T> TryFrom<v4::Ref<'_, T>> for RecordBuf<CAP, v4::RecordHeader> {
    type Error = crate::Error;

    /// Creates a `RecordBuf` by copying the whole record, extensions included.
    ///
    /// # Errors
    /// Returns an error if the record is too large for the buffer's capacity.
    #[inline]
    fn try_from(rec: v4::Ref<'_, T>) -> Result<Self, Self::Error> {
        Self::try_from(v4::RecordRef::from(rec))
    }
}

#[cfg(test)]
mod tests {
    use std::{ffi::c_char, io::IoSlice};

    use rstest::*;

    use crate::{
        enums::rtype,
        layout::LayoutIndex,
        test_utils::{
            as_ref, mbo_v4, trade_v4, trade_v4_with_trade_condition, trades_with_trade_condition,
        },
        v1, v3,
        v4::{layouts::default_layout, types::Char},
        FlagSet, MboMsg, RecordHeader, RecordHeaderMut, RecordRef, RecordRefEnum, RecordRefMut,
        TradeMsg, MAX_RECORD_LEN,
    };

    use super::*;

    /// Default-capacity `RecordBuf` for test annotations.
    type Buf = RecordBuf;

    const SOURCE_RECORD: MboMsg = MboMsg {
        hd: RecordHeader::new::<MboMsg>(rtype::MBO, 1, 1, 0),
        order_id: 17,
        price: 0,
        size: 32,
        flags: FlagSet::empty(),
        channel_id: 1,
        action: 'A' as c_char,
        side: 'B' as c_char,
        ts_recv: 0,
        ts_in_delta: 160,
        sequence: 1067,
    };

    #[test]
    fn round_trip() {
        let buf: Buf = RecordBuf::from(SOURCE_RECORD);
        let rec = buf.get::<MboMsg>().expect("should contain MboMsg");
        assert_eq!(*rec, SOURCE_RECORD);
    }

    #[test]
    fn wrong_type_returns_none() {
        let buf: Buf = RecordBuf::from(SOURCE_RECORD);
        assert!(buf.has::<MboMsg>());
        assert!(!buf.has::<TradeMsg>());
        assert!(buf.get::<TradeMsg>().is_none());
    }

    #[test]
    fn try_get_insufficient_length() {
        let def = v1::InstrumentDefMsg::default();
        let buf: Buf = RecordBuf::from(def);
        let err = buf.try_get::<v3::InstrumentDefMsg>().unwrap_err();
        assert!(
            err.to_string().contains("has insufficient length"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn try_from_record_ref_capacity_overflow() {
        let mbo = SOURCE_RECORD;
        let rec_ref = RecordRef::from(&mbo);
        let result = RecordBuf::<4>::try_from(rec_ref);
        assert!(result.is_err());
    }

    #[test]
    fn upgrade_v1_to_v3() {
        let def = v1::InstrumentDefMsg::default();
        let mut buf: Buf = RecordBuf::from(def);
        assert!(buf.has::<v1::InstrumentDefMsg>());
        buf.upgrade::<v1::InstrumentDefMsg, v3::InstrumentDefMsg>()
            .unwrap();
        assert!(buf.has::<v3::InstrumentDefMsg>());
    }

    #[test]
    fn partial_eq_same_capacity() {
        let buf1: Buf = RecordBuf::from(SOURCE_RECORD);
        let buf2: Buf = RecordBuf::from(SOURCE_RECORD);
        assert_eq!(buf1, buf2);

        let other: Buf = RecordBuf::from(TradeMsg::default());
        assert_ne!(buf1, other);
    }

    #[test]
    fn partial_eq_cross_capacity() {
        let buf_default: Buf = RecordBuf::from(SOURCE_RECORD);
        let buf_small = RecordBuf::<256>::from(SOURCE_RECORD);
        assert!(buf_default == buf_small);
    }

    #[test]
    fn partial_eq_with_record_ref() {
        let mbo = SOURCE_RECORD;
        let buf: Buf = RecordBuf::from(mbo);
        let mbo2 = SOURCE_RECORD;
        let rec_ref = RecordRef::from(&mbo2);
        assert!(buf == rec_ref);
    }

    #[test]
    fn set_replaces_record() {
        let mut buf: Buf = RecordBuf::from(SOURCE_RECORD);
        assert!(buf.has::<MboMsg>());

        let trade = TradeMsg::default();
        buf.set(trade);
        assert!(buf.has::<TradeMsg>());
        assert!(!buf.has::<MboMsg>());
    }

    #[test]
    fn get_mut_returns_mutable_ref() {
        let mut buf: Buf = RecordBuf::from(SOURCE_RECORD);
        let rec = buf.get_mut::<MboMsg>().expect("should contain MboMsg");
        rec.order_id = 42;
        assert_eq!(buf.get::<MboMsg>().unwrap().order_id, 42);
    }

    #[test]
    fn get_mut_wrong_type_returns_none() {
        let mut buf: Buf = RecordBuf::from(SOURCE_RECORD);
        assert!(buf.get_mut::<TradeMsg>().is_none());
    }

    #[test]
    fn try_get_mut_wrong_rtype() {
        let mut buf: Buf = RecordBuf::from(SOURCE_RECORD);
        let err = buf.try_get_mut::<TradeMsg>().unwrap_err();
        assert!(
            err.to_string().contains("has incorrect rtype"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn try_get_mut_insufficient_length() {
        let def = v1::InstrumentDefMsg::default();
        let mut buf: Buf = RecordBuf::from(def);
        let err = buf.try_get_mut::<v3::InstrumentDefMsg>().unwrap_err();
        assert!(
            err.to_string().contains("has insufficient length"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn get_unchecked_returns_correct_record() {
        let buf: Buf = RecordBuf::from(SOURCE_RECORD);
        assert!(buf.has::<MboMsg>());
        // SAFETY: checked rtype with `has`.
        let rec = unsafe { buf.get_unchecked::<MboMsg>() };
        assert_eq!(*rec, SOURCE_RECORD);
    }

    #[test]
    fn get_unchecked_mut_returns_correct_record() {
        let mut buf: Buf = RecordBuf::from(SOURCE_RECORD);
        assert!(buf.has::<MboMsg>());
        // SAFETY: checked rtype with `has`.
        unsafe { buf.get_unchecked_mut::<MboMsg>() }.order_id = 99;
        assert_eq!(buf.get::<MboMsg>().unwrap().order_id, 99);
    }

    #[test]
    fn as_rec_ref_mut_allows_mutation() {
        let mut buf: Buf = RecordBuf::from(SOURCE_RECORD);
        buf.as_rec_ref_mut().get_mut::<MboMsg>().unwrap().order_id = 77;
        assert_eq!(buf.get::<MboMsg>().unwrap().order_id, 77);
    }

    #[test]
    fn io_slice_spans_record_bytes_only() {
        let buf: Buf = RecordBuf::from(SOURCE_RECORD);
        let slice = IoSlice::from(&buf);
        assert_eq!(slice.len(), buf.record_size());
        assert!(slice.len() < MAX_RECORD_LEN);
    }

    #[test]
    fn as_ref_returns_record_bytes_only() {
        let buf: Buf = RecordBuf::from(SOURCE_RECORD);
        assert_eq!(buf.as_ref().len(), buf.record_size());
        assert!(buf.as_ref().len() < MAX_RECORD_LEN);
    }

    #[test]
    fn try_get_incorrect_rtype_error() {
        let buf: Buf = RecordBuf::from(SOURCE_RECORD);
        let err = buf.try_get::<TradeMsg>().unwrap_err();
        assert!(
            err.to_string().contains("has incorrect rtype"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn partial_eq_with_record_ref_mut() {
        let buf: Buf = RecordBuf::from(SOURCE_RECORD);
        let mut mbo = SOURCE_RECORD;
        let ref_mut = RecordRefMut::from(&mut mbo);
        assert!(buf == ref_mut);
    }

    #[test]
    fn upgrade_wrong_type_returns_error() {
        let mut buf: Buf = RecordBuf::from(SOURCE_RECORD);
        assert!(buf
            .upgrade::<v1::InstrumentDefMsg, v3::InstrumentDefMsg>()
            .is_err());
    }

    #[test]
    fn as_enum_dispatches_correctly() {
        let buf: Buf = RecordBuf::from(SOURCE_RECORD);
        assert!(matches!(buf.as_enum().unwrap(), RecordRefEnum::Mbo(_)));
    }

    #[test]
    fn set_clears_trailing_bytes() {
        // Start with the largest record type to fill the buffer, then replace with a
        // smaller one and verify the tail is zeroed.
        let def = v3::InstrumentDefMsg::default();
        let mut buf: Buf = RecordBuf::from(def);
        buf.set(SOURCE_RECORD);
        let record_size = buf.record_size();
        assert!(buf.raw_buf_mut()[record_size..].iter().all(|&b| b == 0));
    }

    #[test]
    fn as_ref_clamps_length_beyond_capacity() {
        let mut buf: Buf = RecordBuf::from(SOURCE_RECORD);
        buf.raw_buf_mut()[0] = u8::MAX;
        assert!(buf.record_size() > MAX_RECORD_LEN);
        assert!(buf.as_ref().len() <= MAX_RECORD_LEN);
    }

    fn trade_with_trade_condition() -> (LayoutIndex, Vec<u64>) {
        let metadata = trades_with_trade_condition::<Char>();
        let index = LayoutIndex::new(metadata.layout.as_ref().unwrap(), default_layout()).unwrap();
        (index, trade_v4_with_trade_condition(&metadata, b"@"))
    }

    #[rstest]
    fn v4_copied_base_becomes_base_only(#[values(false, true)] is_set: bool) {
        let (_, trade) = trade_with_trade_condition();
        let rec = as_ref(&trade);
        #[allow(clippy::clone_on_copy)]
        let base = rec.get::<crate::v4::TradeMsg>().unwrap().clone();
        assert!(base.record_size() > mem::size_of::<crate::v4::TradeMsg>());
        #[allow(clippy::clone_on_copy)]
        let mut expected = base.clone();
        // SAFETY: `expected` holds the whole base
        unsafe {
            expected
                .hd
                .set_record_size(mem::size_of::<crate::v4::TradeMsg>())
        };

        let buf: crate::v4::RecordBuf = if is_set {
            let mut buf = crate::v4::RecordBuf::from(mbo_v4());
            buf.set(base);
            buf
        } else {
            RecordBuf::from(base)
        };
        assert_eq!(
            buf.record_size(),
            mem::size_of::<crate::v4::TradeMsg>(),
            "header length rewritten to the base"
        );
        assert_eq!(buf.as_ref(), expected.as_ref());
    }

    #[test]
    fn v4_rec_copy_keeps_extensions() {
        let (index, trade) = trade_with_trade_condition();
        let resolved = index.resolve(as_ref(&trade)).unwrap();
        let rec = resolved.try_get::<crate::v4::TradeMsg>().unwrap();

        let from_rec: crate::v4::RecordBuf = RecordBuf::try_from(rec).unwrap();
        let from_resolved: crate::v4::RecordBuf = RecordBuf::try_from(resolved).unwrap();
        assert_eq!(from_rec.as_ref(), rec.as_ref());
        assert_eq!(from_resolved.as_ref(), rec.as_ref());
        assert_eq!(
            from_rec.record_size(),
            usize::from(
                index
                    .record(crate::v4::rtype::MBP_0)
                    .unwrap()
                    .record_len()
                    .unwrap()
                    .get()
            )
        );
        assert_eq!(
            from_rec.as_ref()[mem::size_of::<crate::v4::TradeMsg>()],
            b'@',
            "trade_condition extension kept"
        );
    }

    #[test]
    fn v4_rec_copy_beyond_capacity_errors() {
        let (index, trade) = trade_with_trade_condition();
        let rec = index.resolve(as_ref(&trade)).unwrap();
        assert!(
            crate::v4::RecordBuf::<{ mem::size_of::<crate::v4::TradeMsg>() }>::try_from(rec)
                .is_err()
        );
    }

    #[test]
    fn v1_v3_copy_unchanged() {
        let def = v3::InstrumentDefMsg::default();
        let expected = def.as_ref().to_vec();
        let from_def: Buf = RecordBuf::from(def);
        assert_eq!(from_def.as_ref(), expected);

        let mut buf: Buf = from_def;
        buf.set(SOURCE_RECORD);
        assert_eq!(buf.as_ref(), SOURCE_RECORD.as_ref());
        assert_eq!(buf.record_size(), mem::size_of::<MboMsg>());
    }

    #[rstest]
    #[case::mbo(crate::v4::RecordBuf::from(mbo_v4()), mbo_v4().ts_recv)]
    #[case::trades(crate::v4::RecordBuf::from(trade_v4()), trade_v4().ts_recv)]
    fn v4_raw_index_ts_dispatches_on_rtype(
        #[case] buf: crate::v4::RecordBuf,
        #[case] expected: u64,
    ) {
        assert_eq!(buf.raw_index_ts(), expected);
        assert_eq!(buf.as_rec_ref().raw_index_ts(), expected);
    }

    #[test]
    fn v4_raw_index_ts_falls_back_to_ts_event() {
        let mut buf: crate::v4::RecordBuf = RecordBuf::from(trade_v4());
        buf.raw_buf_mut()[2..4].copy_from_slice(&0xFFFEu16.to_le_bytes());
        assert_eq!(buf.raw_index_ts(), trade_v4().hd.ts_event);
    }

    #[test]
    fn v4_debug_names_the_record_type() {
        let buf: crate::v4::RecordBuf = RecordBuf::from(trade_v4());
        let rendered = format!("{buf:?}");
        assert!(rendered.contains("TradeMsg"), "{rendered}");
    }

    #[test]
    fn v4_dispatch_on_short_record_falls_back() {
        let mut buf: crate::v4::RecordBuf = RecordBuf::from(trade_v4());
        // SAFETY: 48 bytes is within the buffer
        unsafe { buf.header_mut().set_record_size(48) };
        assert_eq!(buf.raw_index_ts(), trade_v4().hd.ts_event);
        assert_eq!(buf.as_rec_ref().raw_index_ts(), trade_v4().hd.ts_event);
        let rendered = format!("{buf:?}");
        assert!(!rendered.contains("TradeMsg"), "{rendered}");
    }
}
