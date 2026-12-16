use std::fmt::{self, Debug};

use crate::{
    pretty::Px,
    v4::fields::{self, ScalarType, ScalarValue},
};

use super::{
    decode_bit_set, decode_enum, display_fields, elem_size, window, BitSetValue, EnumValue,
    FieldDef, RecordIndex, StreamDefs,
};

pub(crate) fn fmt_record(
    f: &mut fmt::Formatter<'_>,
    index: &RecordIndex,
    bytes: &[u8],
) -> fmt::Result {
    if index.record_len().is_none() {
        return f
            .debug_struct("UnknownRecord")
            .field("rtype", &format_args!("{:#06X}", index.rtype()))
            .finish_non_exhaustive();
    }
    let rec = index.layout();
    fmt_struct(
        f,
        index.defs(),
        &rec.name,
        &rec.field_defs,
        &rec.field_names,
        bytes,
    )
}

fn fmt_struct(
    f: &mut fmt::Formatter<'_>,
    index: &StreamDefs,
    name: &str,
    defs: &[FieldDef],
    names: &[String],
    bytes: &[u8],
) -> fmt::Result {
    let mut fields: Vec<_> = display_fields(defs, names).collect();
    fields.sort_by_key(|(def, _)| def.offset);
    let mut debug = f.debug_struct(name);
    for (def, name) in fields {
        // An extension past the record's length is absent
        if let Some(field) = window(bytes, def.offset, def.size) {
            debug.field(name, &fmt::from_fn(|f| fmt_field(f, index, def, field)));
        }
    }
    debug.finish()
}

fn fmt_field(
    f: &mut fmt::Formatter<'_>,
    index: &StreamDefs,
    def: &FieldDef,
    bytes: &[u8],
) -> fmt::Result {
    if !def.is_array() {
        return fmt_value(f, index, def, bytes);
    }
    let nested = (def.type_id == fields::STRUCT_ID)
        .then(|| index.struct_layout(def))
        .flatten();
    let Some(elem_size) = elem_size(def, nested) else {
        return write!(f, "{bytes:02X?}");
    };
    f.debug_list()
        .entries(
            bytes
                .chunks_exact(usize::from(elem_size))
                .map(|elem| fmt::from_fn(move |f| fmt_value(f, index, def, elem))),
        )
        .finish()
}

fn fmt_value(
    f: &mut fmt::Formatter<'_>,
    index: &StreamDefs,
    def: &FieldDef,
    bytes: &[u8],
) -> fmt::Result {
    if def.type_id == fields::STRUCT_ID {
        return match index.struct_layout(def) {
            Some(sd) => fmt_struct(f, index, &sd.name, &sd.field_defs, &sd.field_names, bytes),
            None => write!(f, "{bytes:02X?}"),
        };
    }
    if let Some(label_def) = index.label_def(def) {
        if let Some(raw) = decode_enum(def.type_id, bytes) {
            let value = EnumValue {
                raw,
                label_def: Some(label_def),
            };
            if let Some(label) = value.label() {
                return f.write_str(label);
            }
        } else if let Some(raw) = decode_bit_set(def.type_id, bytes) {
            let value = BitSetValue {
                raw,
                label_def: Some(label_def),
            };
            let mut labels = value.labels().rev();
            if let Some(first) = labels.next() {
                f.write_str(first)?;
                for label in labels {
                    write!(f, " | {label}")?;
                }
                return write!(f, " ({raw})");
            }
        }
    }
    match ScalarType::new(def.type_id).and_then(|ty| ty.decode(bytes, def.scale)) {
        Some(value) => fmt_scalar(f, value),
        None => write!(f, "{bytes:02X?}"),
    }
}

