//! Aliasing and provenance coverage for the raw-pointer record views.
//!
//! These assertions only prove anything under
//! `cargo +nightly miri test --test soundness`.
#![allow(clippy::clone_on_copy)]

use std::mem::size_of;

use dbn::{
    layout::{LayoutIndex, StreamLayoutBuilder},
    v4::{self, fields, rtype},
    MboMsg, Record, RecordBuf, RecordHeaderMut, RecordMut, RecordRef, RecordRefMut, WithTsOut,
    SYMBOL_CSTR_LEN,
};

const TS_OUT: u64 = 1_658_441_851_999_000_000;

#[repr(align(8))]
struct AlignedBuf([u8; 128]);

fn mbo_buf() -> AlignedBuf {
    let mut mbo = MboMsg::default();
    mbo.hd.instrument_id = 1;
    mbo.order_id = 2;
    let src = mbo.as_ref();
    let mut buf = AlignedBuf([0; 128]);
    buf.0[..src.len()].copy_from_slice(src);
    buf
}

#[test]
fn get_mut_writes_through_pointer_from_new() {
    let mut buf = mbo_buf();
    // Safety: 8-aligned and holds a valid `MboMsg`
    let mut rec = unsafe { RecordRefMut::new(&mut buf.0) };
    rec.get_mut::<MboMsg>().unwrap().order_id = 7;
    assert_eq!(rec.get::<MboMsg>().unwrap().order_id, 7);
}

#[test]
fn try_get_mut_writes_through_pointer_from_new() {
    let mut buf = mbo_buf();
    // Safety: 8-aligned and holds a valid `MboMsg`
    let mut rec = unsafe { RecordRefMut::new(&mut buf.0) };
    rec.try_get_mut::<MboMsg>().unwrap().order_id = 8;
    assert_eq!(rec.try_get::<MboMsg>().unwrap().order_id, 8);
}

#[test]
fn get_mut_unchecked_writes_through_pointer_from_new() {
    let mut buf = mbo_buf();
    // Safety: 8-aligned and holds a valid `MboMsg`
    let mut rec = unsafe { RecordRefMut::new(&mut buf.0) };
    // Safety: `has::<MboMsg>` holds for this buffer
    unsafe { rec.get_mut_unchecked::<MboMsg>() }.order_id = 9;
    assert_eq!(rec.get::<MboMsg>().unwrap().order_id, 9);
}

#[test]
fn header_mut_writes_through_pointer_from_new() {
    let mut buf = mbo_buf();
    // Safety: 8-aligned and holds a valid `MboMsg`.
    let mut rec = unsafe { RecordRefMut::<dbn::RecordHeader>::new(&mut buf.0) };
    rec.header_mut().instrument_id = 11;
    assert_eq!(rec.instrument_id(), 11);
}

#[test]
fn get_mut_reaches_past_the_header_from_a_record_borrow() {
    let mut mbo = MboMsg::default();
    let mut rec = RecordRefMut::from(&mut mbo);
    let inner = rec.get_mut::<MboMsg>().unwrap();
    inner.hd.instrument_id = 21;
    inner.order_id = 22;
    inner.price = 23;
    assert_eq!(mbo.order_id, 22);
    assert_eq!(mbo.price, 23);
    assert_eq!(mbo.hd.instrument_id, 21);
}

#[test]
fn header_read_does_not_outlive_a_later_mutation() {
    let mut mbo = MboMsg::default();
    let mut rec = RecordRefMut::from(&mut mbo);
    let instrument_id = rec.header().instrument_id;
    rec.header_mut().instrument_id = instrument_id + 1;
    assert_eq!(rec.instrument_id(), u64::from(instrument_id) + 1);
}

#[test]
fn shared_view_reads_after_mutation_through_the_owner() {
    let mut mbo = MboMsg::default();
    let mut rec = RecordRefMut::from(&mut mbo);
    rec.get_mut::<MboMsg>().unwrap().order_id = 12;
    let shared: RecordRef = rec.as_rec_ref();
    assert_eq!(shared.get::<MboMsg>().unwrap().order_id, 12);
}

