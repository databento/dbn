//! Non-owning dynamically-typed references to DBN records: [`RecordRef`] for immutable
//! access and [`RecordRefMut`] for mutable access.
//!
//! Both are generic over the record header layout `H`. The default, [`RecordHeader`],
//! covers all v1-v3 records; DBN version 4 records use
//! [`v4::RecordHeader`](crate::v4::RecordHeader). The header type parameter ties a
//! reference to a DBN version so a downcast can't mix a v1-v3 record type with a v4
//! header (or vice versa).

use std::{fmt::Debug, hash, io::IoSlice, marker::PhantomData, mem, ptr::NonNull};

use crate::{
    record::{HasRType, Record, RecordHeader, RecordHeaderKind},
    rtype_dispatch, RType, RecordMut,
};

/// A wrapper around a non-owning immutable reference to a DBN record. This wrapper
/// allows for mixing of record types and schemas and runtime record polymorphism.
///
/// Can hold any type implementing [`HasRType`] and acts similar to a `&dyn HasRType`
/// or `&dyn Record` but due to the design of DBN records, only a few methods require a
/// dynamic dispatch.
///
/// It has the [`has()`](Self::has) method for testing if the contained value is of a
/// particular type, and the inner value can be downcasted to specific record types via
/// the [`get()`](Self::get) method.
///
/// The header layout is the type parameter `H`, defaulting to [`RecordHeader`] for
/// v1-v3 records. `H` ties a reference to a DBN version: a v4 reference cannot be
/// downcast to a v1-v3 record type, nor a v1-v3 reference to a v4 record type, because
/// [`get()`](Self::get) requires `T: HasRType<Header = H>`.
///
/// ```compile_fail,E0277
/// use dbn::{v4, MboMsg, RecordRef};
/// // v3 `MboMsg` has `Header = RecordHeader`, not `v4::RecordHeader`.
/// fn bad<'a>(rec: RecordRef<'a, v4::RecordHeader>) -> Option<&'a MboMsg> {
///     rec.get::<MboMsg>()
/// }
/// ```
///
/// ```compile_fail,E0277
/// use dbn::{v4, RecordRef};
/// // v4 `MboMsg` has `Header = v4::RecordHeader`, not `RecordHeader`.
/// fn bad<'a>(rec: RecordRef<'a>) -> Option<&'a v4::MboMsg> {
///     rec.get::<v4::MboMsg>()
/// }
/// ```
///
/// # Examples
/// ```
/// use dbn::{MboMsg, RecordRef, TradeMsg};
///
/// let mbo = MboMsg::default();
/// let rec = RecordRef::from(&mbo);
///
/// // This isn't a trade
/// assert!(!rec.has::<TradeMsg>());
/// // It's an MBO record
/// assert!(rec.has::<MboMsg>());
///
/// // `get()` can be used in `if let` chains:
/// if let Some(_trade) = rec.get::<TradeMsg>() {
///     panic!("Unexpected record type");
/// } else if let Some(mbo) = rec.get::<MboMsg>() {
///     println!("{mbo:?}");
/// }
/// ```
///
/// The common record header is directly accessible through the
/// [`header()`](Self::header) method.
#[derive(Copy, Clone)]
pub struct RecordRef<'a, H: RecordHeaderKind = RecordHeader> {
    ptr: NonNull<H>,
    /// Associates the object with the lifetime of the memory pointed to by `ptr`.
    _marker: PhantomData<&'a H>,
}

/// The mutable counterpart to [`RecordRef`]. Wraps a mutable reference to a DBN
/// record, allowing runtime polymorphism over record types while retaining the
/// ability to modify the underlying data.
///
/// Use `RecordRefMut` when you need to mutate a record whose concrete type is
/// determined at runtime. For immutable access, use [`RecordRef`]. For owned
/// storage, use [`RecordBuf`](crate::RecordBuf).
///
/// # Examples
/// ```
/// use dbn::{MboMsg, RecordRefMut};
///
/// let mut mbo = MboMsg::default();
/// let mut rec = RecordRefMut::from(&mut mbo);
///
/// // Downcast to the concrete type and mutate
/// if let Some(inner) = rec.get_mut::<MboMsg>() {
///     inner.price = 5_000_000_000; // $5.00
///     inner.size = 10;
/// }
/// assert_eq!(mbo.price, 5_000_000_000);
/// assert_eq!(mbo.size, 10);
/// ```
// Cannot be Copy or Clone
pub struct RecordRefMut<'a, H: RecordHeaderKind = RecordHeader> {
    ptr: NonNull<H>,
    /// Associates the object with the lifetime of the memory pointed to by `ptr`.
    _marker: PhantomData<&'a H>,
}

