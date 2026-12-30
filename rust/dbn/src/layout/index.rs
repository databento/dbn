use std::{
    num::NonZeroU16,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

use crate::{
    layout::{
        compare, DynField, FieldDef, FieldOffset, LabelDef, RecOffset, RecordLayout, StreamLayout,
        StructLayout, Verdict,
    },
    v4::{
        fields::{self, DecodeField, Field, FieldType},
        framing::is_framing_rtype,
        RecordHeader,
    },
    HasRType,
};

/// The resolved layout of one rtype in one stream: its record length, whether it can
/// be cast to a compiled struct, and its fields by ID.
///
/// A [`ResolvedRef`](crate::v4::ResolvedRef) carries a reference to the `RecordIndex`
/// of its rtype, which supplies the record's extent and its field offsets.
#[derive(Debug, Clone)]
pub struct RecordIndex {
    rtype: u16,
    record_len: Option<NonZeroU16>,
    verdict: Verdict,
    cast_len: u16,
    by_id: Box<[FieldDef]>,
    layout: RecordLayout,
    defs: Arc<StreamDefs>,
    stream_id: u64,
}

#[derive(Debug, Default)]
pub(crate) struct StreamDefs {
    struct_layouts: Vec<StructLayout>,
    label_defs: Vec<LabelDef>,
}

/// A validated [`StreamLayout`] with one [`RecordIndex`] per rtype, built once per
/// stream and never mutated, so it can be shared across threads in an
/// [`Arc`].
#[derive(Debug, Clone)]
pub struct LayoutIndex {
    records: Box<[RecordIndex]>,
    rtypes: Box<[u16]>,
    defs: Arc<StreamDefs>,
    framing: Box<[RecordIndex]>,
}

impl StreamDefs {
    pub(super) fn struct_layout(&self, def: &FieldDef) -> Option<&StructLayout> {
        self.struct_layouts.get(usize::from(def.def_index))
    }

    pub(super) fn label_def(&self, def: &FieldDef) -> Option<&LabelDef> {
        if fields::uses_label_def(def.type_id) && def.has_label_def() {
            self.label_defs.get(usize::from(def.def_index))
        } else {
            None
        }
    }
}

impl RecordIndex {
    fn new(
        stream: &StreamLayout,
        rec: &RecordLayout,
        compiled: &StreamLayout,
        defs: &Arc<StreamDefs>,
        stream_id: u64,
    ) -> Self {
        const ABSENT: FieldDef = FieldDef {
            field_id: u16::MAX,
            offset: 0,
            size: 0,
            type_id: fields::PADDING_ID,
            flags: 0,
            def_index: 0,
            scale: 0,
            _reserved: [0; 5],
        };
        let named = || rec.field_defs.iter().filter(|f| !f.is_padding());
        let len = named().map(|f| usize::from(f.field_id) + 1).max();
        let mut by_id = vec![ABSENT; len.unwrap_or(0)].into_boxed_slice();
        for def in named() {
            let slot = &mut by_id[usize::from(def.field_id)];
            if slot.is_padding() {
                *slot = *def;
            }
        }
        let verdict = compare::verdict(stream, rec, compiled);
        Self {
            rtype: rec.rtype,
            record_len: NonZeroU16::new(rec.record_size()),
            verdict,
            cast_len: if verdict == Verdict::Compiled {
                rec.record_size()
            } else {
                0
            },
            by_id,
            layout: rec.clone(),
            defs: Arc::clone(defs),
            stream_id,
        }
    }

    fn framing(rtype: u16, defs: &Arc<StreamDefs>, stream_id: u64) -> Self {
        Self {
            rtype,
            record_len: None,
            verdict: Verdict::Dynamic,
            cast_len: 0,
            by_id: Box::default(),
            layout: RecordLayout {
                rtype,
                schema: 0,
                base_record_size: 0,
                layout_hash: 0,
                name: String::new(),
                field_defs: Vec::new(),
                field_names: Vec::new(),
            },
            defs: Arc::clone(defs),
            stream_id,
        }
    }

    /// Returns the record type.
    #[inline]
    pub fn rtype(&self) -> u16 {
        self.rtype
    }

    /// Returns the length in bytes of every record of this rtype in the stream,
    /// extension fields included, or `None` for a framing rtype, whose records carry
    /// their own lengths.
    #[inline]
    pub fn record_len(&self) -> Option<NonZeroU16> {
        self.record_len
    }

    #[inline]
    pub(crate) fn extent(&self, header: &RecordHeader) -> usize {
        match self.record_len {
            Some(len) => usize::from(len.get()),
            None => header.record_size(),
        }
    }

    /// Returns whether records of this rtype can be cast to a compiled struct.
    #[inline]
    pub fn verdict(&self) -> Verdict {
        self.verdict
    }

    /// Returns the stream's layout for this rtype.
    #[inline]
    pub fn layout(&self) -> &RecordLayout {
        &self.layout
    }

    #[inline]
    pub(crate) fn cast_len(&self) -> u16 {
        self.cast_len
    }

    pub(super) fn defs(&self) -> &StreamDefs {
        &self.defs
    }

    #[inline]
    pub(super) fn stream_id(&self) -> u64 {
        self.stream_id
    }

    #[inline]
    pub(crate) fn def(&self, field_id: u16) -> Option<&FieldDef> {
        self.by_id
            .get(usize::from(field_id))
            .filter(|def| !def.is_padding())
    }

    #[inline]
    fn slot<T: FieldType>(&self, field: Field<T>) -> Option<&FieldDef> {
        let def = self
            .by_id
            .get(usize::from(field.id()))
            .filter(|def| def.fits::<T>())?;
        if let Some(labels) = T::LABELS {
            if self
                .defs
                .label_def(def)
                .is_some_and(|ld| ld.name != labels.name)
            {
                return None;
            }
        }
        Some(def)
    }

    #[inline]
    pub(crate) fn declares_def(&self, def: &FieldDef) -> bool {
        self.by_id.get(usize::from(def.field_id)) == Some(def)
    }

    #[inline]
    pub(crate) fn read<'r, T: DecodeField>(
        &self,
        bytes: &'r [u8],
        field: Field<T>,
    ) -> Option<T::Value<'r>> {
        self.read_declared(bytes, field).flatten()
    }

    #[inline]
    pub(crate) fn read_declared<'r, T: DecodeField>(
        &self,
        bytes: &'r [u8],
        field: Field<T>,
    ) -> Option<Option<T::Value<'r>>> {
        Some(self.slot(field)?.read::<T>(bytes))
    }
}

