use std::collections::HashSet;

use crate::{
    layout::{compare, FieldDef, StreamLayout, StructLayout},
    v4::{
        fields::{self, FieldType},
        types::Decimal,
        RecordHeader,
    },
};

/// Validates a [`StreamLayout`] before any field access, rejecting a malformed table
/// as a decode error.
pub(crate) fn validate(layout: &StreamLayout, symbol_cstr_len: u16) -> crate::Result<()> {
    for sd in &layout.struct_layouts {
        let align = sd.align();
        if !sd.size.is_multiple_of(align) {
            return Err(err(
                &sd.name,
                &format!(
                    "size {} is not a multiple of its {align}-byte alignment",
                    sd.size
                ),
            ));
        }
        check_fields(
            &sd.name,
            &sd.field_defs,
            &sd.field_names,
            sd.size,
            false,
            layout,
        )?;
    }
    let header_size = std::mem::size_of::<RecordHeader>() as u16;
    let mut rtypes = HashSet::new();
    for rec in &layout.record_layouts {
        if !rtypes.insert(rec.rtype) {
            return Err(err(
                &rec.name,
                &format!("duplicate rtype {:#06X}", rec.rtype),
            ));
        }
        if rec.rtype & 0x00FF == u16::from(b'N') {
            return Err(err(
                &rec.name,
                &format!(
                    "rtype {:#06X} is reserved: its low byte matches the metadata magic",
                    rec.rtype
                ),
            ));
        }
        if rec.base_record_size < header_size {
            return Err(err(&rec.name, "base_record_size smaller than the header"));
        }
        if rec.base_record_size % 8 != 0 {
            return Err(err(&rec.name, "base_record_size not a multiple of 8"));
        }
        // The header is one of `field_defs`, so a record's coverage starts at 0 like a
        // struct's rather than past the header.
        check_fields(
            &rec.name,
            &rec.field_defs,
            &rec.field_names,
            rec.base_record_size,
            true,
            layout,
        )?;
        if rec.record_size() % 8 != 0 {
            return Err(err(
                &rec.name,
                "record size with extensions not a multiple of 8",
            ));
        }
        for &(f, name) in crate::v4::layouts::required_fields(rec.rtype) {
            let Some(def) = rec
                .field_defs
                .iter()
                .find(|def| def.field_id == f.id() && def.type_id == f.type_id())
            else {
                return Err(err(
                    &rec.name,
                    &format!("missing required field `{name}` ({:#06X})", f.id()),
                ));
            };
            if def.size != symbol_cstr_len {
                return Err(err(
                    &rec.name,
                    &format!(
                        "required field `{name}` size {} differs from the stream's symbol width {symbol_cstr_len}",
                        def.size
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Checks alignment, bounds, and coverage for one field sequence.
///
/// The non-extension fields (including padding) must tile `[0, base)` with no gap
/// or overlap; extension fields must be contiguous and ascending from `base`.
fn check_fields(
    ctx: &str,
    defs: &[FieldDef],
    names: &[String],
    base: u16,
    is_record: bool,
    layout: &StreamLayout,
) -> crate::Result<()> {
    if defs.len() != names.len() {
        return Err(err(
            ctx,
            &format!("{} fields but {} field names", defs.len(), names.len()),
        ));
    }
    let mut base_spans: Vec<(u16, u16)> = Vec::new();
    let mut ext_spans: Vec<(u16, u16)> = Vec::new();
    let mut field_ids = HashSet::new();
    for f in defs {
        if !f.is_padding() && !field_ids.insert(f.field_id) {
            return Err(err(ctx, &format!("duplicate field id {}", f.field_id)));
        }
        let nested = check_def_index(ctx, f, is_record, layout)?;
        // every offset lands on its type's natural alignment.
        let align = field_align(f, nested);
        if align > 1 && f.offset % align != 0 {
            return Err(err(
                ctx,
                &format!(
                    "field {} offset {} not {align}-aligned",
                    f.field_id, f.offset
                ),
            ));
        }
        if f.size == 0 {
            return Err(err(ctx, &format!("field {} has size 0", f.field_id)));
        }
        check_size(ctx, f, nested)?;
        if f.type_id == <Decimal as FieldType>::TYPE_ID && f.scale != -9 {
            return Err(err(
                ctx,
                &format!(
                    "field {} scale {} is unsupported, only -9 is currently supported",
                    f.field_id, f.scale
                ),
            ));
        }
        let end = f.offset.checked_add(f.size).ok_or_else(|| {
            err(
                ctx,
                &format!("field {} offset+size overflows u16", f.field_id),
            )
        })?;
        let in_ext = is_record && f.offset >= base;
        if !f.is_padding() && f.is_extension() != in_ext {
            return Err(err(
                ctx,
                &format!(
                    "field {} at {} is {}flagged an extension but {}base {base}",
                    f.field_id,
                    f.offset,
                    if f.is_extension() { "" } else { "not " },
                    if in_ext { "sits past " } else { "is within " },
                ),
            ));
        }
        if in_ext {
            ext_spans.push((f.offset, end));
        } else {
            if end > base {
                return Err(err(
                    ctx,
                    &format!("field {} ends at {end}, past base {base}", f.field_id),
                ));
            }
            base_spans.push((f.offset, end));
        }
    }
    // the base region is tiled exactly.
    base_spans.sort_unstable();
    let mut cursor = 0;
    for (offset, end) in base_spans {
        if offset != cursor {
            return Err(err(
                ctx,
                &format!("base coverage gap or overlap: expected {cursor}, found {offset}"),
            ));
        }
        cursor = end;
    }
    if cursor != base {
        return Err(err(
            ctx,
            &format!("base region [0, {base}) not fully covered (reached {cursor})"),
        ));
    }
    // extensions are contiguous and ascending from the base.
    ext_spans.sort_unstable();
    let mut ext_cursor = base;
    for (offset, end) in ext_spans {
        if offset != ext_cursor {
            return Err(err(
                ctx,
                &format!("extension gap: expected {ext_cursor}, found {offset}"),
            ));
        }
        ext_cursor = end;
    }
    Ok(())
}

/// Returns the struct a `Struct` field references.
fn check_def_index<'a>(
    ctx: &str,
    f: &FieldDef,
    is_record: bool,
    layout: &'a StreamLayout,
) -> crate::Result<Option<&'a StructLayout>> {
    let (len, table) = if f.type_id == fields::STRUCT_ID {
        if !is_record {
            return Err(err(
                ctx,
                &format!("field {} nests a struct within a struct", f.field_id),
            ));
        }
        if let Some(sd) = layout.struct_layouts.get(usize::from(f.def_index)) {
            return Ok(Some(sd));
        }
        (layout.struct_layouts.len(), "struct_layouts")
    } else if fields::uses_label_def(f.type_id) && f.has_label_def() {
        if usize::from(f.def_index) < layout.label_defs.len() {
            return Ok(None);
        }
        (layout.label_defs.len(), "label_defs")
    } else {
        return Ok(None);
    };
    Err(err(
        ctx,
        &format!(
            "field {} def_index {} out of range for {table} of length {len}",
            f.field_id, f.def_index
        ),
    ))
}

fn check_size(ctx: &str, f: &FieldDef, nested: Option<&StructLayout>) -> crate::Result<()> {
    let width = if let Some(sd) = nested {
        sd.size
    } else if let Some(width) = fields::scalar_size(f.type_id) {
        width
    } else {
        return Ok(());
    };
    if f.size == width || (f.is_array() && f.size.is_multiple_of(width)) {
        return Ok(());
    }
    Err(err(
        ctx,
        &format!(
            "field {} size {} doesn't fit its {width}-byte type",
            f.field_id, f.size
        ),
    ))
}

/// The natural alignment of a field: the scalar type's width, a nested struct's
/// alignment, or 1 for padding. Computed independently of the builder so the validator
/// checks rather than trusts the layout's origin.
fn field_align(f: &FieldDef, nested: Option<&StructLayout>) -> u16 {
    if f.is_padding() {
        return 1;
    }
    if let Some(sd) = nested {
        return sd.align();
    }
    fields::scalar_size(f.type_id).unwrap_or(1)
}

pub(crate) fn validate_for_metadata(
    layout: &StreamLayout,
    symbol_cstr_len: u16,
    ts_out: bool,
) -> crate::Result<()> {
    validate(layout, symbol_cstr_len)?;
    check_compiled_rtypes(layout)?;
    for rec in &layout.record_layouts {
        if rec.has_field(fields::TS_OUT) != ts_out {
            return Err(err(
                &rec.name,
                &format!(
                    "{} a `ts_out` field, but the metadata has ts_out {ts_out}",
                    if ts_out { "lacks" } else { "declares" }
                ),
            ));
        }
    }
    Ok(())
}

pub(crate) fn check_compiled_rtypes(layout: &StreamLayout) -> crate::Result<()> {
    let compiled = crate::v4::layouts::default_layout();
    for rec in &layout.record_layouts {
        let Some(compiled_rec) = compiled.record_layout(rec.rtype) else {
            continue;
        };
        if compare::is_repacked(layout, rec, compiled, compiled_rec) {
            return Err(err(
                &rec.name,
                &format!(
                    "repacks the base of rtype {:#06X}'s compiled `{}` layout; a repacked \
                     layout requires a new rtype",
                    rec.rtype, compiled_rec.name
                ),
            ));
        }
    }
    Ok(())
}

fn err(ctx: &str, msg: &str) -> crate::Error {
    crate::Error::layout(format!("record `{ctx}`: {msg}"))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::{
        layout::{RecordLayoutDesc, StreamLayoutBuilder},
        v4::{fields::Field, rtype, types::Decimal, InstrumentDefMsg, MboMsg, TradeMsg},
        Schema,
    };

    const SYMBOL_WIDTH: u16 = 71;

    fn definition_layout(symbol_width: u16) -> StreamLayout {
        let mut sb = StreamLayoutBuilder::new(1, symbol_width);
        sb.layout_of::<InstrumentDefMsg>(rtype::INSTRUMENT_DEF)
            .finish();
        sb.build().unwrap()
    }

    #[test]
    fn a_layout_with_required_fields_is_valid() {
        validate_for_metadata(&definition_layout(SYMBOL_WIDTH), SYMBOL_WIDTH, false).unwrap();
    }

    #[test]
    fn extensions_must_end_on_an_8_byte_boundary() {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_WIDTH);
        let mut r = sb.layout_of::<TradeMsg>(rtype::MBP_0);
        r.finish_base();
        r.field(fields::TRADE_CONDITION, "trade_condition");
        r.finish();
        let mut layout = sb.build().unwrap();
        validate(&layout, SYMBOL_WIDTH).unwrap();

        let rec = &mut layout.record_layouts[0];
        assert!(rec.field_defs.last().unwrap().is_padding());
        rec.field_defs.pop();
        rec.field_names.pop();
        let err = validate(&layout, SYMBOL_WIDTH).unwrap_err();
        assert!(
            err.to_string()
                .contains("with extensions not a multiple of 8"),
            "{err}"
        );
    }

    #[test]
    fn symbol_width_must_match_the_metadata() {
        assert!(validate_for_metadata(&definition_layout(22), SYMBOL_WIDTH, false).is_err());
    }

    #[test]
    fn required_fields_must_be_declared() {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_WIDTH);
        {
            let mut r = sb.record(
                rtype::INSTRUMENT_DEF,
                Schema::Definition as u16,
                InstrumentDefMsg::NAME,
            );
            InstrumentDefMsg::add_fields(&mut r);
            r.finish();
        }
        let err = sb.build().unwrap_err();
        assert!(err.to_string().contains("raw_symbol"), "{err}");
    }

    #[rstest]
    #[case::both(true, true, true)]
    #[case::neither(false, false, true)]
    #[case::only_metadata(true, false, false)]
    #[case::only_layout(false, true, false)]
    fn ts_out_must_match_the_layout(
        #[case] ts_out: bool,
        #[case] declared: bool,
        #[case] valid: bool,
    ) {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_WIDTH);
        {
            let mut r = sb.record(rtype::MBO, Schema::Mbo as u16, MboMsg::NAME);
            MboMsg::add_fields(&mut r);
            if declared {
                r.finish_base();
                r.field(fields::TS_OUT, "ts_out");
            }
            r.finish();
        }
        let res = validate_for_metadata(&sb.build().unwrap(), SYMBOL_WIDTH, ts_out);
        assert_eq!(res.is_ok(), valid, "{res:?}");
    }

    fn repacked_trades_layout() -> StreamLayout {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_WIDTH);
        let mut r = sb.record(rtype::MBP_0, Schema::Trades as u16, TradeMsg::NAME);
        r.field(fields::PRICE, "price")
            .field(Field::<Decimal>::new(fields::SIZE.id()), "size")
            .field(fields::ACTION, "action")
            .field(fields::SIDE, "side")
            .field(fields::FLAGS, "flags")
            .field(fields::TS_RECV, "ts_recv")
            .field(fields::TS_IN_DELTA, "ts_in_delta")
            .field(fields::SEQUENCE, "sequence");
        r.finish();
        sb.build().unwrap()
    }

    fn repacked_smaller_trades_layout() -> StreamLayout {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_WIDTH);
        let mut r = sb.record(rtype::MBP_0, Schema::Trades as u16, TradeMsg::NAME);
        r.field(fields::PRICE, "price")
            .field(Field::<Decimal>::new(fields::SIZE.id()), "size");
        r.finish();
        sb.build().unwrap()
    }

    fn grown_trades_layout() -> StreamLayout {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_WIDTH);
        let mut r = sb.layout_of::<TradeMsg>(rtype::MBP_0);
        r.field(fields::CHANNEL_ID, "channel_id");
        r.finish();
        sb.build().unwrap()
    }

    fn older_trades_layout() -> StreamLayout {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_WIDTH);
        let mut r = sb.record(rtype::MBP_0, Schema::Trades as u16, TradeMsg::NAME);
        r.field(fields::PRICE, "price")
            .field(fields::SIZE, "size")
            .field(fields::ACTION, "action")
            .field(fields::SIDE, "side")
            .field(fields::FLAGS, "flags");
        r.finish();
        sb.build().unwrap()
    }

    fn custom_rtype_layout() -> StreamLayout {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_WIDTH);
        let mut r = sb.record(0x01A0, Schema::Trades as u16, "FractionalTradeMsg");
        r.field(fields::PRICE, "price")
            .field(Field::<Decimal>::new(fields::SIZE.id()), "size");
        r.finish();
        sb.build().unwrap()
    }

    #[rstest]
    #[case::repacked(repacked_trades_layout(), false)]
    #[case::repacked_smaller(repacked_smaller_trades_layout(), false)]
    #[case::grown_base(grown_trades_layout(), true)]
    #[case::older_base(older_trades_layout(), true)]
    #[case::custom_rtype(custom_rtype_layout(), true)]
    fn a_compiled_rtype_keeps_its_field_offsets(#[case] layout: StreamLayout, #[case] valid: bool) {
        let res = validate_for_metadata(&layout, SYMBOL_WIDTH, false);
        assert_eq!(res.is_ok(), valid, "{res:?}");
    }

    #[test]
    fn a_scale_other_than_nanos_is_unsupported() {
        let mut layout = grown_trades_layout();
        let price = layout.record_layouts[0]
            .field_defs
            .iter_mut()
            .find(|f| f.field_id == fields::PRICE.id())
            .unwrap();
        price.scale = -4;
        let err = validate_for_metadata(&layout, SYMBOL_WIDTH, false).unwrap_err();
        assert!(err.to_string().contains("unsupported"), "{err}");
    }
}
