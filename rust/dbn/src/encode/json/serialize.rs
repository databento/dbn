use std::{ffi::c_char, fmt::Write};

use crate::{
    json_writer::{
        JsonObjectWriter, JsonStringWriter, JsonWriter, JsonWriterValue, Key, Slot, NULL,
    },
    layout::{FieldDef, RecordLayout, StreamLayout, StructLayout},
    metadata::{MappingInterval, SymbolInterval, SymbolMapping},
    pretty::{fmt_px_into, fmt_ts},
    record::{c_chars_to_str, days_to_date, ConsolidatedBidAskPair},
    v4::fields::ENUM_CHAR_ID,
    BidAskPair, FlagSet, HasRType, Metadata, RecordHeader, SecurityUpdateAction,
    UserDefinedInstrument, WithTsOut, UNDEF_PRICE, UNDEF_TIMESTAMP,
};

/// Serializes `obj` to JSON in the provided string.
pub(crate) fn to_json_in_buf<T: JsonSerialize>(
    buf: &mut String,
    obj: &T,
    should_pretty_print: bool,
    use_pretty_px: bool,
    use_pretty_ts: bool,
) {
    if should_pretty_print {
        let mut pretty = pretty_writer(buf);
        let mut writer = JsonObjectWriter::new(&mut pretty);
        to_json_with_writer(obj, &mut writer, use_pretty_px, use_pretty_ts);
    } else {
        let mut writer = JsonObjectWriter::new(buf);
        to_json_with_writer(obj, &mut writer, use_pretty_px, use_pretty_ts);
    }
    buf.push('\n');
}

/// Serializes `obj` to JSON with an optional `symbol` in the provided string.
pub(crate) fn to_json_with_sym_in_buf<T: JsonSerialize>(
    buf: &mut String,
    obj: &T,
    should_pretty_print: bool,
    use_pretty_px: bool,
    use_pretty_ts: bool,
    symbol: Option<&str>,
) {
    if should_pretty_print {
        let mut pretty = pretty_writer(buf);
        let mut writer = JsonObjectWriter::new(&mut pretty);
        to_json_with_writer(obj, &mut writer, use_pretty_px, use_pretty_ts);
        writer.value("symbol", symbol);
    } else {
        let mut writer = JsonObjectWriter::new(buf);
        to_json_with_writer(obj, &mut writer, use_pretty_px, use_pretty_ts);
        writer.value("symbol", symbol);
    }
    buf.push('\n');
}

fn to_json_with_writer<T: JsonSerialize, J: crate::json_writer::JsonWriter>(
    obj: &T,
    writer: &mut JsonObjectWriter<J>,
    use_pretty_px: bool,
    use_pretty_ts: bool,
) {
    match (use_pretty_px, use_pretty_ts) {
        (true, true) => obj.to_json::<J, true, true>(writer),
        (true, false) => obj.to_json::<J, true, false>(writer),
        (false, true) => obj.to_json::<J, false, true>(writer),
        (false, false) => obj.to_json::<J, false, false>(writer),
    };
}

fn pretty_writer(buffer: &mut String) -> crate::json_writer::PrettyJsonWriter<'_> {
    crate::json_writer::PrettyJsonWriter::with_indent(buffer, "    ")
}

pub trait JsonSerialize {
    fn to_json<J: crate::json_writer::JsonWriter, const PRETTY_PX: bool, const PRETTY_TS: bool>(
        &self,
        writer: &mut JsonObjectWriter<J>,
    );
}

impl<T: HasRType + JsonSerialize> JsonSerialize for WithTsOut<T> {
    fn to_json<J: crate::json_writer::JsonWriter, const PRETTY_PX: bool, const PRETTY_TS: bool>(
        &self,
        writer: &mut JsonObjectWriter<J>,
    ) {
        self.rec.to_json::<J, PRETTY_PX, PRETTY_TS>(writer);
        write_ts_field::<J, PRETTY_TS>(writer, "ts_out", self.ts_out);
    }
}

