//! These assertions only prove anything under
//! `cargo +nightly miri test --test v4_ref_soundness`, with and without
//! `-Zmiri-tree-borrows`.
#![allow(clippy::clone_on_copy)]

use std::mem::size_of;

use dbn::{
    decode::dbn::{fsm::DbnFsm, v4::Decoder},
    encode::dbn::v4::Encoder,
    layout::{LayoutIndex, StreamLayout, StreamLayoutBuilder},
    v4::{self, fields, rtype},
    Dataset, Metadata, Record, RecordHeaderMut, RecordMut, SType, Schema, SYMBOL_CSTR_LEN,
};

const TS_OUT: u64 = 1_658_441_851_999_000_000;
const BASE_LEN: usize = size_of::<v4::MboMsg>();

fn layout_with_ts_out() -> StreamLayout {
    let mut sb = StreamLayoutBuilder::new(1, SYMBOL_CSTR_LEN as u16);
    let mut mbo = sb.layout_of::<v4::MboMsg>(rtype::MBO);
    mbo.finish_base();
    mbo.field(fields::TS_OUT, "ts_out");
    mbo.finish();
    sb.build().unwrap()
}

fn index_with_ts_out() -> LayoutIndex {
    LayoutIndex::new(&layout_with_ts_out(), v4::layouts::default_layout()).unwrap()
}

fn mbo_with_ts_out(order_id: u64, ts_out: u64) -> v4::RecordBuf {
    let mut buf = v4::RecordBuf::from(v4::MboMsg {
        order_id,
        ..Default::default()
    });
    // SAFETY: `v4::RecordBuf` holds the largest record a layout can describe
    unsafe { buf.header_mut().set_record_size(BASE_LEN + 8) };
    buf.raw_buf_mut()[BASE_LEN..BASE_LEN + 8].copy_from_slice(&ts_out.to_le_bytes());
    buf
}

#[test]
fn extension_read_through_rec_is_clean() {
    let index = index_with_ts_out();
    let buf = mbo_with_ts_out(2, TS_OUT);
    let resolved = index.resolve(buf.as_rec_ref()).unwrap();
    let rec = resolved.try_get::<v4::MboMsg>().unwrap();

    assert_eq!(rec.as_ref().len(), BASE_LEN + 8);
    assert_eq!(rec.field(fields::TS_OUT), Some(TS_OUT), "Ref::field");
    assert_eq!(
        resolved.field(fields::TS_OUT),
        Some(TS_OUT),
        "ResolvedRef::field"
    );
    let offset = index.rec_offset::<v4::MboMsg, _>(fields::TS_OUT).unwrap();
    assert_eq!(rec.field_at(offset), Some(TS_OUT), "Ref::field_at");
}

#[test]
fn base_via_deref_with_extension_via_ref_pointer() {
    let index = index_with_ts_out();
    let buf = mbo_with_ts_out(2, TS_OUT);
    let rec = index
        .resolve(buf.as_rec_ref())
        .unwrap()
        .try_get::<v4::MboMsg>()
        .unwrap();

    let base: &v4::MboMsg = &rec;
    let held = rec.base();
    let ts_out = rec.field(fields::TS_OUT);
    assert_eq!(base.order_id, 2, "base read after the extension read");
    assert_eq!(held.order_id, 2, "base() read after the extension read");
    assert_eq!(ts_out, Some(TS_OUT));
    assert_eq!(rec.order_id, 2);
}

#[test]
fn resolve_checks_rtype_and_length() {
    let index = index_with_ts_out();
    let buf = mbo_with_ts_out(2, TS_OUT);
    let resolved = index.resolve(buf.as_rec_ref()).unwrap();
    assert_eq!(resolved.as_ref(), buf.as_ref());

    let base_only: v4::RecordBuf = v4::RecordBuf::from(v4::MboMsg::default());
    let err = index.resolve(base_only.as_rec_ref()).unwrap_err();
    assert!(err.to_string().contains("has length"), "{err}");

    let trade: v4::RecordBuf = v4::RecordBuf::from(v4::TradeMsg::default());
    let err = index.resolve(trade.as_rec_ref()).unwrap_err();
    assert!(err.to_string().contains("declares no record"), "{err}");
}

fn aligned_words(bytes: &[u8]) -> Vec<u64> {
    let (words, rest) = bytes.as_chunks::<8>();
    assert!(rest.is_empty(), "records are a multiple of 8 bytes");
    words.iter().map(|&word| u64::from_ne_bytes(word)).collect()
}

fn as_bytes(words: &[u64]) -> &[u8] {
    // SAFETY: a `[u64]` is 8-aligned, and its bytes are plain old data
    unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), words.len() * 8) }
}