// Safety: RecordRef exhibits immutable reference semantics similar to &T.
// It should be safe to both send it across threads or access it simultaneously
// (since the data is immutable).
unsafe impl<H: RecordHeaderKind> Send for RecordRef<'_, H> {}
unsafe impl<H: RecordHeaderKind> Sync for RecordRef<'_, H> {}

// Safety: RecordRefMut exhibits mutable reference semantics similar to &mut T.
// It should be safe to send it across threads (unique ownership of the referent).
unsafe impl<H: RecordHeaderKind> Send for RecordRefMut<'_, H> {}
unsafe impl<H: RecordHeaderKind> Sync for RecordRefMut<'_, H> {}

impl<'a, H: RecordHeaderKind> RecordRef<'a, H> {
    /// Constructs a new reference to the DBN record in `buffer`.
    ///
    /// # Safety
    /// `buffer` should begin with a header of type `H` and contain a type implementing
    /// [`HasRType`].
    pub unsafe fn new(buffer: &'a [u8]) -> Self {
        debug_assert!(
            buffer.len() >= mem::size_of::<H>(),
            "buffer of length {} is too short",
            buffer.len()
        );

        // Safety: casting to `*mut` to use `NonNull`, but `ptr` is still treated internally
        // as an immutable reference
        let raw_ptr = buffer.as_ptr() as *mut H;

        // Check if alignment of pointer matches that of header (and all records)
        debug_assert_eq!(
            raw_ptr.align_offset(std::mem::align_of::<H>()),
            0,
            "unaligned buffer passed to `RecordRef::new`"
        );
        let ptr = NonNull::new_unchecked(raw_ptr);
        Self {
            ptr,
            _marker: PhantomData,
        }
    }

    /// Constructs a new reference to the DBN record.
    ///
    /// # Safety
    /// `header` must point to a valid DBN record.
    pub unsafe fn unchecked_from_header(header: *const H) -> Self {
        Self {
            // `NonNull` requires `mut` but it is never mutated
            ptr: NonNull::new_unchecked(header.cast_mut()),
            _marker: PhantomData,
        }
    }