#[test]
fn record_buf_round_trips_through_a_mutable_view() {
    let mbo = MboMsg {
        order_id: 3,
        ..Default::default()
    };
    let mut buf: RecordBuf = RecordBuf::from(mbo);
    let mut rec = buf.as_rec_ref_mut();
    rec.get_mut::<MboMsg>().unwrap().order_id = 13;
    assert_eq!(buf.get::<MboMsg>().unwrap().order_id, 13);
}

#[test]
fn clone_of_a_record_borrowed_with_ts_out_holds_only_its_struct() {
    let with_ts_out = WithTsOut::new(MboMsg::default(), TS_OUT);
    let mbo = RecordRef::from(&with_ts_out)
        .get::<MboMsg>()
        .unwrap()
        .clone();
    assert_eq!(mbo.as_ref().len(), size_of::<MboMsg>());
}

#[test]
#[should_panic(expected = "header describes")]
fn record_ref_from_a_clone_with_ts_out_panics() {
    let with_ts_out = WithTsOut::new(MboMsg::default(), TS_OUT);
    let mbo = RecordRef::from(&with_ts_out)
        .get::<MboMsg>()
        .unwrap()
        .clone();
    let _ = RecordRef::from(&mbo);
}

#[test]
fn v4_typed_view_holds_only_base_bytes() {
    let (buf, index) = v4_mbo_with_ts_out();
    let rec = buf.as_rec_ref();
    let mbo = rec.get::<v4::MboMsg>().unwrap();
    assert_eq!(mbo.as_ref().len(), size_of::<v4::MboMsg>());
    assert_eq!(rec.as_ref().len(), size_of::<v4::MboMsg>() + 8);
    let resolved = index.resolve(rec).unwrap();
    assert_eq!(resolved.field(fields::TS_OUT), Some(TS_OUT));
    let mbo = resolved.get::<v4::MboMsg>().unwrap();
    assert_eq!(mbo.field(fields::TS_OUT), Some(TS_OUT));
}

#[test]
#[should_panic(expected = "header describes")]
fn v4_record_ref_from_a_clone_with_extensions_panics() {
    let (buf, _) = v4_mbo_with_ts_out();
    let mbo = buf.get::<v4::MboMsg>().unwrap().clone();
    assert_eq!(mbo.as_ref().len(), size_of::<v4::MboMsg>());
    let _ = v4::RecordRef::from(&mbo);
}

#[test]
#[should_panic(expected = "header describes")]
fn v4_framing_rtype_on_a_compiled_struct_panics() {
    let mbo = v4::MboMsg {
        hd: v4::RecordHeader::new::<v4::MboMsg>(0xFE, u16::MAX, 0, 0),
        ..Default::default()
    };
    assert_eq!(mbo.as_ref().len(), size_of::<v4::MboMsg>());
    let _ = v4::RecordRef::from(&mbo);
}

fn v4_mbo_with_ts_out() -> (v4::RecordBuf, LayoutIndex) {
    let mut sb = StreamLayoutBuilder::new(1, SYMBOL_CSTR_LEN as u16);
    let mut mbo = sb.layout_of::<v4::MboMsg>(rtype::MBO);
    mbo.finish_base();
    mbo.field(fields::TS_OUT, "ts_out");
    mbo.finish();
    let layout = sb.build().unwrap();
    let index = LayoutIndex::new(&layout, v4::layouts::default_layout()).unwrap();

    let base = size_of::<v4::MboMsg>();
    let mut buf = v4::RecordBuf::from(v4::MboMsg::default());
    // SAFETY: `v4::RecordBuf` holds the largest record a layout can describe
    unsafe { buf.header_mut().set_record_size(base + 8) };
    buf.raw_buf_mut()[base..base + 8].copy_from_slice(&TS_OUT.to_le_bytes());
    (buf, index)
}