impl JsonSerialize for Metadata {
    fn to_json<J: crate::json_writer::JsonWriter, const PRETTY_PX: bool, const PRETTY_TS: bool>(
        &self,
        writer: &mut JsonObjectWriter<J>,
    ) {
        writer.value("version", self.version);
        writer.value("dataset", &self.dataset);
        writer.value("schema", self.schema.map(|s| s.as_str()));
        write_ts_field::<J, PRETTY_TS>(writer, "start", self.start);
        if let Some(end) = self.end {
            write_ts_field::<J, PRETTY_TS>(writer, "end", end.get());
        } else {
            writer.value("end", NULL);
        }
        let mut buf = itoa::Buffer::new();
        writer.value("limit", self.limit.map(|l| buf.format(l.get())));
        writer.value("stype_in", self.stype_in.map(|s| s.as_str()));
        writer.value("stype_out", self.stype_out.as_str());
        writer.value("ts_out", self.ts_out);
        writer.value("symbol_cstr_len", self.symbol_cstr_len as u32);
        if let Some(layout) = &self.layout {
            layout.to_json::<J, PRETTY_PX, PRETTY_TS>(&mut writer.object("layout"));
        } else {
            writer.value("layout", NULL);
        }
        for (key, sym_list) in [
            ("symbols", &self.symbols),
            ("partial", &self.partial),
            ("not_found", &self.not_found),
        ] {
            let mut writer = writer.array(key);
            for symbol in sym_list {
                writer.value(symbol);
            }
        }
        let mut mappings_writer = writer.array("mappings");
        for mapping in self.mappings.iter() {
            mapping.to_json::<J, PRETTY_PX, PRETTY_TS>(&mut mappings_writer.object());
        }
        drop(mappings_writer);
        let mut intervals_writer = writer.array("intervals");
        for interval in self.intervals.iter() {
            interval.to_json::<J, PRETTY_PX, PRETTY_TS>(&mut intervals_writer.object());
        }
    }
}

impl JsonSerialize for SymbolMapping {
    fn to_json<J: crate::json_writer::JsonWriter, const PRETTY_PX: bool, const PRETTY_TS: bool>(
        &self,
        writer: &mut JsonObjectWriter<J>,
    ) {
        writer.value("raw_symbol", &self.raw_symbol);
        let mut intervals_writer = writer.array("intervals");
        for interval in self.intervals.iter() {
            interval.to_json::<J, PRETTY_PX, PRETTY_TS>(&mut intervals_writer.object());
        }
    }
}

impl JsonSerialize for MappingInterval {
    fn to_json<J: crate::json_writer::JsonWriter, const _PRETTY_PX: bool, const PRETTY_TS: bool>(
        &self,
        writer: &mut JsonObjectWriter<J>,
    ) {
        write_date_field::<J, PRETTY_TS>(writer, "start_date", &self.start_date);
        write_date_field::<J, PRETTY_TS>(writer, "end_date", &self.end_date);
        writer.value("symbol", &self.symbol);
    }
}

impl JsonSerialize for SymbolInterval {
    fn to_json<J: crate::json_writer::JsonWriter, const _PRETTY_PX: bool, const PRETTY_TS: bool>(
        &self,
        writer: &mut JsonObjectWriter<J>,
    ) {
        write_ts_field::<J, PRETTY_TS>(writer, "start_ts", self.start_ts);
        write_ts_field::<J, PRETTY_TS>(writer, "end_ts", self.end_ts);
        writer.value("instrument_id", self.instrument_id);
        writer.value("stype_in_symbol", &self.stype_in_symbol);
        writer.value("stype_out_symbol", &self.stype_out_symbol);
    }
}

pub trait WriteField {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const PRETTY_PX: bool,
        const PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    );
}