    /// Returns a reference to the common record header at the start of every record.
    pub fn header(&self) -> &'a H {
        // Safety: assumes `ptr` points to a valid header.
        unsafe { self.ptr.as_ref() }
    }

    /// Returns `true` if the object points to a record of type `T`.
    ///
    /// Usually paired with [`get()`](Self::get) or [`get_unchecked()`](Self::get_unchecked).
    ///
    /// <div class="warning">
    /// Only checks the <code>rtype</code> matches that of the type <code>T</code>. It does not check
    /// the length.
    /// </div>
    ///
    /// Use [`try_get()`](Self::try_get) when working with different versions of a DBN
    /// struct.
    ///
    /// # Examples
    /// ```
    /// use dbn::{OhlcvMsg, RecordRef, Schema, TradeMsg};
    ///
    /// let bar = OhlcvMsg::default_for_schema(Schema::Ohlcv1M);
    /// let rec = RecordRef::from(&bar);
    ///
    /// // This is a bar
    /// assert!(rec.has::<OhlcvMsg>());
    /// // It's not a trade
    /// assert!(!rec.has::<TradeMsg>());
    /// ```
    pub fn has<T: HasRType<Header = H>>(&self) -> bool {
        T::has_rtype(self.header().raw_rtype())
    }

    /// Returns a reference to the underlying record of type `T` or `None` if it points
    /// to another record type.
    ///
    /// Note: for safety, this method calls [`has::<T>()`](Self::has). To avoid a
    /// duplicate check, use [`get_unchecked()`](Self::get_unchecked).
    ///
    /// # Panics
    /// This function will panic if the rtype indicates it's of type `T` but the encoded
    ///  length of the record is less than the size of `T`. Use [`try_get()`](Self::try_get)
    /// to more gracefully handle versioned structs and the optional presence of [`crate::WithTsOut`].
    ///
    /// # Examples
    /// ```
    /// use dbn::{BboMsg, RecordRef, Schema};
    ///
    /// let bbo = BboMsg::default_for_schema(Schema::Bbo1S);
    /// let rec = RecordRef::from(&bbo);
    ///
    /// if let Some(bbo) = rec.get::<BboMsg>() {
    ///     println!("{bbo:?}");
    /// }
    /// ```
    ///
    /// With versioned DBN structs
    /// ```should_panic
    /// use dbn::{v1, v2, RecordRef};
    ///
    /// // Initialize with version 1 definition
    /// let def = v1::InstrumentDefMsg::default();
    /// let rec = RecordRef::from(&def);
    /// // Try to extract a version 2 definition
    /// let _def = rec.get::<v2::InstrumentDefMsg>();
    /// ```
    pub fn get<T: HasRType<Header = H>>(&self) -> Option<&'a T> {
        if self.has::<T>() {
            assert!(
                self.header().record_size() >= mem::size_of::<T>(),
                "Malformed `{}` record: expected length of at least {} bytes, found {} bytes. \
                Confirm the DBN version in the Metadata header and the version upgrade policy",
                std::any::type_name::<T>(),
                mem::size_of::<T>(),
                self.header().record_size()
            );
            // Safety: checked `rtype` in call to `has()`. Assumes the initial data based to
            // `RecordRef` is indeed a record.
            Some(unsafe { self.ptr.cast::<T>().as_ref() })
        } else {
            None
        }
    }

    /// Like [`get()`](Self::get), but returns an error if the inner record is not a `T`
    /// or has the correct `rtype` for `T`, but insufficient `length`. Never panics.
    ///
    /// # Errors
    /// This function returns an error if does not hold a `T` or if its `rtype` matches
    /// `T`, but its `length` is too short.
    ///
    /// # Examples
    /// ```
    /// use dbn::{v1, v2, v3, RecordRef, WithTsOut};
    ///
    /// // Initialize with version 1 definition
    /// let def = v1::InstrumentDefMsg::default();
    /// let rec = RecordRef::from(&def);
    /// // Try to extract new versions of definitions
    /// assert!(rec.try_get::<v2::InstrumentDefMsg>().is_err());
    /// assert!(rec.try_get::<v3::InstrumentDefMsg>().is_err());
    ///
    /// rec.try_get::<v1::InstrumentDefMsg>().unwrap();
    ///
    /// // Also works with data that might have ts_out
    /// assert!(rec.try_get::<WithTsOut<v1::InstrumentDefMsg>>().is_err());
    /// ```
    pub fn try_get<T: HasRType<Header = H>>(&self) -> crate::Result<&'a T> {
        if self.has::<T>() {
            if self.header().record_size() >= mem::size_of::<T>() {
                // Safety: checked `rtype` in call to `has()` and size
                Ok(unsafe { self.ptr.cast::<T>().as_ref() })
            } else {
                Err(crate::Error::conversion::<T>(format_args!(
                    "{self:?} has insufficient length, may be an earlier version of this record"
                )))
            }
        } else {
            Err(crate::Error::conversion::<T>(format_args!(
                "{self:?} has incorrect rtype"
            )))
        }
    }

    /// Returns a reference to the underlying record of type `T` without checking if
    /// this object references a record of type `T`.
    ///
    /// For a safe alternative, see [`get()`](Self::get).
    ///
    /// # Safety
    /// The caller needs to validate this object points to a `T`.
    ///
    /// # Examples
    /// ```
    /// use dbn::{BboMsg, RecordRef, Schema};
    ///
    /// let bbo = BboMsg::default_for_schema(Schema::Bbo1S);
    /// let rec = RecordRef::from(&bbo);
    ///
    /// if rec.has::<BboMsg>() {
    ///     // SAFETY: checked rtype
    ///     println!("{:?}", unsafe { rec.get_unchecked::<BboMsg>() });
    /// }
    /// ```
    pub unsafe fn get_unchecked<T: HasRType<Header = H>>(&self) -> &'a T {
        debug_assert!(self.header().record_size() >= mem::size_of::<T>());
        self.ptr.cast::<T>().as_ref()
    }

    /// Creates an owned [`RecordBuf`](crate::RecordBuf) by copying the record bytes.
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordRef};
    ///
    /// let mbo = MboMsg::default();
    /// let rec_ref = RecordRef::from(&mbo);
    /// let owned = rec_ref.to_owned();
    /// assert!(owned == rec_ref);
    /// ```
    pub fn to_owned(&self) -> crate::RecordBuf<{ crate::MAX_RECORD_LEN }, H> {
        // All valid records fit within MAX_RECORD_LEN.
        crate::RecordBuf::try_from(*self).expect("record exceeds MAX_RECORD_LEN")
    }
}

impl<'a> RecordRef<'a, RecordHeader> {
    /// Returns a native Rust enum with a variant for each record type. This allows for
    /// pattern `match`ing.
    ///
    /// # Errors
    /// This function returns a conversion error if the rtype does not correspond with
    /// any known DBN record type.
    pub fn as_enum(&self) -> crate::Result<crate::RecordRefEnum<'_>> {
        crate::RecordRefEnum::try_from(*self)
    }
}

