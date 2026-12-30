use std::{fmt, hash, marker::PhantomData, mem, ptr::NonNull};

use crate::{
    layout::{
        debug, BitSetValue, DynField, EnumValue, FieldOffset, LayoutIndex, RecordIndex, Verdict,
    },
    HasRType, Publisher, RType, Record,
};

use super::{
    fields::{DecodeField, Field},
    RecordHeader, RecordRef, Ref,
};

/// A reference to a DBN version 4 record bound to the [`RecordIndex`] of its rtype in
/// its stream, which supplies the record's extent and its field offsets. Built by
/// [`LayoutIndex::resolve()`] or a v4 decoder's `decode_resolved()`.
///
/// Unlike a [`RecordRef`], [`get()`](Self::get) and [`try_get()`](Self::try_get)
/// return a [`Ref`], which covers the whole record, extension fields included.
///
/// # Examples
/// ```
/// use dbn::{
///     layout::LayoutIndex,
///     v4::{self, layouts::default_layout, MboMsg, TradeMsg},
///     Record,
/// };
///
/// let index = LayoutIndex::new(default_layout(), default_layout())?;
/// let trade = TradeMsg {
///     price: 4_215_500_000_000,
///     ..Default::default()
/// };
/// let rec = index.resolve(v4::RecordRef::from(&trade))?;
/// assert!(!rec.has::<MboMsg>());
/// let trade_rec = rec.try_get::<TradeMsg>()?;
/// assert_eq!(trade_rec.price, 4_215_500_000_000);
/// assert_eq!(trade_rec.record_size(), trade.record_size());
/// # Ok::<_, dbn::Error>(())
/// ```
pub struct ResolvedRef<'a> {
    pub(super) ptr: NonNull<RecordHeader>,
    index: &'a RecordIndex,
    _marker: PhantomData<&'a RecordHeader>,
}

// Safety: `ResolvedRef` has the semantics of a shared reference to the record and its
// index.
unsafe impl Send for ResolvedRef<'_> {}
unsafe impl Sync for ResolvedRef<'_> {}

impl<'a> ResolvedRef<'a> {
    /// Resolves the DBN version 4 record at the start of `bytes` against the stream's
    /// `index`.
    ///
    /// # Errors
    /// This function returns an error if `index` declares no layout for the record's
    /// rtype or a different length for it, or if `bytes` is shorter than the length in
    /// the record's header.
    ///
    /// # Safety
    /// `bytes` must be aligned to 8 bytes and begin with a DBN version 4 record header.
    #[inline]
    pub unsafe fn new(bytes: &'a [u8], index: &'a LayoutIndex) -> crate::Result<Self> {
        let rec = RecordRef::new(bytes);
        let record_size = rec.header().record_size();
        if bytes.len() < record_size {
            return Err(crate::Error::decode(format!(
                "buffer of {} bytes is shorter than the record's length {record_size}",
                bytes.len()
            )));
        }
        index.resolve(rec)
    }

    #[inline]
    pub(crate) fn with_index(rec: RecordRef<'a>, index: &'a RecordIndex) -> Self {
        Self {
            // Derived from the whole record's bytes to keep provenance over all of them
            ptr: NonNull::from(rec.as_ref()).cast(),
            index,
            _marker: PhantomData,
        }
    }