impl WriteField for RecordHeader {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const PRETTY_PX: bool,
        const PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        let mut hd_writer = writer.object(name);
        // Serialize ts_event first to be more human-readable
        write_ts_field::<J, PRETTY_TS>(&mut hd_writer, "ts_event", self.ts_event);
        hd_writer.value("rtype", self.rtype);
        hd_writer.value("publisher_id", self.publisher_id);
        hd_writer.value("instrument_id", self.instrument_id);
    }
}

impl<const N: usize> WriteField for [BidAskPair; N] {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const PRETTY_PX: bool,
        const PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        let mut arr_writer = writer.array(name);
        for level in self.iter() {
            let mut item_writer = arr_writer.object();
            write_px_field::<J, PRETTY_PX>(&mut item_writer, "bid_px", level.bid_px);
            write_px_field::<J, PRETTY_PX>(&mut item_writer, "ask_px", level.ask_px);
            item_writer.value("bid_sz", level.bid_sz);
            item_writer.value("ask_sz", level.ask_sz);
            item_writer.value("bid_ct", level.bid_ct);
            item_writer.value("ask_ct", level.ask_ct);
        }
    }
}

impl<const N: usize> WriteField for [ConsolidatedBidAskPair; N] {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const PRETTY_PX: bool,
        const PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        let mut arr_writer = writer.array(name);
        for level in self.iter() {
            let mut item_writer = arr_writer.object();
            write_px_field::<J, PRETTY_PX>(&mut item_writer, "bid_px", level.bid_px);
            write_px_field::<J, PRETTY_PX>(&mut item_writer, "ask_px", level.ask_px);
            item_writer.value("bid_sz", level.bid_sz);
            item_writer.value("ask_sz", level.ask_sz);
            item_writer.value("bid_pb", level.bid_pb);
            item_writer.value("ask_pb", level.ask_pb);
        }
    }
}

impl WriteField for FlagSet {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const PRETTY_PX: bool,
        const PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        writer.value(name, self.raw())
    }
}

impl WriteField for i64 {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const PRETTY_PX: bool,
        const PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        writer.value(name, itoa::Buffer::new().format(*self));
    }
}

impl WriteField for u64 {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const PRETTY_PX: bool,
        const PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        writer.value(name, itoa::Buffer::new().format(*self));
    }
}

macro_rules! impl_write_field_for {
        ($($ty:ident),+) => {
            $(
                impl WriteField for $ty {
                    fn write_field<J: crate::json_writer::JsonWriter, const PRETTY_PX: bool, const PRETTY_TS: bool>(
                        &self,
                        writer: &mut JsonObjectWriter<J>,
                        name: &str,
                    ) {
                        writer.value(name, self);
                    }
                }
            )*
        };
    }

impl_write_field_for! {i32, u32, i16, u16, i8, u8, bool}

impl WriteField for SecurityUpdateAction {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const _PRETTY_PX: bool,
        const _PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        let mut buf = [0; 4];
        writer.value(name, &*(*self as u8 as char).encode_utf8(&mut buf));
    }
}

impl WriteField for UserDefinedInstrument {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const _PRETTY_PX: bool,
        const _PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        let mut buf = [0; 4];
        writer.value(name, &*(*self as u8 as char).encode_utf8(&mut buf));
    }
}

impl<const N: usize> WriteField for [c_char; N] {
    fn write_field<
        J: crate::json_writer::JsonWriter,
        const PRETTY_PX: bool,
        const PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
        name: &str,
    ) {
        writer.value(name, c_chars_to_str(self).unwrap_or_default());
    }
}

pub fn write_c_char_field<J: crate::json_writer::JsonWriter>(
    writer: &mut JsonObjectWriter<J>,
    name: &str,
    c: c_char,
) {
    write_c_char(
        &mut Key {
            object: writer,
            key: name,
        },
        c,
    );
}