impl<'a, R> From<&'a R> for RecordRef<'a, R::Header>
where
    R: Record,
{
    /// Constructs a new reference to a DBN record.
    ///
    /// # Panics
    /// This function panics if `rec`'s header describes more bytes than `rec` holds,
    /// e.g. a clone of a record borrowed from a buffer with extension fields.
    fn from(rec: &'a R) -> Self {
        assert_holds_record(rec);
        Self {
            // Safety: `R` begins with an `R::Header` because it implements `Record`, so
            // its byte slice starts at that header. Casting to `mut` is required for
            // `NonNull`, but it is never mutated.
            ptr: unsafe {
                NonNull::new_unchecked((rec.as_ref().as_ptr() as *const R::Header).cast_mut())
            },
            _marker: PhantomData,
        }
    }
}

impl<'a, H: RecordHeaderKind> AsRef<[u8]> for RecordRef<'a, H> {
    fn as_ref(&self) -> &'a [u8] {
        // # Safety
        // Assumes the encoded record length is correct.
        unsafe {
            std::slice::from_raw_parts(self.ptr.as_ptr() as *const u8, self.header().record_size())
        }
    }
}

impl Record for RecordRef<'_, RecordHeader> {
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

impl Record for RecordRef<'_, crate::v4::RecordHeader> {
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

impl<'a, H: RecordHeaderKind> From<RecordRef<'a, H>> for IoSlice<'a> {
    fn from(rec: RecordRef<'a, H>) -> Self {
        // SAFETY: Assumes the encoded record length is correct.
        Self::new(unsafe {
            std::slice::from_raw_parts(rec.ptr.as_ptr() as *const u8, rec.header().record_size())
        })
    }
}

impl<H: RecordHeaderKind + Debug> Debug for RecordRef<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordRef")
            .field(
                "ptr",
                &format_args!("{:?} --> {:?}", self.ptr, self.header()),
            )
            .finish()
    }
}

impl<'a, H: RecordHeaderKind> RecordRefMut<'a, H> {
    /// Constructs a new reference to the DBN record in `buffer`.
    ///
    /// # Safety
    /// `buffer` should begin with a header of type `H` and contain a type implementing
    /// [`HasRType`].
    pub unsafe fn new(buffer: &'a mut [u8]) -> Self {
        debug_assert!(buffer.len() >= mem::size_of::<H>());

        // Safety: derived from a mutable borrow, so the pointer carries write
        // provenance for all of `'a`. `as_ptr` would only grant read access.
        let raw_ptr = buffer.as_mut_ptr() as *mut H;

        // Check if alignment of pointer matches that of header (and all records)
        debug_assert_eq!(raw_ptr.addr() % std::mem::align_of::<H>(), 0);
        let ptr = NonNull::new_unchecked(raw_ptr);
        Self {
            ptr,
            _marker: PhantomData,
        }
    }

    /// Constructs a new reference to the DBN record.
    ///
    /// # Safety
    /// `header` must point to a valid, mutable DBN record.
    pub unsafe fn unchecked_from_header(header: *mut H) -> Self {
        Self {
            ptr: NonNull::new_unchecked(header),
            _marker: PhantomData,
        }
    }

    /// Returns a reference to the common record header at the start of every record.
    ///
    /// The returned reference borrows `self`, so it cannot coexist with a mutable one.
    /// ```compile_fail
    /// use dbn::{MboMsg, RecordRefMut};
    ///
    /// let mut mbo = MboMsg::default();
    /// let mut rec = RecordRefMut::from(&mut mbo);
    /// let hd = rec.header();
    /// rec.get_mut::<MboMsg>().unwrap().hd.instrument_id = 9;
    /// assert_eq!(hd.instrument_id, 9);
    /// ```
    pub fn header(&self) -> &H {
        // Safety: assumes `ptr` points to a valid header.
        unsafe { self.ptr.as_ref() }
    }

    /// Returns `true` if the object points to a record of type `T`.
    pub fn has<T: HasRType<Header = H>>(&self) -> bool {
        T::has_rtype(self.header().raw_rtype())
    }

    /// Returns a reference to the underlying record of type `T` or `None` if it points
    /// to another record type.
    ///
    /// # Panics
    /// This function will panic if the rtype indicates it's of type `T` but the encoded
    /// length of the record is less than the size of `T`. Use [`try_get()`](Self::try_get)
    /// to handle this gracefully.
    ///
    /// The returned reference borrows `self`, so it cannot coexist with a mutable one.
    /// ```compile_fail
    /// use dbn::{MboMsg, RecordRefMut};
    ///
    /// let mut mbo = MboMsg::default();
    /// let mut rec = RecordRefMut::from(&mut mbo);
    /// let shared = rec.get::<MboMsg>().unwrap();
    /// rec.get_mut::<MboMsg>().unwrap().order_id = 9;
    /// assert_eq!(shared.order_id, 9);
    /// ```
    pub fn get<T: HasRType<Header = H>>(&self) -> Option<&T> {
        self.as_rec_ref().get()
    }