fn fmt_scalar(f: &mut fmt::Formatter<'_>, value: ScalarValue<'_>) -> fmt::Result {
    match value {
        ScalarValue::U8(v) => v.fmt(f),
        ScalarValue::U16(v) => v.fmt(f),
        ScalarValue::U32(v) | ScalarValue::Date(v) => v.fmt(f),
        ScalarValue::U64(v) | ScalarValue::Timestamp(v) => v.fmt(f),
        ScalarValue::I8(v) => v.fmt(f),
        ScalarValue::I16(v) => v.fmt(f),
        ScalarValue::I32(v) => v.fmt(f),
        ScalarValue::I64(v) => v.fmt(f),
        ScalarValue::F32(v) => v.fmt(f),
        ScalarValue::F64(v) => v.fmt(f),
        ScalarValue::Decimal(d) if d.scale == -9 => Px(d.raw).fmt(f),
        ScalarValue::Decimal(d) => d.fmt(f),
        ScalarValue::Char(c) => (c as u8 as char).fmt(f),
        ScalarValue::Str(s) => s.fmt(f),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        tests::{sample_mbo, sample_trade, trade_with_ext, trades_layout, trades_with_ts_out},
        LayoutIndex, StreamLayoutBuilder,
    };
    use super::*;
    use crate::{
        v4::{self, layouts::default_layout},
        RecordHeaderMut, RecordMut,
    };

    #[test]
    fn debug_with_labels_enums_and_bit_sets() {
        let index = LayoutIndex::new(default_layout(), default_layout()).unwrap();
        assert_eq!(
            format!(
                "{:?}",
                index
                    .resolve(v4::RecordRef::from(&sample_mbo()))
                    .unwrap()
                    .debug_with()
            ),
            "MboMsg { hd: RecordHeader { rtype: 160, publisher_id: 1, instrument_id: 555, \
             ts_event: 111 }, order_id: 42, price: 123.000000000, size: 7, \
             flags: BAD_TS_RECV | PUBLISHER_SPECIFIC (10), channel_id: 3, action: ADD, \
             side: BID, ts_recv: 222, ts_in_delta: 9, sequence: 88 }"
        );
    }

    #[test]
    fn debug_with_names_extension_fields() {
        let index = LayoutIndex::new(&trades_with_ts_out(), default_layout()).unwrap();
        let buf = trade_with_ext::<64>(&777u64.to_le_bytes());
        let rec = index.resolve(buf.as_rec_ref()).unwrap();
        let debug = format!("{:?}", rec.debug_with());
        assert!(debug.ends_with("sequence: 88, ts_out: 777 }"), "{debug}");
    }

    #[test]
    fn debug_with_omits_undeclared_extension_fields() {
        let index = LayoutIndex::new(&trades_layout(), default_layout()).unwrap();
        let trade = sample_trade();
        let rec = index.resolve(v4::RecordRef::from(&trade)).unwrap();
        let debug = format!("{:?}", rec.debug_with());
        assert!(debug.ends_with("sequence: 88 }"), "{debug}");
    }

    #[test]
    fn rec_debug_with_names_extension_fields() {
        let index = LayoutIndex::new(&trades_with_ts_out(), default_layout()).unwrap();
        let buf = trade_with_ext::<64>(&777u64.to_le_bytes());
        let rec = index.resolve(buf.as_rec_ref()).unwrap();
        let debug = format!("{:?}", rec.try_get::<v4::TradeMsg>().unwrap().debug_with());
        assert!(debug.ends_with("sequence: 88, ts_out: 777 }"), "{debug}");
    }

    #[test]
    fn debug_with_nests_struct_arrays() {
        let index = LayoutIndex::new(default_layout(), default_layout()).unwrap();
        let mut mbp10 = v4::Mbp10Msg::default();
        mbp10.levels[0].bid_px = 1_000_000_000;
        let rec = index.resolve(v4::RecordRef::from(&mbp10)).unwrap();
        let debug = format!("{:?}", rec.debug_with());
        assert!(
            debug.contains("levels: [BidAskPair { bid_px: 1.000000000, ask_px: UNDEF_PRICE, "),
            "{debug}"
        );
        assert_eq!(debug.matches("BidAskPair {").count(), mbp10.levels.len());
    }

    #[test]
    fn debug_with_names_uncompiled_and_framing_rtypes() {
        let uncompiled = 0x01A0;
        let mut sb = StreamLayoutBuilder::new(1, 8);
        let mut r = sb.record(uncompiled, 0, "CustomTradeMsg");
        r.field(fields::PRICE, "price");
        r.finish();
        let index = LayoutIndex::new(&sb.build().unwrap(), default_layout()).unwrap();
        let mut buf = trade_with_ext::<64>(&[]);
        buf.header_mut().set_rtype(uncompiled);
        // SAFETY: the buffer holds 64 bytes
        unsafe { buf.header_mut().set_record_size(32) };

        assert_eq!(
            format!(
                "{:?}",
                index.resolve(buf.as_rec_ref()).unwrap().debug_with()
            ),
            "CustomTradeMsg { hd: RecordHeader { rtype: 416, publisher_id: 1, \
             instrument_id: 555, ts_event: 111 }, price: 123.000000000 }"
        );
        buf.header_mut().set_rtype(0x00F1);
        let framing = index.resolve(buf.as_rec_ref()).unwrap();
        assert!(framing.index().record_len().is_none());
        assert_eq!(framing.index().rtype(), 0x00F1);
        assert_eq!(
            format!(
                "{:?}",
                index.resolve(buf.as_rec_ref()).unwrap().debug_with()
            ),
            "UnknownRecord { rtype: 0x00F1, .. }"
        );
    }
}