pub(crate) fn write_c_char<S: Slot>(slot: &mut S, c: c_char) {
    // Handle NUL byte as null
    if c == 0 {
        NULL.write_json(slot.begin());
    } else {
        let mut buf = [0; 4];
        let mut size = 0;
        for byte in std::ascii::escape_default(c as u8) {
            buf[size] = byte;
            size += 1;
        }
        let writer = slot.begin();
        // Writing fragment to get around escaping logic since we've already escaped the string.
        // Using `std::ascii::escape_default` to be consistent between CSV and JSON.
        writer.json_fragment("\"");
        writer
            // SAFETY: [`std::ascii:escape_default`] always returns valid UTF-8
            .json_fragment(unsafe { std::str::from_utf8_unchecked(&buf[..size]) });
        writer.json_fragment("\"");
    }
}

pub fn write_px_field<J: crate::json_writer::JsonWriter, const PRETTY_PX: bool>(
    writer: &mut JsonObjectWriter<J>,
    key: &str,
    px: i64,
) {
    write_px::<_, PRETTY_PX>(
        &mut Key {
            object: writer,
            key,
        },
        px,
    );
}

pub(crate) fn write_px<S: Slot, const PRETTY_PX: bool>(slot: &mut S, px: i64) {
    if PRETTY_PX {
        if px == UNDEF_PRICE {
            NULL.write_json(slot.begin());
        } else {
            fmt_px_into(JsonStringWriter::new(slot.begin()), px)
                // Writing to a string is infallible
                .unwrap();
        }
    } else {
        // Convert to string to avoid a loss of precision
        itoa::Buffer::new().format(px).write_json(slot.begin());
    }
}

pub fn write_ts_field<J: crate::json_writer::JsonWriter, const PRETTY_TS: bool>(
    writer: &mut JsonObjectWriter<J>,
    key: &str,
    ts: u64,
) {
    write_ts::<_, PRETTY_TS>(
        &mut Key {
            object: writer,
            key,
        },
        ts,
    );
}

pub(crate) fn write_ts<S: Slot, const PRETTY_TS: bool>(slot: &mut S, ts: u64) {
    if PRETTY_TS {
        match ts {
            0 | UNDEF_TIMESTAMP => NULL.write_json(slot.begin()),
            ts => fmt_ts(ts).as_str().write_json(slot.begin()),
        };
    } else {
        // Convert to string to avoid a loss of precision
        itoa::Buffer::new().format(ts).write_json(slot.begin());
    }
}

pub(crate) fn write_date<S: Slot, const PRETTY_TS: bool>(slot: &mut S, days: u32) {
    if PRETTY_TS {
        match days_to_date(days) {
            Some(date) => date
                .format(crate::metadata::DATE_FORMAT)
                .unwrap_or_default()
                .as_str()
                .write_json(slot.begin()),
            None => NULL.write_json(slot.begin()),
        };
    } else {
        days.write_json(slot.begin());
    }
}

fn write_date_field<J: crate::json_writer::JsonWriter, const PRETTY_TS: bool>(
    writer: &mut JsonObjectWriter<J>,
    key: &str,
    date: &time::Date,
) {
    if PRETTY_TS {
        writer.value(
            key,
            &date
                .format(crate::metadata::DATE_FORMAT)
                .unwrap_or_default(),
        );
    } else {
        writer.value(key, crate::metadata::date_to_yyyymmdd(*date));
    }
}