    /// Like [`get()`](Self::get), but returns an error instead of panicking when the
    /// rtype matches but the length is insufficient.
    ///
    /// # Errors
    /// This function returns an error if the buffer doesn't hold a `T`, or if the rtype
    /// matches but the length is too short.
    pub fn try_get<T: HasRType<Header = H>>(&self) -> crate::Result<&T> {
        self.as_rec_ref().try_get()
    }

    /// Returns a mutable reference to the underlying record of type `T` or `None` if it
    /// points to another record type.
    ///
    /// # Panics
    /// This function will panic if the rtype indicates it's of type `T` but the encoded
    /// length of the record is less than the size of `T`. Use
    /// [`try_get_mut()`](Self::try_get_mut) to handle this gracefully.
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordRefMut, TradeMsg};
    ///
    /// let mut mbo = MboMsg::default();
    /// let mut rec = RecordRefMut::from(&mut mbo);
    ///
    /// // Wrong type returns None
    /// assert!(rec.get_mut::<TradeMsg>().is_none());
    ///
    /// // Correct type returns a mutable reference
    /// rec.get_mut::<MboMsg>().unwrap().order_id = 42;
    /// assert_eq!(mbo.order_id, 42);
    /// ```
    ///
    /// Two mutable references to the same record cannot coexist.
    /// ```compile_fail
    /// use dbn::{MboMsg, RecordRefMut};
    ///
    /// let mut mbo = MboMsg::default();
    /// let mut rec = RecordRefMut::from(&mut mbo);
    /// let a = rec.get_mut::<MboMsg>().unwrap();
    /// let b = rec.get_mut::<MboMsg>().unwrap();
    /// a.order_id = 1;
    /// b.order_id = 2;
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
            Some(unsafe { self.ptr.cast::<T>().as_mut() })
        } else {
            None
        }
    }

    /// Like [`get_mut()`](Self::get_mut), but returns an error instead of panicking when
    /// the rtype matches but the length is insufficient.
    ///
    /// # Errors
    /// This function returns an error if the buffer doesn't hold a `T`, or if the rtype
    /// matches but the length is too short.
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordRefMut};
    ///
    /// let mut mbo = MboMsg::default();
    /// let mut rec = RecordRefMut::from(&mut mbo);
    /// let inner = rec.try_get_mut::<MboMsg>().unwrap();
    /// inner.price = 1_500_000_000;
    /// assert_eq!(mbo.price, 1_500_000_000);
    /// ```
    pub fn try_get_mut<T: HasRType<Header = H>>(&mut self) -> crate::Result<&mut T> {
        if self.has::<T>() {
            if self.header().record_size() >= mem::size_of::<T>() {
                // SAFETY: checked rtype and size.
                Ok(unsafe { self.ptr.cast::<T>().as_mut() })
            } else {
                Err(crate::Error::conversion::<T>(format_args!(
                    "{self:?} has insufficient length, may be an earlier version of this record"
                )))
            }
        } else {
            Err(crate::Error::conversion::<T>(format_args!(
                "{self:?} has incorrect rtype"
            )))
        }
    }

    /// Returns an immutable reference to the underlying record of type `T` without
    /// checking if this object references a record of type `T`.
    ///
    /// For a safe alternative, see [`get()`](Self::get).
    ///
    /// # Safety
    /// The caller needs to validate this object points to a `T`.
    pub unsafe fn get_unchecked<T: HasRType<Header = H>>(&self) -> &T {
        debug_assert!(self.header().record_size() >= mem::size_of::<T>());
        self.ptr.cast::<T>().as_ref()
    }

    /// Returns a mutable reference to the underlying record of type `T` without
    /// checking if this object references a record of type `T`.
    ///
    /// For a safe alternative, see [`get_mut()`](Self::get_mut).
    ///
    /// # Safety
    /// The caller needs to validate this object points to a `T`.
    pub unsafe fn get_mut_unchecked<T: HasRType<Header = H>>(&mut self) -> &mut T {
        debug_assert!(self.header().record_size() >= mem::size_of::<T>());
        self.ptr.cast::<T>().as_mut()
    }

    /// Creates an owned [`RecordBuf`](crate::RecordBuf) by copying the record bytes.
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordRefMut};
    ///
    /// let mut mbo = MboMsg::default();
    /// let mut rec = RecordRefMut::from(&mut mbo);
    /// let owned = rec.to_owned();
    /// assert!(owned.has::<MboMsg>());
    /// ```
    pub fn to_owned(&self) -> crate::RecordBuf<{ crate::MAX_RECORD_LEN }, H> {
        // All valid records fit within MAX_RECORD_LEN.
        crate::RecordBuf::try_from(self.as_rec_ref()).expect("record exceeds MAX_RECORD_LEN")
    }

    /// Returns an immutable [`RecordRef`] view of this mutable reference.
    ///
    /// # Examples
    /// ```
    /// use dbn::{MboMsg, RecordRef, RecordRefMut};
    ///
    /// let mut mbo = MboMsg::default();
    /// let rec_mut = RecordRefMut::from(&mut mbo);
    /// let rec_ref: RecordRef = rec_mut.as_rec_ref();
    /// assert!(rec_ref.has::<MboMsg>());
    /// ```
    ///
    /// The view borrows `self`, so nothing it yields can outlive a later mutation.
    /// ```compile_fail
    /// use dbn::{MboMsg, RecordRefMut};
    ///
    /// let mut mbo = MboMsg::default();
    /// let mut rec = RecordRefMut::from(&mut mbo);
    /// let shared = rec.as_rec_ref().get::<MboMsg>().unwrap();
    /// rec.get_mut::<MboMsg>().unwrap().order_id = 9;
    /// assert_eq!(shared.order_id, 9);
    /// ```
    pub fn as_rec_ref(&self) -> RecordRef<'_, H> {
        RecordRef {
            ptr: self.ptr,
            _marker: PhantomData,
        }
    }
}