    /// Returns a reference to the record header.
    #[inline]
    pub fn header(&self) -> &'a RecordHeader {
        // Safety: `ptr` points to a valid header for `'a`
        unsafe { self.ptr.as_ref() }
    }

    /// Returns the [`RecordIndex`] of the record's rtype in its stream.
    #[inline]
    pub fn index(&self) -> &'a RecordIndex {
        self.index
    }

    /// Returns `true` if the record's rtype is one of `T`'s.
    #[inline]
    pub fn has<T: HasRType<Header = RecordHeader>>(&self) -> bool {
        T::has_rtype(self.header().rtype)
    }

    /// Reads `field`. `None` if the record's rtype doesn't declare it with type `T`,
    /// including the same enum or bit set, or its bytes don't form a valid value.
    ///
    /// # Examples
    /// ```
    /// use dbn::{
    ///     layout::LayoutIndex,
    ///     v4::{self, fields, layouts::default_layout, TradeMsg},
    /// };
    ///
    /// let index = LayoutIndex::new(default_layout(), default_layout())?;
    /// let trade = TradeMsg {
    ///     size: 7,
    ///     ..Default::default()
    /// };
    /// let rec = index.resolve(v4::RecordRef::from(&trade))?;
    /// assert_eq!(rec.field(fields::SIZE), Some(7));
    /// // The default layout declares no `ts_out` for trades
    /// assert!(rec.field(fields::TS_OUT).is_none());
    /// # Ok::<_, dbn::Error>(())
    /// ```
    #[inline]
    pub fn field<T: DecodeField>(&self, field: Field<T>) -> Option<T::Value<'a>> {
        self.index.read(self.bytes(), field)
    }

    #[inline]
    pub(crate) fn declared_field<T: DecodeField>(
        &self,
        field: Field<T>,
    ) -> Option<Option<T::Value<'a>>> {
        self.index.read_declared(self.bytes(), field)
    }

    /// Reads a field from a [`FieldOffset`] resolved once with
    /// [`LayoutIndex::offset_of()`], skipping the per-call lookup by ID. `None` if the
    /// offset was resolved for another rtype or doesn't match the field the record's
    /// [`RecordIndex`] declares.
    #[inline]
    pub fn field_at<T: DecodeField>(&self, offset: FieldOffset<T>) -> Option<T::Value<'a>> {
        offset.read(self.index, self.bytes())
    }

    /// Reads an enum `field` of any width. `None` if `field` was resolved for another
    /// rtype or stream, or isn't an enum.
    ///
    /// # Examples
    /// ```
    /// use dbn::{
    ///     layout::LayoutIndex,
    ///     v4::{self, layouts::default_layout, rtype, MboMsg},
    ///     Side,
    /// };
    ///
    /// let index = LayoutIndex::new(default_layout(), default_layout())?;
    /// let side = index.field_by_name(rtype::MBO, "side").unwrap();
    /// let mbo = MboMsg {
    ///     side: Side::Ask as std::ffi::c_char,
    ///     ..Default::default()
    /// };
    ///
    /// let value = index.resolve(v4::RecordRef::from(&mbo))?.enum_at(&side).unwrap();
    /// assert_eq!(value.enum_name(), Some("Side"));
    /// assert_eq!(value.label(), Some("ASK"));
    /// # Ok::<_, dbn::Error>(())
    /// ```
    #[inline]
    pub fn enum_at<'f>(&self, field: &DynField<'f>) -> Option<EnumValue<'f>> {
        field.enum_in(self.index, self.bytes())
    }

    /// Reads a bit set `field` of any width. `None` if `field` was resolved for another
    /// rtype or stream, or isn't a bit set.
    #[inline]
    pub fn bit_set_at<'f>(&self, field: &DynField<'f>) -> Option<BitSetValue<'f>> {
        field.bit_set_in(self.index, self.bytes())
    }

    /// Returns a [`Debug`](fmt::Debug) view of the record that names every field its
    /// [`RecordIndex`] declares, extension fields included, in memory order. Labeled
    /// enums and bit sets print their labels.
    pub fn debug_with(&self) -> impl fmt::Debug + 'a {
        let (index, bytes) = (self.index, self.bytes());
        fmt::from_fn(move |f| debug::fmt_record(f, index, bytes))
    }

    /// Returns a [`Ref`] for the record if it's a `T`, or `None` if it's another record
    /// type.
    ///
    /// # Panics
    /// This function panics if the record has `T`'s rtype but its stream's layout
    /// doesn't match `T`'s compiled base or the record is shorter than `T`. Use
    /// [`try_get()`](Self::try_get) to handle this gracefully.
    #[inline]
    pub fn get<T: HasRType<Header = RecordHeader>>(&self) -> Option<Ref<'a, T>> {
        if !self.has::<T>() {
            return None;
        }
        if !self.can_cast::<T>() {
            panic!(
                "Malformed `{}` record: {}",
                std::any::type_name::<T>(),
                self.cast_failure()
            );
        }
        // Safety: checked rtype, verdict and length
        Some(unsafe { self.get_unchecked() })
    }

    /// Returns a [`Ref`] for the record if it's a `T`.
    ///
    /// # Errors
    /// This function returns an error if the record isn't a `T`, its stream's layout
    /// doesn't match `T`'s compiled base, or it's shorter than `T`.
    #[inline]
    pub fn try_get<T: HasRType<Header = RecordHeader>>(&self) -> crate::Result<Ref<'a, T>> {
        if !self.has::<T>() || !self.can_cast::<T>() {
            return Err(self.cast_error::<T>());
        }
        // Safety: checked rtype, verdict and length
        Ok(unsafe { self.get_unchecked() })
    }

    /// Returns a [`Ref`] for the record without checking it's a `T`.
    ///
    /// # Safety
    /// The caller needs to validate the record is a `T` whose layout matches `T`'s
    /// compiled base.
    #[inline]
    pub unsafe fn get_unchecked<T: HasRType<Header = RecordHeader>>(&self) -> Ref<'a, T> {
        debug_assert!(self.can_cast::<T>());
        Ref {
            inner: *self,
            _marker: PhantomData,
        }
    }

    #[inline]
    pub(super) fn bytes(&self) -> &'a [u8] {
        // Safety: `ptr` has provenance over the record's length in its header, which
        // `resolve` checked equals the index's extent
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr().cast::<u8>(), self.record_size()) }
    }

    #[inline]
    fn can_cast<T>(&self) -> bool {
        mem::size_of::<T>() <= usize::from(self.index.cast_len())
    }

    #[cold]
    #[inline(never)]
    fn cast_error<T: HasRType<Header = RecordHeader>>(&self) -> crate::Error {
        let msg = if self.has::<T>() {
            self.cast_failure()
        } else {
            "has incorrect rtype"
        };
        crate::Error::conversion::<T>(format_args!("{self:?} {msg}"))
    }

    fn cast_failure(&self) -> &'static str {
        if self.index.verdict() != Verdict::Compiled {
            "doesn't match the compiled layout"
        } else {
            "has insufficient length, may be an earlier version of this record"
        }
    }
}

