use std::{fmt, hash, marker::PhantomData, ops::Deref};

use crate::{
    layout::{BitSetValue, DynField, EnumValue, RecOffset, RecordIndex},
    HasRType, Publisher, RType, Record,
};

use super::{
    fields::{DecodeField, Field},
    RecordHeader, ResolvedRef,
};

/// A reference to a DBN version 4 record known to hold a `T`, returned by
/// [`ResolvedRef::try_get()`](super::ResolvedRef::try_get).
///
/// It dereferences to the base struct `T` for struct field syntax, while
/// [`Record`], [`AsRef<[u8]>`](AsRef), [`Hash`](hash::Hash) and [`Eq`] cover the whole
/// record, extension fields included. Like a [`ResolvedRef`](super::ResolvedRef), it
/// carries the [`RecordIndex`] of its rtype in its stream.
///
/// # Examples
/// ```
/// use dbn::{
///     layout::LayoutIndex,
///     v4::{self, layouts::default_layout, TradeMsg},
///     Record,
/// };
///
/// let index = LayoutIndex::new(default_layout(), default_layout())?;
/// let trade = TradeMsg {
///     price: 4_215_500_000_000,
///     ..Default::default()
/// };
/// let rec = index.resolve(v4::RecordRef::from(&trade))?;
/// let trade_rec = rec.try_get::<TradeMsg>()?;
/// assert_eq!(trade_rec.price, 4_215_500_000_000);
/// assert_eq!(trade_rec.record_size(), trade.record_size());
/// # Ok::<_, dbn::Error>(())
/// ```
pub struct Ref<'a, T> {
    // Invariant: the record is a `T` whose layout matches `T`'s compiled base
    pub(super) inner: ResolvedRef<'a>,
    pub(super) _marker: PhantomData<&'a T>,
}

impl<'a, T: HasRType<Header = RecordHeader>> Ref<'a, T> {
    /// Returns the [`RecordIndex`] of the record's rtype in its stream.
    #[inline]
    pub fn index(&self) -> &'a RecordIndex {
        self.inner.index()
    }

    /// Reads `field`, including fields the base struct doesn't hold. `None` if the
    /// record's rtype doesn't declare it with type `F`, including the same enum or bit
    /// set, or its bytes don't form a valid value.
    #[inline]
    pub fn field<F: DecodeField>(&self, field: Field<F>) -> Option<F::Value<'a>> {
        self.inner.field(field)
    }

    #[inline]
    pub(crate) fn declared_field<F: DecodeField>(
        &self,
        field: Field<F>,
    ) -> Option<Option<F::Value<'a>>> {
        self.inner.declared_field(field)
    }

    /// Reads a field from a [`RecOffset`] resolved once for every rtype of `T` with
    /// [`LayoutIndex::rec_offset()`](crate::layout::LayoutIndex::rec_offset). `None`
    /// if the offset doesn't match the field the record's [`RecordIndex`] declares.
    ///
    /// # Examples
    /// ```
    /// use dbn::{
    ///     layout::LayoutIndex,
    ///     v4::{self, fields, layouts::default_layout, TradeMsg},
    /// };
    ///
    /// let index = LayoutIndex::new(default_layout(), default_layout())?;
    /// let size = index.rec_offset::<TradeMsg, _>(fields::SIZE)?;
    /// let trade = TradeMsg {
    ///     size: 7,
    ///     ..Default::default()
    /// };
    /// let rec = index.resolve(v4::RecordRef::from(&trade))?.try_get::<TradeMsg>()?;
    /// assert_eq!(rec.field_at(size), Some(7));
    /// # Ok::<_, dbn::Error>(())
    /// ```
    ///
    /// An offset resolved for another record type doesn't compile:
    /// ```compile_fail,E0308
    /// use dbn::{
    ///     layout::LayoutIndex,
    ///     v4::{self, fields, layouts::default_layout, MboMsg, TradeMsg},
    /// };
    ///
    /// let index = LayoutIndex::new(default_layout(), default_layout())?;
    /// let size = index.rec_offset::<MboMsg, _>(fields::SIZE)?;
    /// let trade = TradeMsg::default();
    /// let rec = index.resolve(v4::RecordRef::from(&trade))?.try_get::<TradeMsg>()?;
    /// rec.field_at(size);
    /// # Ok::<_, dbn::Error>(())
    /// ```
    #[inline]
    pub fn field_at<F: DecodeField>(&self, offset: RecOffset<T, F>) -> Option<F::Value<'a>> {
        offset.read(self.inner.index(), self.inner.bytes())
    }

    /// Reads an enum `field` of any width. `None` if `field` was resolved for another
    /// rtype or stream, or isn't an enum.
    #[inline]
    pub fn enum_at<'f>(&self, field: &DynField<'f>) -> Option<EnumValue<'f>> {
        self.inner.enum_at(field)
    }

    /// Reads a bit set `field` of any width. `None` if `field` was resolved for another
    /// rtype or stream, or isn't a bit set.
    #[inline]
    pub fn bit_set_at<'f>(&self, field: &DynField<'f>) -> Option<BitSetValue<'f>> {
        self.inner.bit_set_at(field)
    }

    /// Returns a [`Debug`](fmt::Debug) view of the record that names every field its
    /// [`RecordIndex`] declares, extension fields included, in memory order. Labeled
    /// enums and bit sets print their labels.
    pub fn debug_with(&self) -> impl fmt::Debug + 'a {
        self.inner.debug_with()
    }
}

impl<'a, T> Ref<'a, T> {
    /// Returns the base struct for the lifetime of the record. Like
    /// [`deref()`](Deref::deref), it covers only the struct's own fields.
    #[inline]
    pub fn base(self) -> &'a T {
        // Safety: `inner` points to a `T` with provenance over the whole record for `'a`
        unsafe { self.inner.ptr.cast::<T>().as_ref() }
    }
}

impl<T> Clone for Ref<'_, T> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Ref<'_, T> {}

impl<T> Deref for Ref<'_, T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        self.base()
    }
}

impl<'a, T> AsRef<[u8]> for Ref<'a, T> {
    #[inline]
    fn as_ref(&self) -> &'a [u8] {
        self.inner.bytes()
    }
}

impl<T: HasRType<Header = RecordHeader>> Record for Ref<'_, T> {
    type Header = RecordHeader;

    #[inline]
    fn record_size(&self) -> usize {
        self.inner.record_size()
    }

    #[inline]
    fn rtype(&self) -> crate::Result<RType> {
        self.inner.rtype()
    }

    #[inline]
    fn raw_rtype(&self) -> u16 {
        self.inner.raw_rtype()
    }

    #[inline]
    fn publisher_id(&self) -> u16 {
        self.inner.publisher_id()
    }

    #[inline]
    fn publisher(&self) -> crate::Result<Publisher> {
        self.inner.publisher()
    }

    #[inline]
    fn instrument_id(&self) -> u64 {
        self.inner.instrument_id()
    }

    #[inline]
    fn raw_ts_event(&self) -> u64 {
        self.inner.raw_ts_event()
    }

    #[inline]
    fn raw_index_ts(&self) -> u64 {
        T::raw_index_ts(self)
    }
}

impl<T> hash::Hash for Ref<'_, T> {
    fn hash<S: hash::Hasher>(&self, state: &mut S) {
        self.inner.hash(state);
    }
}

impl<T> PartialEq for Ref<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}

impl<T> Eq for Ref<'_, T> {}

impl<T: fmt::Debug> fmt::Debug for Ref<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ref")
            .field("base", &**self)
            .field("record_len", &self.inner.record_size())
            .finish()
    }
}