impl<'a, R> From<&'a mut R> for RecordRefMut<'a, R::Header>
where
    R: HasRType,
{
    /// Constructs a new reference to a DBN record.
    ///
    /// # Panics
    /// This function panics if `rec`'s header describes more bytes than `rec` holds,
    /// e.g. a clone of a record borrowed from a buffer with extension fields.
    ///
    /// # Examples
    /// A view of a record isn't a record.
    /// ```compile_fail
    /// use dbn::{MboMsg, RecordRef, RecordRefMut};
    ///
    /// let mbo = MboMsg::default();
    /// let mut rec = RecordRef::from(&mbo);
    /// RecordRefMut::from(&mut rec);
    /// ```
    fn from(rec: &'a mut R) -> Self {
        assert_holds_record(rec);
        Self {
            // Safety: `R` begins with its header because it implements `HasRType`.
            // Derived from the whole record so the pointer covers every byte
            // `get_mut` may reach, which a `header_mut` borrow would not.
            ptr: NonNull::from(rec).cast::<R::Header>(),
            _marker: PhantomData,
        }
    }
}

impl<H: RecordHeaderKind> AsRef<[u8]> for RecordRefMut<'_, H> {
    fn as_ref(&self) -> &[u8] {
        // # Safety
        // Assumes the encoded record length is correct.
        unsafe {
            std::slice::from_raw_parts(self.ptr.as_ptr() as *const u8, self.header().record_size())
        }
    }
}

impl Record for RecordRefMut<'_, RecordHeader> {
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

impl RecordMut for RecordRefMut<'_, RecordHeader> {
    fn header_mut(&mut self) -> &mut RecordHeader {
        // Safety: assumes `ptr` points to a `RecordHeader`.
        unsafe { self.ptr.as_mut() }
    }
}

impl Record for RecordRefMut<'_, crate::v4::RecordHeader> {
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

impl RecordMut for RecordRefMut<'_, crate::v4::RecordHeader> {
    fn header_mut(&mut self) -> &mut crate::v4::RecordHeader {
        // Safety: assumes `ptr` points to a `v4::RecordHeader`.
        unsafe { self.ptr.as_mut() }
    }
}

impl<H: RecordHeaderKind + Debug> Debug for RecordRefMut<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordRefMut")
            .field(
                "ptr",
                &format_args!("{:?} --> {:?}", self.ptr, self.header()),
            )
            .finish()
    }
}

impl<'a, H: RecordHeaderKind> From<RecordRefMut<'a, H>> for RecordRef<'a, H> {
    fn from(ref_mut: RecordRefMut<'a, H>) -> Self {
        Self {
            ptr: ref_mut.ptr,
            _marker: PhantomData,
        }
    }
}