impl JsonSerialize for StreamLayout {
    fn to_json<J: crate::json_writer::JsonWriter, const PRETTY_PX: bool, const PRETTY_TS: bool>(
        &self,
        writer: &mut JsonObjectWriter<J>,
    ) {
        writer.value("stream_layout_version", self.stream_layout_version);
        let mut records_writer = writer.array("record_layouts");
        for rec in self.record_layouts.iter() {
            rec.to_json::<J, PRETTY_PX, PRETTY_TS>(&mut records_writer.object());
        }
        drop(records_writer);
        let mut structs_writer = writer.array("struct_layouts");
        for struct_layout in self.struct_layouts.iter() {
            struct_layout.to_json::<J, PRETTY_PX, PRETTY_TS>(&mut structs_writer.object());
        }
        drop(structs_writer);
        // Key the labels of char enums by the char, as their record fields serialize
        let char_label_defs: Vec<u16> = self
            .record_layouts
            .iter()
            .flat_map(|rec| &rec.field_defs)
            .chain(self.struct_layouts.iter().flat_map(|s| &s.field_defs))
            .filter(|field| field.type_id == ENUM_CHAR_ID)
            .map(|field| field.def_index)
            .collect();
        let mut label_defs_writer = writer.array("label_defs");
        for (idx, label_def) in self.label_defs.iter().enumerate() {
            let is_char = u16::try_from(idx).is_ok_and(|idx| char_label_defs.contains(&idx));
            let mut label_def_writer = label_defs_writer.object();
            label_def_writer.value("name", &label_def.name);
            let mut labels_writer = label_def_writer.object("labels");
            let mut buf = itoa::Buffer::new();
            let mut char_buf = [0; 4];
            for (value, label) in label_def.labels.iter() {
                let key = match u8::try_from(*value) {
                    Ok(c) if is_char => char::from(c).encode_utf8(&mut char_buf),
                    _ => buf.format(*value),
                };
                labels_writer.value(key, label);
            }
        }
    }
}

impl JsonSerialize for RecordLayout {
    fn to_json<
        J: crate::json_writer::JsonWriter,
        const _PRETTY_PX: bool,
        const _PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
    ) {
        writer.value("rtype", self.rtype);
        writer.value("schema", self.schema);
        writer.value("base_record_size", self.base_record_size);
        write!(
            JsonStringWriter::new(
                Key {
                    object: writer,
                    key: "layout_hash",
                }
                .begin()
            ),
            "{:#018x}",
            self.layout_hash
        )
        // Writing to a string is infallible
        .unwrap();
        writer.value("name", &self.name);
        write_field_defs(writer, &self.field_defs, &self.field_names);
    }
}

impl JsonSerialize for StructLayout {
    fn to_json<
        J: crate::json_writer::JsonWriter,
        const _PRETTY_PX: bool,
        const _PRETTY_TS: bool,
    >(
        &self,
        writer: &mut JsonObjectWriter<J>,
    ) {
        writer.value("size", self.size);
        writer.value("name", &self.name);
        write_field_defs(writer, &self.field_defs, &self.field_names);
    }
}

fn write_field_defs<J: crate::json_writer::JsonWriter>(
    writer: &mut JsonObjectWriter<J>,
    field_defs: &[FieldDef],
    field_names: &[String],
) {
    let mut fields_writer = writer.array("fields");
    for (field, name) in field_defs.iter().zip(field_names) {
        let mut field_writer = fields_writer.object();
        field_writer.value("name", name);
        field_writer.value("field_id", field.field_id);
        field_writer.value("offset", field.offset);
        field_writer.value("size", field.size);
        field_writer.value("type_id", field.type_id);
        field_writer.value("flags", field.flags);
        field_writer.value(
            "def_index",
            (field.def_index != FieldDef::UNDEF_LABEL_DEF).then_some(field.def_index),
        );
        field_writer.value("scale", field.scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rstest::*;

    #[rstest]
    #[case::nul(0, "null")]
    #[case::max(0xFF, r#""\xff""#)]
    #[case::reg(b'C', r#""C""#)]
    #[case::tab(b'\t', r#""\t""#)]
    #[case::newline(b'\n', r#""\n""#)]
    fn test_write_c_char_field(#[case] c: u8, #[case] exp: &str) {
        let mut buf = String::new();
        {
            let mut writer = json_writer::JSONObjectWriter::new(&mut buf);
            write_c_char_field(&mut writer, "test", c as c_char);
        }
        dbg!(&buf);
        assert_eq!(buf, format!("{{\"test\":{exp}}}"));
    }
}