impl LayoutIndex {
    /// Binds `rec` to the [`RecordIndex`] of its rtype.
    ///
    /// # Errors
    /// This function returns an error if the stream's layout declares no record with
    /// `rec`'s rtype or declares a different length for it.
    #[inline]
    pub fn resolve<'a>(&'a self, rec: RecordRef<'a>) -> crate::Result<ResolvedRef<'a>> {
        let header = rec.header();
        let Some(entry) = self.entry(header.rtype) else {
            return Err(undeclared_rtype(header.rtype));
        };
        if entry.extent(header) != header.record_size() {
            return Err(length_mismatch(header, entry.extent(header)));
        }
        Ok(ResolvedRef::with_index(rec, entry))
    }
}

#[cold]
#[inline(never)]
fn undeclared_rtype(rtype: u16) -> crate::Error {
    crate::Error::decode(format!(
        "the stream's layout declares no record with rtype {rtype:#06X}"
    ))
}

#[cold]
#[inline(never)]
fn length_mismatch(header: &RecordHeader, declared: usize) -> crate::Error {
    crate::Error::decode(format!(
        "record with rtype {:#06X} has length {}, but the stream's layout declares {declared}",
        header.rtype,
        header.record_size(),
    ))
}

impl Clone for ResolvedRef<'_> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl Copy for ResolvedRef<'_> {}

impl<'a> AsRef<[u8]> for ResolvedRef<'a> {
    #[inline]
    fn as_ref(&self) -> &'a [u8] {
        self.bytes()
    }
}

impl Record for ResolvedRef<'_> {
    type Header = RecordHeader;

    #[inline]
    fn record_size(&self) -> usize {
        self.index.extent(self.header())
    }

    #[inline]
    fn rtype(&self) -> crate::Result<RType> {
        self.header().rtype()
    }

    #[inline]
    fn raw_rtype(&self) -> u16 {
        self.header().rtype
    }

    #[inline]
    fn publisher_id(&self) -> u16 {
        self.header().publisher_id
    }

    #[inline]
    fn publisher(&self) -> crate::Result<Publisher> {
        self.header().publisher()
    }

    #[inline]
    fn instrument_id(&self) -> u64 {
        self.header().instrument_id
    }

    #[inline]
    fn raw_ts_event(&self) -> u64 {
        self.header().ts_event
    }

    #[inline]
    fn raw_index_ts(&self) -> u64 {
        RecordRef::from(*self).raw_index_ts()
    }
}

impl hash::Hash for ResolvedRef<'_> {
    fn hash<S: hash::Hasher>(&self, state: &mut S) {
        self.as_ref().hash(state);
    }
}

impl PartialEq for ResolvedRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.as_ref() == other.as_ref()
    }
}

impl Eq for ResolvedRef<'_> {}

impl fmt::Debug for ResolvedRef<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedRef")
            .field(
                "ptr",
                &format_args!("{:?} --> {:?}", self.ptr, self.header()),
            )
            .field("record_len", &self.record_size())
            .finish()
    }
}

impl<'a> From<ResolvedRef<'a>> for RecordRef<'a> {
    #[inline]
    fn from(rec: ResolvedRef<'a>) -> Self {
        // Safety: `ptr` points to a valid record with provenance over all of it for `'a`
        unsafe { RecordRef::unchecked_from_header(rec.ptr.as_ptr()) }
    }
}

impl<'a, T> From<Ref<'a, T>> for ResolvedRef<'a> {
    #[inline]
    fn from(rec: Ref<'a, T>) -> Self {
        rec.inner
    }
}