impl<H: RecordHeaderKind> hash::Hash for RecordRef<'_, H> {
    fn hash<S: hash::Hasher>(&self, state: &mut S) {
        self.as_ref().hash(state);
    }
}

impl<H: RecordHeaderKind> hash::Hash for RecordRefMut<'_, H> {
    fn hash<S: hash::Hasher>(&self, state: &mut S) {
        self.as_ref().hash(state);
    }
}

impl<H: RecordHeaderKind> PartialEq for RecordRef<'_, H> {
    fn eq(&self, other: &Self) -> bool {
        *self.as_ref() == *other.as_ref()
    }
}

impl<H: RecordHeaderKind> Eq for RecordRef<'_, H> {}

impl<const CAP: usize, H: RecordHeaderKind> PartialEq<crate::RecordBuf<CAP, H>>
    for RecordRef<'_, H>
{
    fn eq(&self, other: &crate::RecordBuf<CAP, H>) -> bool {
        *self.as_ref() == *other.as_ref()
    }
}

impl<H: RecordHeaderKind> PartialEq<RecordRefMut<'_, H>> for RecordRef<'_, H> {
    fn eq(&self, other: &RecordRefMut<'_, H>) -> bool {
        *self.as_ref() == *other.as_ref()
    }
}

impl<H: RecordHeaderKind> PartialEq for RecordRefMut<'_, H> {
    fn eq(&self, other: &Self) -> bool {
        *self.as_ref() == *other.as_ref()
    }
}

impl<H: RecordHeaderKind> Eq for RecordRefMut<'_, H> {}

impl<const CAP: usize, H: RecordHeaderKind> PartialEq<crate::RecordBuf<CAP, H>>
    for RecordRefMut<'_, H>
{
    fn eq(&self, other: &crate::RecordBuf<CAP, H>) -> bool {
        *self.as_ref() == *other.as_ref()
    }
}

impl<H: RecordHeaderKind> PartialEq<RecordRef<'_, H>> for RecordRefMut<'_, H> {
    fn eq(&self, other: &RecordRef<'_, H>) -> bool {
        *self.as_ref() == *other.as_ref()
    }
}

fn assert_holds_record<R: Record>(rec: &R) {
    let held = rec.as_ref().len();
    let record_size = rec.record_size();
    assert!(
        record_size <= held,
        "`{}` holds {held} bytes but its header describes a {record_size}-byte record",
        std::any::type_name::<R>()
    );
}

#[cfg(test)]
mod tests {
    use std::ffi::c_char;

    use crate::{
        enums::rtype, v1, v3, ErrorMsg, FlagSet, InstrumentDefMsg, MboMsg, Mbp10Msg, Mbp1Msg,
        OhlcvMsg, RecordHeaderMut, TradeMsg, WithTsOut,
    };

    use super::*;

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
    fn test_header() {
        let target = RecordRef::from(&SOURCE_RECORD);
        assert_eq!(*target.header(), SOURCE_RECORD.hd);
    }

    #[test]
    fn test_fmt_debug() {
        let target = RecordRef::from(&SOURCE_RECORD);
        let string = format!("{target:?}");
        dbg!(&string);
        assert!(string.starts_with("RecordRef { ptr: 0x"));
        assert!(string.ends_with("--> RecordHeader { length: 14, rtype: Mbo, publisher_id: GlbxMdp3Glbx, instrument_id: 1, ts_event: 0 } }"));
    }

    #[test]
    fn test_has_and_get() {
        let target = RecordRef::from(&SOURCE_RECORD);
        assert!(!target.has::<Mbp1Msg>());
        assert!(!target.has::<Mbp10Msg>());
        assert!(!target.has::<TradeMsg>());
        assert!(!target.has::<ErrorMsg>());
        assert!(!target.has::<OhlcvMsg>());
        assert!(!target.has::<InstrumentDefMsg>());
        assert!(target.has::<MboMsg>());
        assert_eq!(*target.get::<MboMsg>().unwrap(), SOURCE_RECORD);
    }

    #[test]
    fn test_as_ref() {
        let target = RecordRef::from(&SOURCE_RECORD);
        let byte_slice = target.as_ref();
        assert_eq!(SOURCE_RECORD.record_size(), byte_slice.len());
        assert_eq!(target.record_size(), byte_slice.len());
    }

    #[test]
    fn test_as_ref_of_a_borrowed_record_excludes_appended_ts_out() {
        let ts_out: u64 = 0x0102_0304_0506_0708;
        let with_ts_out = WithTsOut::new(SOURCE_RECORD, ts_out);
        let rec_ref = RecordRef::from(&with_ts_out);
        let mbo = rec_ref.get::<MboMsg>().unwrap();
        assert_eq!(mbo.as_ref().len(), mem::size_of::<MboMsg>());
        assert_eq!(rec_ref.as_ref(), with_ts_out.as_ref());
    }