impl LayoutIndex {
    /// Builds an index from a stream's `layout`, deciding each rtype's [`Verdict`] by
    /// comparing its base against `compiled`, usually
    /// [`default_layout()`](crate::v4::layouts::default_layout). Pass a layout that
    /// also describes your own [`dbn_record`](crate::macros::dbn_record) types to cast
    /// records to them.
    ///
    /// # Errors
    /// This function returns an error if a record layout lacks a field its rtype
    /// requires, such as the `raw_symbol` of an instrument definition.
    pub fn new(layout: &StreamLayout, compiled: &StreamLayout) -> crate::Result<Self> {
        for rec in &layout.record_layouts {
            if let Some((_, name)) = crate::v4::layouts::required_fields(rec.rtype)
                .iter()
                .find(|(f, _)| !rec.has_field(*f))
            {
                return Err(crate::Error::layout(format!(
                    "record `{}`: missing required field `{name}`",
                    rec.name
                )));
            }
        }
        static NEXT_STREAM_ID: AtomicU64 = AtomicU64::new(0);
        let stream_id = NEXT_STREAM_ID.fetch_add(1, Ordering::Relaxed);
        let defs = Arc::new(StreamDefs {
            struct_layouts: layout.struct_layouts.clone(),
            label_defs: layout.label_defs.clone(),
        });
        Ok(Self {
            rtypes: layout.record_layouts.iter().map(|rec| rec.rtype).collect(),
            records: layout
                .record_layouts
                .iter()
                .map(|rec| RecordIndex::new(layout, rec, compiled, &defs, stream_id))
                .collect(),
            framing: (0x00F0..=0x00FF)
                .map(|rtype| RecordIndex::framing(rtype, &defs, stream_id))
                .collect(),
            defs,
        })
    }

    /// Returns the entry for `rtype`, or `None` if the stream declares no layout for
    /// it.
    #[inline]
    pub fn record(&self, rtype: u16) -> Option<&RecordIndex> {
        let pos = self.rtypes.iter().position(|&r| r == rtype)?;
        Some(&self.records[pos])
    }