#[test]
fn raw_bytes_constructor_checks_length() {
    let index = index_with_ts_out();
    let words = aligned_words(mbo_with_ts_out(2, TS_OUT).as_ref());
    let bytes = as_bytes(&words);

    // SAFETY: `bytes` is 8-aligned and holds a complete v4 record
    let resolved = unsafe { v4::ResolvedRef::new(bytes, &index) }.unwrap();
    let rec = resolved.try_get::<v4::MboMsg>().unwrap();
    assert_eq!(rec.order_id, 2);
    assert_eq!(rec.field(fields::TS_OUT), Some(TS_OUT));

    let base_only: v4::RecordBuf = v4::RecordBuf::from(v4::MboMsg::default());
    let words = aligned_words(base_only.as_ref());
    // SAFETY: `as_bytes` is 8-aligned and holds a complete base-only v4 record
    let err = unsafe { v4::ResolvedRef::new(as_bytes(&words), &index) }.unwrap_err();
    assert!(err.to_string().contains("has length"), "{err}");

    let words = aligned_words(mbo_with_ts_out(2, TS_OUT).as_ref());
    let truncated = &as_bytes(&words)[..size_of::<v4::MboMsg>()];
    // SAFETY: `truncated` is 8-aligned and begins with a v4 record header
    let err = unsafe { v4::ResolvedRef::new(truncated, &index) }.unwrap_err();
    assert!(err.to_string().contains("shorter than"), "{err}");
}

#[test]
fn decoded_resolved_ref_reads_extensions_within_its_borrow() {
    let metadata = Metadata::builder()
        .version(v4::DBN_VERSION)
        .dataset(Dataset::XnasItch)
        .schema(Some(Schema::Mbo))
        .start(0)
        .stype_in(Some(SType::RawSymbol))
        .stype_out(SType::InstrumentId)
        .ts_out(true)
        .layout(layout_with_ts_out())
        .build();
    let records = [mbo_with_ts_out(1, TS_OUT), mbo_with_ts_out(2, TS_OUT + 1)];
    let mut encoded = Vec::new();
    Encoder::new(&mut encoded, &metadata)
        .unwrap()
        .encode_refs(&records.each_ref().map(|buf| buf.as_rec_ref()))
        .unwrap();

    let mut decoder = Decoder::with_fsm(
        encoded.as_slice(),
        DbnFsm::builder()
            .header::<v4::RecordHeader>()
            .build()
            .unwrap(),
    )
    .unwrap();
    let mut decoded = Vec::new();
    while let Some(resolved) = decoder.decode_resolved().unwrap() {
        let rec = resolved.try_get::<v4::MboMsg>().unwrap();
        let base: &v4::MboMsg = &rec;
        decoded.push((base.order_id, rec.field(fields::TS_OUT).unwrap()));
        assert_eq!(rec.record_size(), BASE_LEN + 8);
    }
    assert_eq!(decoded, [(1, TS_OUT), (2, TS_OUT + 1)]);

    let mut decoder = Decoder::with_fsm(
        encoded.as_slice(),
        DbnFsm::builder()
            .header::<v4::RecordHeader>()
            .build()
            .unwrap(),
    )
    .unwrap();
    let rec = decoder
        .decode_resolved()
        .unwrap()
        .unwrap()
        .try_get::<v4::MboMsg>()
        .unwrap();
    let copied: v4::RecordBuf = rec.try_into().unwrap();
    assert_eq!(
        decoder
            .decode_resolved()
            .unwrap()
            .unwrap()
            .try_get::<v4::MboMsg>()
            .unwrap()
            .order_id,
        2
    );
    let index = decoder.layout_index().unwrap();
    assert_eq!(
        index
            .resolve(copied.as_rec_ref())
            .unwrap()
            .field(fields::TS_OUT),
        Some(TS_OUT),
        "a copy outlives the decoder's next call"
    );
}

#[test]
fn record_buf_copy_of_a_rec_keeps_extensions() {
    let index = index_with_ts_out();
    let buf = mbo_with_ts_out(2, TS_OUT);
    let rec = index
        .resolve(buf.as_rec_ref())
        .unwrap()
        .try_get::<v4::MboMsg>()
        .unwrap();

    let copied = v4::RecordBuf::<{ v4::MAX_RECORD_LEN }>::try_from(rec).unwrap();
    assert_eq!(copied.as_ref(), rec.as_ref());

    let base = v4::RecordBuf::<{ v4::MAX_RECORD_LEN }>::from(rec.base().clone());
    assert_eq!(base.record_size(), BASE_LEN, "a copied base is base-only");
    assert_eq!(
        base.as_ref()[2..],
        rec.as_ref()[2..BASE_LEN],
        "only the header length differs from the record's base bytes"
    );
}