    #[test]
    fn test_as_ref_owned_record_uses_size_of() {
        // An owned record's typed `AsRef` yields exactly its struct size, which
        // equals its `record_size()` for a valid record
        assert_eq!(SOURCE_RECORD.as_ref().len(), mem::size_of::<MboMsg>());
        assert_eq!(SOURCE_RECORD.as_ref().len(), SOURCE_RECORD.record_size());
    }

    #[should_panic]
    #[test]
    fn test_get_too_short() {
        let mut src = SOURCE_RECORD;
        // SAFETY: shrinks the length within the record
        unsafe { src.hd.set_record_size(src.record_size() - 4) };
        let target = RecordRef::from(&src);
        // panic due to unexpected length
        target.get::<MboMsg>();
    }

    #[should_panic]
    #[test]
    fn test_get_previous_ver() {
        let src = v1::InstrumentDefMsg::default();
        let target = RecordRef::from(&src);
        // panic due to `src` having shorter record length despite matching rtypes
        target.get::<v3::InstrumentDefMsg>();
    }

    #[test]
    fn test_try_get_previous_ver() {
        let src = v1::InstrumentDefMsg::default();
        let target = RecordRef::from(&src);
        assert!(
            matches!(target.try_get::<v3::InstrumentDefMsg>(), Err(e) if e.to_string().contains("has insufficient length"))
        );
    }

    #[test]
    fn niche() {
        assert_eq!(
            std::mem::size_of::<RecordRef>(),
            std::mem::size_of::<Option<RecordRef>>()
        );
        assert_eq!(
            std::mem::size_of::<RecordRef>(),
            std::mem::size_of::<usize>()
        );
    }

    #[test]
    fn test_record_ref_mut_get_delegates() {
        let mut mbo = SOURCE_RECORD;
        let target = RecordRefMut::from(&mut mbo);
        assert!(target.has::<MboMsg>());
        assert!(!target.has::<TradeMsg>());
        assert_eq!(*target.get::<MboMsg>().unwrap(), SOURCE_RECORD);
        assert!(target.get::<TradeMsg>().is_none());
    }

    #[test]
    fn test_record_ref_mut_try_get() {
        let mut def = v1::InstrumentDefMsg::default();
        let target = RecordRefMut::from(&mut def);
        target.try_get::<v1::InstrumentDefMsg>().unwrap();
        assert!(
            matches!(target.try_get::<v3::InstrumentDefMsg>(), Err(e) if e.to_string().contains("has insufficient length"))
        );
        assert!(
            matches!(target.try_get::<MboMsg>(), Err(e) if e.to_string().contains("has incorrect rtype"))
        );
    }

    #[test]
    fn test_record_ref_mut_try_get_mut() {
        let mut mbo = SOURCE_RECORD;
        let mut target = RecordRefMut::from(&mut mbo);
        let rec = target.try_get_mut::<MboMsg>().unwrap();
        rec.price = 42;
        assert_eq!(mbo.price, 42);
    }

    #[test]
    fn test_record_ref_mut_get_mut() {
        let mut mbo = SOURCE_RECORD;
        {
            // The mutable borrow has to end before `mbo` is read again, which is what
            // makes these accessors sound.
            let mut target = RecordRefMut::from(&mut mbo);
            let rec = target.get_mut::<MboMsg>().unwrap();
            rec.size = 99;
        }
        assert_eq!(mbo.size, 99);
    }

    #[test]
    fn test_record_ref_mut_to_owned() {
        let mut mbo = SOURCE_RECORD;
        let target = RecordRefMut::from(&mut mbo);
        let owned = target.to_owned();
        assert_eq!(*owned.get::<MboMsg>().unwrap(), SOURCE_RECORD);
    }

    #[test]
    fn test_record_ref_mut_as_rec_ref() {
        let mut mbo = SOURCE_RECORD;
        let target = RecordRefMut::from(&mut mbo);
        let rec_ref: RecordRef = target.as_rec_ref();
        assert_eq!(*rec_ref.get::<MboMsg>().unwrap(), SOURCE_RECORD);
    }

    #[test]
    fn test_from_record_ref_mut_to_record_ref() {
        let mut mbo = SOURCE_RECORD;
        let target = RecordRefMut::from(&mut mbo);
        let rec_ref: RecordRef = target.into();
        assert_eq!(*rec_ref.get::<MboMsg>().unwrap(), SOURCE_RECORD);
    }
}