    /// Returns the entries for every rtype the stream declares.
    #[inline]
    pub fn records(&self) -> &[RecordIndex] {
        &self.records
    }

    #[inline]
    pub(crate) fn entry(&self, rtype: u16) -> Option<&RecordIndex> {
        if is_framing_rtype(rtype) {
            self.framing.get(usize::from(rtype - 0x00F0))
        } else {
            self.record(rtype)
        }
    }

    /// A typed handle to `field` within `rtype`'s records. `None` if the field is
    /// absent for `rtype` or declared with a different type than `T`, including a
    /// different enum or bit set.
    ///
    /// Use [`rec_offset()`](Self::rec_offset) to resolve a field for every rtype of a
    /// record type at once.
    ///
    /// # Examples
    /// Resolve a field once, then read it from each record with
    /// [`ResolvedRef::field_at()`](crate::v4::ResolvedRef::field_at):
    ///
    /// ```
    /// use dbn::{
    ///     layout::LayoutIndex,
    ///     v4::{self, fields, layouts::default_layout, rtype, MboMsg, TradeMsg},
    /// };
    ///
    /// let index = LayoutIndex::new(default_layout(), default_layout())?;
    /// let price = index.offset_of(rtype::MBP_0, fields::PRICE).unwrap();
    /// for raw in [4_215_500_000_000, 4_215_750_000_000] {
    ///     let trade = TradeMsg {
    ///         price: raw,
    ///         ..Default::default()
    ///     };
    ///     let rec = index.resolve(v4::RecordRef::from(&trade))?;
    ///     assert_eq!(rec.field_at(price).unwrap().raw, raw);
    /// }
    ///
    /// // `MboMsg` holds its price at a different offset, and the handle's rtype keeps it
    /// // from misreading one
    /// let mbo = MboMsg::default();
    /// assert_ne!(index.offset_of(rtype::MBO, fields::PRICE).unwrap().offset(), price.offset());
    /// assert!(index.resolve(v4::RecordRef::from(&mbo))?.field_at(price).is_none());
    /// # Ok::<_, dbn::Error>(())
    /// ```
    pub fn offset_of<T: FieldType>(&self, rtype: u16, field: Field<T>) -> Option<FieldOffset<T>> {
        let def = *self.record(rtype)?.slot(field)?;
        Some(FieldOffset::from_def(rtype, def))
    }

    /// A handle to `field` within every rtype the stream declares for record type `R`,
    /// for reading it from each [`Ref<R>`](crate::v4::Ref) with
    /// [`Ref::field_at()`](crate::v4::Ref::field_at).
    ///
    /// # Errors
    /// This function returns an error if the stream declares no rtype of `R`, if one of
    /// `R`'s rtypes lacks `field` or declares it with a different type, or if `R`'s
    /// rtypes place it at different offsets. Use [`offset_of()`](Self::offset_of) per
    /// rtype for the last case.
    ///
    /// # Examples
    /// ```
    /// use dbn::{
    ///     layout::{LayoutIndex, StreamLayoutBuilder},
    ///     v4::{self, fields, layouts::default_layout, rtype, types::EnumChar, TradeMsg},
    /// };
    ///
    /// let mut sb = StreamLayoutBuilder::new(1, dbn::SYMBOL_CSTR_LEN as u16);
    /// let mut trades = sb.layout_of::<TradeMsg>(rtype::MBP_0);
    /// trades.finish_base();
    /// trades.field(fields::TRADE_CONDITION, "trade_condition");
    /// trades.finish();
    /// let index = LayoutIndex::new(&sb.build()?, default_layout())?;
    ///
    /// let trade_condition = index.rec_offset::<TradeMsg, EnumChar>(fields::TRADE_CONDITION)?;
    /// assert!(trade_condition.is_extension());
    /// # Ok::<_, dbn::Error>(())
    /// ```
    pub fn rec_offset<R, T>(&self, field: Field<T>) -> crate::Result<RecOffset<R, T>>
    where
        R: HasRType<Header = RecordHeader>,
        T: FieldType,
    {
        let name = std::any::type_name::<R>();
        let id = field.id();
        let mut defs = Vec::new();
        for rec in self.records.iter().filter(|rec| R::has_rtype(rec.rtype)) {
            let Some(def) = rec.slot(Field::<T>::new(id)) else {
                return Err(crate::Error::layout(format!(
                    "`{name}` rtype {:#06X} doesn't declare field {id:#06X} with the \
                     requested type",
                    rec.rtype
                )));
            };
            defs.push((rec.rtype, *def));
        }
        let Some(&(first_rtype, first)) = defs.first() else {
            return Err(crate::Error::layout(format!(
                "the stream declares no `{name}` record"
            )));
        };
        if defs.iter().any(|(_, def)| *def != first) {
            let rtypes = defs
                .iter()
                .map(|(rtype, def)| format!("{rtype:#06X} at offset {}", def.offset))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(crate::Error::layout(format!(
                "`{name}` rtypes disagree on field {id:#06X}: {rtypes}"
            )));
        }
        let stream_id = self.record(first_rtype).map_or(0, RecordIndex::stream_id);
        Ok(RecOffset::new(first, stream_id))
    }