impl<'a, T> From<Ref<'a, T>> for RecordRef<'a> {
    #[inline]
    fn from(rec: Ref<'a, T>) -> Self {
        rec.inner.into()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::hash_map::DefaultHasher,
        hash::{Hash, Hasher},
        mem::size_of,
    };

    use super::*;
    use crate::{
        layout::StreamLayoutBuilder,
        test_utils::{
            as_ref, trade_v4, trade_v4_with_trade_condition, trades_with_trade_condition,
        },
        v4::{layouts::default_layout, rtype, types::Char, MboMsg, TradeMsg},
        Schema,
    };

    fn hash_of(value: impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    fn trade_condition_index() -> (LayoutIndex, Vec<u64>, Vec<u64>) {
        let metadata = trades_with_trade_condition::<Char>();
        let index = LayoutIndex::new(metadata.layout.as_ref().unwrap(), default_layout()).unwrap();
        (
            index,
            trade_v4_with_trade_condition(&metadata, b"@"),
            trade_v4_with_trade_condition(&metadata, b"T"),
        )
    }

    #[test]
    fn ref_sizes() {
        assert_eq!(size_of::<crate::RecordRef>(), size_of::<usize>());
        assert_eq!(size_of::<RecordRef>(), size_of::<usize>());
        assert_eq!(size_of::<ResolvedRef>(), 2 * size_of::<usize>());
        assert_eq!(size_of::<Option<ResolvedRef>>(), size_of::<ResolvedRef>());
        assert_eq!(size_of::<Ref<TradeMsg>>(), 2 * size_of::<usize>());
    }

    #[test]
    fn rec_covers_extension_fields() {
        let (index, trade, _) = trade_condition_index();
        let resolved = index.resolve(as_ref(&trade)).unwrap();
        let rec = resolved.try_get::<TradeMsg>().unwrap();

        assert_eq!(rec.price, trade_v4().price);
        assert!(rec.record_size() > size_of::<TradeMsg>());
        assert_eq!(rec.as_ref(), as_ref(&trade).as_ref());
        assert_eq!(resolved.as_ref(), rec.as_ref());
        assert_eq!(RecordRef::from(rec).as_ref(), rec.as_ref());
        assert_eq!(ResolvedRef::from(rec), resolved);
    }

    #[test]
    fn rec_eq_and_hash_cover_extension_fields() {
        let (index, at, t) = trade_condition_index();
        let at = index.resolve(as_ref(&at)).unwrap();
        let t = index.resolve(as_ref(&t)).unwrap();
        let at_rec = at.try_get::<TradeMsg>().unwrap();
        let t_rec = t.try_get::<TradeMsg>().unwrap();

        assert_eq!(*at_rec, *t_rec);
        assert_ne!(at_rec, t_rec);
        assert_ne!(at, t);
        assert_ne!(hash_of(at_rec), hash_of(t_rec));
        assert_eq!(at_rec, at_rec.clone());
    }

    #[test]
    fn resolve_rejects_undeclared_rtype() {
        let (index, _, _) = trade_condition_index();
        let mbo = MboMsg::default();
        let err = index.resolve(RecordRef::from(&mbo)).unwrap_err();
        assert!(err.to_string().contains("declares no record"), "{err}");
    }

    #[test]
    fn resolve_rejects_length_mismatch() {
        let (index, _, _) = trade_condition_index();
        let trade = trade_v4();
        let err = index.resolve(RecordRef::from(&trade)).unwrap_err();
        assert!(err.to_string().contains("has length"), "{err}");
    }

    #[test]
    fn try_get_checks_rtype_and_verdict() {
        let index = LayoutIndex::new(default_layout(), default_layout()).unwrap();
        let trade = trade_v4();
        let resolved = index.resolve(RecordRef::from(&trade)).unwrap();
        assert!(resolved.try_get::<MboMsg>().is_err());
        assert!(resolved.get::<MboMsg>().is_none());
        assert!(resolved.get::<TradeMsg>().is_some());

        let mut sb = StreamLayoutBuilder::new(1, crate::SYMBOL_CSTR_LEN as u16);
        let mut r = sb.record(rtype::MBP_0, Schema::Trades as u16, "TradeMsg");
        r.field(crate::v4::fields::SIZE, "size");
        r.at(size_of::<TradeMsg>());
        r.finish();
        let dynamic = LayoutIndex::new(&sb.build().unwrap(), default_layout()).unwrap();
        let resolved = dynamic.resolve(RecordRef::from(&trade)).unwrap();
        assert_eq!(resolved.index().verdict(), Verdict::Dynamic);
        let err = resolved.try_get::<TradeMsg>().unwrap_err();
        assert!(err.to_string().contains("compiled layout"), "{err}");
    }

    #[test]
    fn raw_bytes_constructor_resolves() {
        let (index, trade, _) = trade_condition_index();
        let rec = as_ref(&trade);
        let bytes = rec.as_ref();
        // SAFETY: `bytes` is aligned and holds a complete v4 record
        let resolved = unsafe { ResolvedRef::new(bytes, &index) }.unwrap();
        assert_eq!(resolved.as_ref(), bytes);
        assert_eq!(resolved.index().rtype(), rtype::MBP_0);
    }
}