    /// An untyped handle to the field named `name` within `rtype`'s records, or `None`
    /// if `rtype` has no such field.
    pub fn field_by_name(&self, rtype: u16, name: &str) -> Option<DynField<'_>> {
        let rec = self.record_layout(rtype)?;
        let (_, def) = rec
            .field_names
            .iter()
            .zip(&rec.field_defs)
            .find(|(field_name, def)| *field_name == name && !def.is_padding())?;
        self.field_by_id(rtype, def.field_id)
    }

    /// An untyped handle to the field with ID `field_id` within `rtype`'s records, or
    /// `None` if `rtype` has no such field.
    pub fn field_by_id(&self, rtype: u16, field_id: u16) -> Option<DynField<'_>> {
        let def = *self.record(rtype)?.def(field_id)?;
        Some(DynField {
            rtype,
            def,
            label_def: self.defs.label_def(&def),
        })
    }

    /// Whether `rtype`'s records can be cast to a compiled struct. `None` if the stream
    /// declares no layout for `rtype`.
    pub fn verdict(&self, rtype: u16) -> Option<Verdict> {
        self.record(rtype).map(RecordIndex::verdict)
    }

    pub(super) fn record_layout(&self, rtype: u16) -> Option<&RecordLayout> {
        self.record(rtype).map(RecordIndex::layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        layout::StreamLayoutBuilder,
        v4::{layouts::default_layout, rtype, OhlcvMsg, RecordBuf, TradeMsg},
        RecordHeaderMut, RecordMut,
    };

    fn ohlcv_with_ts_out(one_minute_channel_id: bool) -> LayoutIndex {
        let mut sb = StreamLayoutBuilder::new(1, 8);
        let mut second = sb.layout_of::<OhlcvMsg>(rtype::OHLCV_1S);
        second.finish_base();
        second.field(fields::TS_OUT, "ts_out");
        second.finish();
        let mut minute = sb.layout_of::<OhlcvMsg>(rtype::OHLCV_1M);
        minute.finish_base();
        if one_minute_channel_id {
            minute.field(fields::CHANNEL_ID, "channel_id");
        }
        minute.field(fields::TS_OUT, "ts_out");
        minute.finish();
        LayoutIndex::new(&sb.build().unwrap(), default_layout()).unwrap()
    }

    fn ohlcv_buf(index: &LayoutIndex, rtype: u16, ts_out: u64) -> RecordBuf<128> {
        let entry = index.record(rtype).unwrap();
        let offset = entry.def(fields::TS_OUT.id()).unwrap().offset;
        let mut buf = RecordBuf::<128>::from(OhlcvMsg {
            hd: RecordHeader::new::<OhlcvMsg>(rtype, 1, 2, 3),
            open: 4_000_000_000,
            high: 4_250_000_000,
            low: 3_750_000_000,
            close: 4_000_000_000,
            volume: 10,
        });
        // SAFETY: the buffer holds 128 bytes
        unsafe {
            buf.header_mut()
                .set_record_size(usize::from(entry.record_len().unwrap().get()))
        };
        buf.raw_buf_mut()[usize::from(offset)..][..8].copy_from_slice(&ts_out.to_le_bytes());
        buf
    }

    #[test]
    fn new_rejects_missing_required_field() {
        let mut layout = default_layout().clone();
        let def = layout
            .record_layouts
            .iter_mut()
            .find(|rec| rec.rtype == rtype::INSTRUMENT_DEF)
            .unwrap();
        let pos = def
            .field_defs
            .iter()
            .position(|f| f.field_id == fields::RAW_SYMBOL.id())
            .unwrap();
        def.field_defs.remove(pos);
        def.field_names.remove(pos);

        let err = LayoutIndex::new(&layout, default_layout()).unwrap_err();
        assert!(err.to_string().contains("raw_symbol"), "{err}");
    }

    #[test]
    fn record_scans_rtypes() {
        let index = LayoutIndex::new(default_layout(), default_layout()).unwrap();
        for rtype in [rtype::MBO, rtype::MBP_0, rtype::MBO, rtype::SYSTEM] {
            assert_eq!(index.record(rtype).unwrap().rtype(), rtype);
        }
        assert!(index.record(0x01A0).is_none());
        assert_eq!(index.records().len(), default_layout().record_layouts.len());
    }

    #[test]
    fn rec_offset_resolves_across_rtypes_that_agree() {
        let index = ohlcv_with_ts_out(false);
        let ts_out = index.rec_offset::<OhlcvMsg, _>(fields::TS_OUT).unwrap();
        assert!(ts_out.is_extension());
        for (rtype, value) in [(rtype::OHLCV_1S, 1_000), (rtype::OHLCV_1M, 2_000)] {
            let buf = ohlcv_buf(&index, rtype, value);
            let rec = index
                .resolve(buf.as_rec_ref())
                .unwrap()
                .try_get::<OhlcvMsg>()
                .unwrap();
            assert_eq!(rec.field_at(ts_out), Some(value));
            assert_eq!(rec.field(fields::TS_OUT), Some(value));
        }
    }

    #[test]
    fn rec_offset_names_rtypes_that_disagree() {
        let index = ohlcv_with_ts_out(true);
        let err = index
            .rec_offset::<OhlcvMsg, _>(fields::TS_OUT)
            .unwrap_err()
            .to_string();
        let base = std::mem::size_of::<OhlcvMsg>();
        assert!(err.contains(&format!("0x0020 at offset {base}")), "{err}");
        assert!(
            err.contains(&format!("0x0021 at offset {}", base + 8)),
            "{err}"
        );
        assert!(index.offset_of(rtype::OHLCV_1M, fields::TS_OUT).is_some());
    }

    #[test]
    fn rec_offset_rejects_an_rtype_lacking_the_field() {
        let mut sb = StreamLayoutBuilder::new(1, 8);
        let mut second = sb.layout_of::<OhlcvMsg>(rtype::OHLCV_1S);
        second.finish_base();
        second.field(fields::TS_OUT, "ts_out");
        second.finish();
        sb.layout_of::<OhlcvMsg>(rtype::OHLCV_1M).finish();
        let index = LayoutIndex::new(&sb.build().unwrap(), default_layout()).unwrap();
        let err = index
            .rec_offset::<OhlcvMsg, _>(fields::TS_OUT)
            .unwrap_err()
            .to_string();
        assert!(err.contains("rtype 0x0021 doesn't declare"), "{err}");
    }

    #[test]
    fn rec_field_at_checks_the_records_own_entry() {
        let ts_out_index = ohlcv_with_ts_out(false);
        let ts_out = ts_out_index
            .rec_offset::<OhlcvMsg, _>(fields::TS_OUT)
            .unwrap();
        let shifted_index = ohlcv_with_ts_out(true);
        let buf = ohlcv_buf(&shifted_index, rtype::OHLCV_1M, 3_000);
        let rec = shifted_index
            .resolve(buf.as_rec_ref())
            .unwrap()
            .try_get::<OhlcvMsg>()
            .unwrap();
        assert!(rec.field_at(ts_out).is_none());
        assert_eq!(rec.field(fields::TS_OUT), Some(3_000));
    }

    #[test]
    fn field_reads_check_the_type_tag() {
        let index = LayoutIndex::new(default_layout(), default_layout()).unwrap();
        let trade = TradeMsg {
            size: 7,
            ..Default::default()
        };
        let rec = index.resolve(crate::v4::RecordRef::from(&trade)).unwrap();
        assert_eq!(rec.field(fields::SIZE), Some(7));
        assert!(rec.field(Field::<u64>::new(fields::SIZE.id())).is_none());
        assert!(rec.field(Field::<u32>::new(u16::MAX)).is_none());
    }
}
