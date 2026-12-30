//! DBN version 4 decoding, stream layouts, and encoding.

pub mod decode;
pub mod encode;
pub mod layout;

use std::mem::{align_of, offset_of, size_of};

use dbn::v4::RecordHeader;

/// The DBN version 4 record header, common to every version 4 record. A record's size
/// in bytes is `24 + length`, plus `trailer_length` for a framing record (an `rtype`
/// from `0xF0` to `0xFF`), which holds it in place of `publisher_id` and `_reserved`.
//
// cbindgen limitation (no exporting two different types of the same name) requires us
// to redeclare this type.
#[repr(C)]
pub struct V4RecordHeader {
    /// The number of bytes following the header.
    pub length: u16,
    /// The record type.
    pub rtype: u16,
    /// The publisher ID assigned by Databento, which denotes the dataset and venue.
    pub publisher_id: u16,
    pub _reserved: [u8; 2],
    /// The numeric instrument ID.
    pub instrument_id: u64,
    /// The matching-engine-received timestamp expressed as the number of nanoseconds
    /// since the UNIX epoch.
    pub ts_event: u64,
}

const _: () = {
    assert!(size_of::<V4RecordHeader>() == size_of::<RecordHeader>());
    assert!(align_of::<V4RecordHeader>() == align_of::<RecordHeader>());
    assert!(offset_of!(V4RecordHeader, rtype) == offset_of!(RecordHeader, rtype));
    assert!(offset_of!(V4RecordHeader, publisher_id) == offset_of!(RecordHeader, publisher_id));
    assert!(offset_of!(V4RecordHeader, instrument_id) == offset_of!(RecordHeader, instrument_id));
    assert!(offset_of!(V4RecordHeader, ts_event) == offset_of!(RecordHeader, ts_event));
};

/// The size of the record starting with `header` in bytes, including a framing
/// record's trailer. Returns 0 if `header` is null.
///
/// # Safety
/// Verifies `header` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnV4RecordHeader_record_size(header: *const V4RecordHeader) -> usize {
    header
        .cast::<RecordHeader>()
        .as_ref()
        .map_or(0, RecordHeader::record_size)
}

#[cfg(test)]
mod tests {
    use std::{
        ffi::{c_char, CStr},
        fs::File,
        ptr::{null, null_mut},
    };

    use dbn::{
        decode::{
            dbn::{fsm::DbnFsm, v4::Decoder as RustV4Decoder},
            DbnMetadata, DecodeRecordRef,
        },
        encode::dbn::v4::Encoder,
        layout::{
            FieldDef, LayoutIndex, RecordLayoutBuilder, StreamLayout, StreamLayoutBuilder, Verdict,
        },
        v4::{
            self as dbn_v4,
            fields::{Field, FieldType},
            layouts::default_layout,
            rtype,
            types::{Char, OpenEnum},
            TradeMsg,
        },
        Action, Metadata, SType, Schema, SymbolInterval, VersionUpgradePolicy, UNDEF_TIMESTAMP,
    };
    use rstest::rstest;

    use super::{decode::*, encode::*, layout::*, *};
    use crate::{
        decode::{DecoderError, ProcessStatus},
        encode::{
            DbnMetadata_encode, DbnMetadata_encoded_size, EncodeError, MetadataRef, NULL_SCHEMA,
            NULL_STYPE,
        },
        metadata::{DbnMetadata_free, StrRef},
        test_utils::str_ref_to_string,
    };

    const START_TS: u64 = 1_697_240_529_000_000_000;

    fn fixture(name: &str) -> Vec<u8> {
        let path = format!("{}/../tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
        zstd::stream::decode_all(File::open(path).unwrap()).unwrap()
    }

    fn metadata_len(stream: &[u8]) -> usize {
        8 + u32::from_le_bytes(stream[4..8].try_into().unwrap()) as usize
    }

    fn options(upgrade_policy: VersionUpgradePolicy) -> V4DecoderOptions {
        V4DecoderOptions {
            upgrade_policy: upgrade_policy as u8,
            input_version: 0,
            skip_metadata: false,
            ts_out: false,
            buffer_size: 0,
        }
    }

    struct Decoded {
        metadata: Option<Box<Metadata>>,
        // The full bytes of each record, framing records included
        records: Vec<Vec<u8>>,
        error: Option<String>,
    }

    /// Feeds `stream` `chunk_len` bytes at a time, draining `capacity` records per call.
    fn decode(
        options: &V4DecoderOptions,
        skip_framing_records: bool,
        stream: &[u8],
        chunk_len: usize,
        capacity: u32,
    ) -> Decoded {
        let mut decoded = Decoded {
            metadata: None,
            records: Vec::new(),
            error: None,
        };
        let mut slots: Vec<*const V4RecordHeader> = vec![null(); capacity as usize];
        unsafe {
            let decoder = DbnV4Decoder_create(options, null_mut());
            assert!(!decoder.is_null());
            DbnV4Decoder_set_skip_framing_records(decoder, skip_framing_records);
            'feed: for chunk in stream.chunks(chunk_len) {
                DbnV4Decoder_write_all(decoder, chunk.as_ptr(), chunk.len());
                loop {
                    let outcome = DbnV4Decoder_process_many(decoder, slots.as_mut_ptr(), capacity);
                    match outcome.status {
                        ProcessStatus::ReadMore => break,
                        ProcessStatus::Metadata => {
                            let metadata = DbnV4Decoder_take_metadata(decoder);
                            decoded.metadata = Some(Box::from_raw(metadata));
                        }
                        ProcessStatus::Record => {
                            assert!(outcome.count >= 1 && outcome.count <= capacity);
                            for &header in &slots[..outcome.count as usize] {
                                let size = DbnV4RecordHeader_record_size(header);
                                decoded.records.push(
                                    std::slice::from_raw_parts(header.cast::<u8>(), size).to_vec(),
                                );
                            }
                        }
                        ProcessStatus::Error => {
                            let err = DbnV4Decoder_last_error(decoder);
                            decoded.error =
                                Some(CStr::from_ptr(err).to_string_lossy().into_owned());
                            break 'feed;
                        }
                    }
                }
            }
            DbnV4Decoder_free(decoder);
        }
        decoded
    }

    #[rstest]
    fn fixtures_round_trip_in_chunks(
        #[values(
            "opra_test_data.cmbp-1.v4.dbn.zst",
            "opra_test_data.definition.v4.dbn.zst",
            "test_data.bbo-1m.v4.dbn.zst",
            "test_data.bbo-1s.v4.dbn.zst",
            "test_data.cbbo-1s.v4.dbn.zst",
            "test_data.cmbp-1.v4.dbn.zst",
            "test_data.definition.v4.dbn.zst",
            "test_data.imbalance.v4.dbn.zst",
            "test_data.mbo.v4.dbn.zst",
            "test_data.mbp-10.v4.dbn.zst",
            "test_data.mbp-1.v4.dbn.zst",
            "test_data.ohlcv-1d.v4.dbn.zst",
            "test_data.ohlcv-1h.v4.dbn.zst",
            "test_data.ohlcv-1m.v4.dbn.zst",
            "test_data.ohlcv-1s.v4.dbn.zst",
            "test_data.statistics.v4.dbn.zst",
            "test_data.status.v4.dbn.zst",
            "test_data.tbbo.v4.dbn.zst",
            "test_data.trades.v4.dbn.zst"
        )]
        name: &str,
        #[values(1, 2, 32)] capacity: u32,
    ) {
        let stream = fixture(name);
        let decoded = decode(
            &options(VersionUpgradePolicy::ExpectV4),
            false,
            &stream,
            13,
            capacity,
        );
        assert!(decoded.error.is_none(), "{:?}", decoded.error);
        assert_eq!(decoded.metadata.unwrap().version, dbn_v4::DBN_VERSION);
        assert_eq!(
            decoded.records.concat(),
            &stream[metadata_len(&stream)..],
            "records aren't the stream's bytes"
        );
    }

    #[rstest]
    fn upgrades_pre_v4_input_as_rust_does(
        #[values(
            "test_data.trades.v1.dbn.zst",
            "test_data.trades.v2.dbn.zst",
            "test_data.trades.v3.dbn.zst"
        )]
        name: &str,
        #[values(1, 32)] capacity: u32,
    ) {
        let stream = fixture(name);
        let upgraded = decode(
            &options(VersionUpgradePolicy::UpgradeToV4),
            false,
            &stream,
            13,
            capacity,
        );
        assert!(upgraded.error.is_none(), "{:?}", upgraded.error);

        let fsm = DbnFsm::builder().header::<RecordHeader>().build().unwrap();
        let mut decoder = RustV4Decoder::with_fsm(stream.as_slice(), fsm).unwrap();
        let mut expected = Vec::new();
        while let Some(rec) = decoder.decode_record_ref().unwrap() {
            expected.push(rec.as_ref().to_vec());
        }
        assert_eq!(upgraded.metadata.as_deref(), Some(decoder.metadata()));
        assert_eq!(upgraded.records, expected);
    }

    #[rstest]
    #[case::as_is_v3(VersionUpgradePolicy::AsIs, "test_data.trades.v3.dbn.zst", false)]
    #[case::as_is_v4(VersionUpgradePolicy::AsIs, "test_data.trades.v4.dbn.zst", true)]
    #[case::upgrade_v3(VersionUpgradePolicy::UpgradeToV4, "test_data.trades.v3.dbn.zst", true)]
    #[case::upgrade_v4(VersionUpgradePolicy::UpgradeToV4, "test_data.trades.v4.dbn.zst", true)]
    #[case::expect_v3(VersionUpgradePolicy::ExpectV4, "test_data.trades.v3.dbn.zst", false)]
    #[case::expect_v4(VersionUpgradePolicy::ExpectV4, "test_data.trades.v4.dbn.zst", true)]
    #[case::to_v3_v3(
        VersionUpgradePolicy::UpgradeToV3,
        "test_data.trades.v3.dbn.zst",
        false
    )]
    #[case::to_v3_v4(
        VersionUpgradePolicy::UpgradeToV3,
        "test_data.trades.v4.dbn.zst",
        false
    )]
    fn decodes_per_policy(
        #[case] upgrade_policy: VersionUpgradePolicy,
        #[case] name: &str,
        #[case] is_ok: bool,
    ) {
        let decoded = decode(&options(upgrade_policy), false, &fixture(name), 4096, 32);
        assert_eq!(decoded.error.is_none(), is_ok, "{:?}", decoded.error);
        assert_eq!(!decoded.records.is_empty(), is_ok);
    }

    #[rstest]
    #[case::pre_v4_policy(VersionUpgradePolicy::UpgradeToV3, 0)]
    #[case::pre_v4_policy_and_version(VersionUpgradePolicy::UpgradeToV3, 3)]
    #[case::expect_v4_with_v3(VersionUpgradePolicy::ExpectV4, 3)]
    fn create_without_metadata_rejects_incompatible_options(
        #[case] upgrade_policy: VersionUpgradePolicy,
        #[case] input_version: u8,
    ) {
        let options = V4DecoderOptions {
            input_version,
            skip_metadata: true,
            ..options(upgrade_policy)
        };
        let mut error = DecoderError::NullOptions;
        assert!(unsafe { DbnV4Decoder_create(&options, &mut error) }.is_null());
        assert_eq!(error, DecoderError::IncompatiblePolicyAndVersion);
    }

    #[rstest]
    #[case::null_options(None, DecoderError::NullOptions)]
    #[case::invalid_upgrade_policy(
        Some(V4DecoderOptions { upgrade_policy: 9, ..options(VersionUpgradePolicy::AsIs) }),
        DecoderError::InvalidUpgradePolicy
    )]
    #[case::invalid_input_version(
        Some(V4DecoderOptions { input_version: 9, ..options(VersionUpgradePolicy::AsIs) }),
        DecoderError::InvalidInputVersion
    )]
    fn create_rejects_invalid_options(
        #[case] options: Option<V4DecoderOptions>,
        #[case] expected: DecoderError,
    ) {
        let ptr = options.as_ref().map_or(null(), |o| o as *const _);
        let mut error = DecoderError::IncompatiblePolicyAndVersion;
        assert!(unsafe { DbnV4Decoder_create(ptr, &mut error) }.is_null());
        assert_eq!(error, expected);
    }

    fn trade(instrument_id: u64) -> TradeMsg {
        TradeMsg {
            hd: dbn_v4::RecordHeader::new::<TradeMsg>(rtype::MBP_0, 1, instrument_id, START_TS),
            price: 4_500_250_000_000,
            size: 3,
            ..Default::default()
        }
    }

    fn interval(start_ts: u64, instrument_id: u64, symbol: &str) -> SymbolInterval {
        SymbolInterval {
            start_ts,
            end_ts: UNDEF_TIMESTAMP,
            instrument_id,
            stype_in_symbol: symbol.to_owned(),
            stype_out_symbol: instrument_id.to_string(),
        }
    }

    fn v4_metadata() -> Metadata {
        Metadata::builder()
            .version(dbn_v4::DBN_VERSION)
            .dataset("XNAS.ITCH")
            .schema(Some(Schema::Trades))
            .start(START_TS)
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .layout(default_layout().clone())
            .intervals(vec![interval(START_TS, 1, "AAPL")])
            .build()
    }

    fn groups() -> [(u64, Vec<SymbolInterval>); 2] {
        [
            (START_TS + 10, vec![interval(START_TS + 10, 2, "MSFT")]),
            (
                START_TS + 20,
                vec![
                    interval(START_TS + 20, 1, "AAPL.N"),
                    interval(START_TS + 20, 3, "NVDA"),
                ],
            ),
        ]
    }

    /// Three trades with a record group before each of the last two, encoded by Rust.
    fn stream_with_groups() -> Vec<u8> {
        let mut stream = Vec::new();
        let mut encoder = Encoder::new(&mut stream, &v4_metadata()).unwrap();
        encoder.encode(&trade(1)).unwrap();
        for (i, (start_ts, intervals)) in groups().iter().enumerate() {
            encoder
                .encode_record_group_header(*start_ts, intervals)
                .unwrap();
            encoder.encode(&trade(i as u64 + 2)).unwrap();
        }
        stream
    }

    fn str_ref(s: &str) -> StrRef {
        StrRef {
            data: s.as_ptr() as *const c_char,
            len: s.len(),
        }
    }

    fn interval_refs(intervals: &[SymbolInterval]) -> Vec<SymbolIntervalRef> {
        intervals
            .iter()
            .map(|i| SymbolIntervalRef {
                start_ts: i.start_ts,
                end_ts: i.end_ts,
                instrument_id: i.instrument_id,
                stype_in_symbol: str_ref(&i.stype_in_symbol),
                stype_out_symbol: str_ref(&i.stype_out_symbol),
            })
            .collect()
    }

    unsafe fn intervals_of_group(group: *const RecordGroup) -> Vec<SymbolInterval> {
        (0..DbnRecordGroup_intervals_count(group))
            .map(|i| {
                let mut out = SymbolIntervalRef {
                    start_ts: 0,
                    end_ts: 0,
                    instrument_id: 0,
                    stype_in_symbol: StrRef::null(),
                    stype_out_symbol: StrRef::null(),
                };
                assert!(DbnRecordGroup_interval(group, i, &mut out));
                SymbolInterval {
                    start_ts: out.start_ts,
                    end_ts: out.end_ts,
                    instrument_id: out.instrument_id,
                    stype_in_symbol: str_ref_to_string(out.stype_in_symbol),
                    stype_out_symbol: str_ref_to_string(out.stype_out_symbol),
                }
            })
            .collect()
    }

    #[rstest]
    fn framing_records_pass_through_on_request(
        #[values(false, true)] skip_framing_records: bool,
        #[values(1, 32)] capacity: u32,
    ) {
        let decoded = decode(
            &options(VersionUpgradePolicy::ExpectV4),
            skip_framing_records,
            &stream_with_groups(),
            7,
            capacity,
        );
        assert!(decoded.error.is_none(), "{:?}", decoded.error);
        let rtypes: Vec<u16> = decoded
            .records
            .iter()
            .map(|rec| u16::from_le_bytes([rec[2], rec[3]]))
            .collect();
        let group = dbn_v4::framing::RecordGroupHeaderMsg::RTYPE;
        if !skip_framing_records {
            assert_eq!(
                rtypes,
                [rtype::MBP_0, group, rtype::MBP_0, group, rtype::MBP_0]
            );
            let parsed: Vec<_> = decoded
                .records
                .iter()
                .filter(|rec| u16::from_le_bytes([rec[2], rec[3]]) == group)
                .map(|rec| unsafe {
                    let group = DbnRecordGroup_parse(rec.as_ptr(), rec.len());
                    assert!(!group.is_null());
                    let parsed = (DbnRecordGroup_start_ts(group), intervals_of_group(group));
                    DbnRecordGroup_free(group);
                    parsed
                })
                .collect();
            assert_eq!(parsed, groups());
        } else {
            assert_eq!(rtypes, [rtype::MBP_0; 3]);
        }
    }

    #[test]
    fn set_skip_framing_records_takes_effect_mid_stream() {
        let stream = stream_with_groups();
        let mut slot: *const V4RecordHeader = null();
        unsafe {
            let decoder = DbnV4Decoder_create(&options(VersionUpgradePolicy::ExpectV4), null_mut());
            assert!(!decoder.is_null());
            DbnV4Decoder_write_all(decoder, stream.as_ptr(), stream.len());
            let metadata = DbnV4Decoder_process_many(decoder, &mut slot, 1);
            assert_eq!(metadata.status, ProcessStatus::Metadata);
            DbnMetadata_free(DbnV4Decoder_take_metadata(decoder));
            let mut next_rtype = || {
                let outcome = DbnV4Decoder_process_many(decoder, &mut slot, 1);
                assert_eq!(outcome.status, ProcessStatus::Record);
                (*slot).rtype
            };
            let group = dbn_v4::framing::RecordGroupHeaderMsg::RTYPE;
            assert_eq!(next_rtype(), rtype::MBP_0);
            DbnV4Decoder_set_skip_framing_records(decoder, false);
            assert_eq!(next_rtype(), group);
            assert_eq!(next_rtype(), rtype::MBP_0);
            DbnV4Decoder_set_skip_framing_records(decoder, true);
            assert_eq!(next_rtype(), rtype::MBP_0);
            assert_eq!(
                DbnV4Decoder_process_many(decoder, &mut slot, 1).status,
                ProcessStatus::ReadMore
            );
            DbnV4Decoder_free(decoder);
        }
    }

    #[test]
    fn record_group_parse_rejects_undefined_start_ts() {
        let groups = groups();
        let (start_ts, intervals) = &groups[0];
        let refs = interval_refs(intervals);
        let mut buffer = vec![0; 256];
        let mut error = EncodeError::Encode;
        let len = unsafe {
            DbnRecordGroup_encode(
                *start_ts,
                refs.as_ptr(),
                refs.len(),
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut error,
            )
        };
        assert!(len > 0, "{error:?}");
        buffer.truncate(len as usize);
        unsafe {
            let group = DbnRecordGroup_parse(buffer.as_ptr(), buffer.len());
            assert!(!group.is_null());
            DbnRecordGroup_free(group);
        }
        buffer[16..24].copy_from_slice(&UNDEF_TIMESTAMP.to_le_bytes());
        assert!(unsafe { DbnRecordGroup_parse(buffer.as_ptr(), buffer.len()) }.is_null());
    }

    #[test]
    fn record_group_encode_rejects_undefined_start_ts() {
        let groups = groups();
        let refs = interval_refs(&groups[0].1);
        let mut buffer = vec![0; 256];
        let mut error = EncodeError::BufferTooSmall;
        let len = unsafe {
            DbnRecordGroup_encode(
                UNDEF_TIMESTAMP,
                refs.as_ptr(),
                refs.len(),
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut error,
            )
        };
        assert_eq!(len, -1);
        assert_eq!(error, EncodeError::Encode);
    }

    #[test]
    fn metadata_intervals_are_readable() {
        let metadata = v4_metadata();
        unsafe {
            assert_eq!(DbnMetadata_intervals_count(&metadata), 1);
            let mut out = SymbolIntervalRef {
                start_ts: 0,
                end_ts: 0,
                instrument_id: 0,
                stype_in_symbol: StrRef::null(),
                stype_out_symbol: StrRef::null(),
            };
            assert!(DbnMetadata_interval(&metadata, 0, &mut out));
            assert_eq!(out.start_ts, START_TS);
            assert_eq!(out.end_ts, UNDEF_TIMESTAMP);
            assert_eq!(out.instrument_id, 1);
            assert_eq!(str_ref_to_string(out.stype_in_symbol), "AAPL");
            assert_eq!(str_ref_to_string(out.stype_out_symbol), "1");
            assert!(!DbnMetadata_interval(&metadata, 1, &mut out));
        }
    }

    fn record_layout_info(layout: *const StreamLayoutInfo, index: usize) -> RecordLayoutInfo {
        let mut out = RecordLayoutInfo {
            rtype: 0,
            schema: 0,
            base_record_size: 0,
            record_size: 0,
            verdict: u8::MAX,
            has_compiled_hash: false,
            layout_hash: 0,
            fields_count: 0,
        };
        assert!(unsafe { DbnStreamLayoutInfo_record_layout(layout, index, &mut out) });
        out
    }

    fn field(layout: *const StreamLayoutInfo, rec: usize, field: usize) -> (FieldDef, String) {
        let mut def = default_layout().record_layouts[0].field_defs[0];
        let name = unsafe { DbnStreamLayoutInfo_field(layout, rec, field, &mut def) };
        assert!(!name.data.is_null());
        (def, unsafe { str_ref_to_string(name) })
    }

    unsafe fn offset_of<T: FieldType>(
        layout: *const StreamLayoutInfo,
        rtype: u16,
        field: Field<T>,
    ) -> i32 {
        let label_name = T::LABELS.map_or_else(StrRef::null, |labels| str_ref(labels.name));
        DbnStreamLayoutInfo_offset_of(
            layout,
            rtype,
            field.id(),
            T::TYPE_ID,
            T::ARRAY_WIRE_SIZE.unwrap_or(0),
            label_name,
        )
    }

    fn trade_condition<T: FieldType>() -> Field<T> {
        Field::new(dbn_v4::fields::TRADE_CONDITION.id())
    }

    fn assert_offset_of_matches_rust<T: FieldType>(
        declare: impl FnOnce(&mut RecordLayoutBuilder<'_>),
        field: Field<T>,
    ) -> i32 {
        let mut sb = StreamLayoutBuilder::new(1, dbn::SYMBOL_CSTR_LEN as u16);
        let mut trades = sb.layout_of::<TradeMsg>(rtype::MBP_0);
        trades.finish_base();
        declare(&mut trades);
        trades.finish();
        let stream = sb.build().unwrap();
        let expected = LayoutIndex::new(&stream, default_layout())
            .unwrap()
            .offset_of(rtype::MBP_0, Field::<T>::new(field.id()))
            .map_or(-1, |offset| i32::from(offset.offset()));
        let metadata = Metadata {
            layout: Some(stream),
            ..v4_metadata()
        };
        unsafe {
            let layout = DbnMetadata_layout(&metadata);
            let got = offset_of(layout, rtype::MBP_0, field);
            DbnStreamLayoutInfo_free(layout);
            assert_eq!(got, expected);
            got
        }
    }

    #[test]
    fn offset_of_resolves_each_declared_type() {
        let declare_char = |r: &mut RecordLayoutBuilder<'_>| {
            r.field(trade_condition::<Char>(), "trade_condition");
        };
        let declare_array = |r: &mut RecordLayoutBuilder<'_>| {
            r.field(trade_condition::<[Char; 4]>(), "trade_condition");
        };
        assert!(assert_offset_of_matches_rust(declare_char, trade_condition::<Char>()) > 0);
        assert_eq!(
            assert_offset_of_matches_rust(declare_char, trade_condition::<[Char; 4]>()),
            -1
        );
        assert!(assert_offset_of_matches_rust(declare_array, trade_condition::<[Char; 4]>()) > 0);
        assert_eq!(
            assert_offset_of_matches_rust(declare_array, trade_condition::<[Char; 8]>()),
            -1
        );
        assert_eq!(
            assert_offset_of_matches_rust(declare_array, trade_condition::<Char>()),
            -1
        );
        assert_eq!(
            assert_offset_of_matches_rust(|_| {}, trade_condition::<Char>()),
            -1
        );
    }

    #[test]
    fn offset_of_checks_enum_labels() {
        let unpaired_side = dbn_v4::fields::UNPAIRED_SIDE;
        let side_as_action = Field::<OpenEnum<Action>>::new(unpaired_side.id());
        let declare = |r: &mut RecordLayoutBuilder<'_>| {
            r.field(unpaired_side, "unpaired_side");
        };
        assert!(assert_offset_of_matches_rust(declare, unpaired_side) > 0);
        assert_eq!(assert_offset_of_matches_rust(declare, side_as_action), -1);
    }

    #[test]
    fn offset_of_resolves_every_default_layout_field() {
        let metadata = v4_metadata();
        let index = LayoutIndex::new(default_layout(), default_layout()).unwrap();
        unsafe {
            let layout = DbnMetadata_layout(&metadata);
            for rec in &default_layout().record_layouts {
                for def in rec.field_defs.iter().filter(|def| !def.is_padding()) {
                    let rust = index.field_by_id(rec.rtype, def.field_id).unwrap();
                    let label_name = rust
                        .label_def()
                        .map_or_else(StrRef::null, |ld| str_ref(&ld.name));
                    let array_wire_size = if def.is_array() { def.size } else { 0 };
                    assert_eq!(
                        DbnStreamLayoutInfo_offset_of(
                            layout,
                            rec.rtype,
                            def.field_id,
                            def.type_id,
                            array_wire_size,
                            label_name,
                        ),
                        i32::from(def.offset),
                        "rtype {:#06X} field {:#06X}",
                        rec.rtype,
                        def.field_id
                    );
                }
            }
            assert_eq!(offset_of(layout, rtype::MBO, Field::<u64>::new(0x7FFF)), -1);
            DbnStreamLayoutInfo_free(layout);
        }
    }

    #[test]
    fn layout_export_reproduces_the_default_layout() {
        let metadata = v4_metadata();
        let expected = default_layout();
        unsafe {
            let layout = DbnMetadata_layout(&metadata);
            assert!(!layout.is_null());
            assert_eq!(
                DbnStreamLayoutInfo_record_layouts_count(layout),
                expected.record_layouts.len()
            );
            for (i, rec) in expected.record_layouts.iter().enumerate() {
                let info = record_layout_info(layout, i);
                assert_eq!(info.rtype, rec.rtype);
                assert_eq!(info.schema, rec.schema);
                assert_eq!(info.base_record_size, rec.base_record_size);
                assert_eq!(info.record_size, rec.record_size());
                assert_eq!(
                    info.verdict,
                    Verdict::Compiled as u8,
                    "rtype {:#06X}",
                    rec.rtype
                );
                assert!(info.has_compiled_hash);
                assert_eq!(info.layout_hash, rec.layout_hash);
                assert_eq!(info.fields_count, rec.field_defs.len());
                for (j, (def, name)) in rec.field_defs.iter().zip(&rec.field_names).enumerate() {
                    assert_eq!(field(layout, i, j), (*def, name.clone()));
                }
                let mut out = rec.field_defs[0];
                assert!(
                    DbnStreamLayoutInfo_field(layout, i, rec.field_defs.len(), &mut out)
                        .data
                        .is_null()
                );
            }

            let size = DbnStreamLayoutInfo_encoded_size(layout);
            let mut encoded = vec![0; size];
            let mut error = EncodeError::Encode;
            assert_eq!(
                DbnStreamLayoutInfo_encode(layout, encoded.as_mut_ptr(), size - 1, &mut error),
                -1
            );
            assert_eq!(error, EncodeError::BufferTooSmall);
            assert_eq!(
                DbnStreamLayoutInfo_encode(layout, encoded.as_mut_ptr(), size, &mut error),
                size as isize
            );
            let mut expected_bytes = Vec::new();
            dbn::layout::wire::encode(&mut expected_bytes, expected).unwrap();
            assert_eq!(encoded, expected_bytes);
            DbnStreamLayoutInfo_free(layout);
        }
    }

    #[test]
    fn layout_is_null_before_v4() {
        let metadata = Metadata::builder()
            .dataset("XNAS.ITCH")
            .schema(Some(Schema::Trades))
            .start(START_TS)
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .build();
        assert!(unsafe { DbnMetadata_layout(&metadata) }.is_null());
    }

    #[test]
    fn layout_export_reports_verdicts() {
        const RTYPE_CUSTOM: u16 = 0x01A0;
        let mut sb = StreamLayoutBuilder::new(1, dbn::SYMBOL_CSTR_LEN as u16);
        let mut trades = sb.layout_of::<TradeMsg>(rtype::MBP_0);
        trades.finish_base();
        trades.field(dbn_v4::fields::TS_OUT, "ts_out");
        trades.finish();
        let mut custom = sb.record(RTYPE_CUSTOM, Schema::Trades as u16, "CustomMsg");
        custom.field(dbn_v4::fields::PRICE, "price");
        custom.finish();
        let layout: StreamLayout = sb.build().unwrap();
        let metadata = Metadata {
            layout: Some(layout),
            ..v4_metadata()
        };
        unsafe {
            let layout = DbnMetadata_layout(&metadata);
            let infos: Vec<_> = (0..DbnStreamLayoutInfo_record_layouts_count(layout))
                .map(|i| record_layout_info(layout, i))
                .map(|info| (info.rtype, info.verdict, info.has_compiled_hash))
                .collect();
            assert_eq!(
                infos,
                [
                    (rtype::MBP_0, Verdict::Compiled as u8, false),
                    (RTYPE_CUSTOM, Verdict::Dynamic as u8, false)
                ]
            );
            DbnStreamLayoutInfo_free(layout);
        }
    }

    /// Builds the metadata through `DbnV4Metadata_from_ref`, with the layout exported
    /// through `DbnStreamLayoutInfo_encode`.
    unsafe fn metadata_from_ref(metadata: &Metadata) -> *mut Metadata {
        let layout = DbnMetadata_layout(metadata);
        let mut layout_bytes = vec![0; DbnStreamLayoutInfo_encoded_size(layout)];
        let mut error = EncodeError::Encode;
        assert!(
            DbnStreamLayoutInfo_encode(
                layout,
                layout_bytes.as_mut_ptr(),
                layout_bytes.len(),
                &mut error
            ) > 0
        );
        DbnStreamLayoutInfo_free(layout);
        let symbols: Vec<_> = metadata.symbols.iter().map(|s| str_ref(s)).collect();
        let partial: Vec<_> = metadata.partial.iter().map(|s| str_ref(s)).collect();
        let not_found: Vec<_> = metadata.not_found.iter().map(|s| str_ref(s)).collect();
        let intervals = interval_refs(&metadata.intervals);
        let metadata_ref = V4MetadataRef {
            base: MetadataRef {
                version: metadata.version,
                dataset: str_ref(&metadata.dataset),
                schema: metadata.schema.map_or(NULL_SCHEMA, |s| s as u16),
                start: metadata.start,
                end: metadata.end.map_or(UNDEF_TIMESTAMP, |e| e.get()),
                limit: metadata.limit.map_or(0, |l| l.get()),
                stype_in: metadata.stype_in.map_or(NULL_STYPE, |s| s as u8),
                stype_out: metadata.stype_out as u8,
                ts_out: metadata.ts_out,
                symbols: symbols.as_ptr(),
                symbols_len: symbols.len(),
                partial: partial.as_ptr(),
                partial_len: partial.len(),
                not_found: not_found.as_ptr(),
                not_found_len: not_found.len(),
                mappings: null(),
                mappings_len: 0,
            },
            symbol_cstr_len: u16::try_from(metadata.symbol_cstr_len).unwrap(),
            intervals: intervals.as_ptr(),
            intervals_len: intervals.len(),
            layout: layout_bytes.as_ptr(),
            layout_len: layout_bytes.len(),
        };
        let handle = DbnV4Metadata_from_ref(&metadata_ref, &mut error);
        assert!(!handle.is_null(), "{error:?}");
        handle
    }

    unsafe fn encode_metadata(handle: *const Metadata) -> Vec<u8> {
        let mut error = EncodeError::Encode;
        let size = DbnMetadata_encoded_size(handle, &mut error);
        assert!(size > 0, "{error:?}");
        let mut buffer = vec![0; size as usize];
        assert_eq!(
            DbnMetadata_encode(handle, buffer.as_mut_ptr(), buffer.len(), &mut error),
            size,
            "{error:?}"
        );
        buffer
    }

    #[rstest]
    fn metadata_round_trips_through_from_ref(
        #[values(
            "opra_test_data.cmbp-1.v4.dbn.zst",
            "opra_test_data.definition.v4.dbn.zst",
            "test_data.bbo-1m.v4.dbn.zst",
            "test_data.bbo-1s.v4.dbn.zst",
            "test_data.cbbo-1s.v4.dbn.zst",
            "test_data.cmbp-1.v4.dbn.zst",
            "test_data.definition.v4.dbn.zst",
            "test_data.imbalance.v4.dbn.zst",
            "test_data.mbo.v4.dbn.zst",
            "test_data.mbp-10.v4.dbn.zst",
            "test_data.mbp-1.v4.dbn.zst",
            "test_data.ohlcv-1d.v4.dbn.zst",
            "test_data.ohlcv-1h.v4.dbn.zst",
            "test_data.ohlcv-1m.v4.dbn.zst",
            "test_data.ohlcv-1s.v4.dbn.zst",
            "test_data.statistics.v4.dbn.zst",
            "test_data.status.v4.dbn.zst",
            "test_data.tbbo.v4.dbn.zst",
            "test_data.trades.v4.dbn.zst"
        )]
        name: &str,
    ) {
        let stream = fixture(name);
        let original = decode(
            &options(VersionUpgradePolicy::ExpectV4),
            false,
            &stream,
            4096,
            32,
        )
        .metadata
        .unwrap();
        unsafe {
            let handle = metadata_from_ref(&original);
            let encoded = encode_metadata(handle);
            DbnMetadata_free(handle);
            let round_tripped = decode(
                &options(VersionUpgradePolicy::ExpectV4),
                false,
                &encoded,
                4096,
                32,
            )
            .metadata
            .unwrap();
            assert_eq!(round_tripped, original);
        }
    }

    #[test]
    fn encodes_a_stream_byte_equal_to_rust() {
        let mut stream = Vec::new();
        unsafe {
            let handle = metadata_from_ref(&v4_metadata());
            stream.extend(encode_metadata(handle));
            DbnMetadata_free(handle);
        }
        stream.extend_from_slice(trade(1).as_ref());
        for (i, (start_ts, intervals)) in groups().iter().enumerate() {
            let refs = interval_refs(intervals);
            let mut error = EncodeError::Encode;
            unsafe {
                let size = DbnRecordGroup_encoded_size(refs.as_ptr(), refs.len(), &mut error);
                assert!(size > 0, "{error:?}");
                let mut buffer = vec![0; size as usize];
                assert_eq!(
                    DbnRecordGroup_encode(
                        *start_ts,
                        refs.as_ptr(),
                        refs.len(),
                        buffer.as_mut_ptr(),
                        size as usize - 1,
                        &mut error,
                    ),
                    -1
                );
                assert_eq!(error, EncodeError::BufferTooSmall);
                assert_eq!(
                    DbnRecordGroup_encode(
                        *start_ts,
                        refs.as_ptr(),
                        refs.len(),
                        buffer.as_mut_ptr(),
                        buffer.len(),
                        &mut error,
                    ),
                    size
                );
                stream.extend(buffer);
            }
            stream.extend_from_slice(trade(i as u64 + 2).as_ref());
        }
        assert_eq!(stream, stream_with_groups());
    }

    #[rstest]
    #[case::not_v4(|r: &mut V4MetadataRef| r.base.version = 3, EncodeError::InvalidVersion)]
    #[case::null_layout(|r: &mut V4MetadataRef| r.layout = null(), EncodeError::InvalidLayout)]
    #[case::empty_layout(|r: &mut V4MetadataRef| r.layout_len = 0, EncodeError::InvalidLayout)]
    #[case::truncated_layout(|r: &mut V4MetadataRef| r.layout_len -= 1, EncodeError::InvalidLayout)]
    fn from_ref_rejects_invalid_metadata(
        #[case] corrupt: fn(&mut V4MetadataRef),
        #[case] expected: EncodeError,
    ) {
        let mut layout_bytes = Vec::new();
        dbn::layout::wire::encode(&mut layout_bytes, default_layout()).unwrap();
        let mut metadata_ref = V4MetadataRef {
            base: MetadataRef {
                version: dbn_v4::DBN_VERSION,
                dataset: str_ref("XNAS.ITCH"),
                schema: Schema::Trades as u16,
                start: START_TS,
                end: UNDEF_TIMESTAMP,
                limit: 0,
                stype_in: SType::RawSymbol as u8,
                stype_out: SType::InstrumentId as u8,
                ts_out: false,
                symbols: null(),
                symbols_len: 0,
                partial: null(),
                partial_len: 0,
                not_found: null(),
                not_found_len: 0,
                mappings: null(),
                mappings_len: 0,
            },
            symbol_cstr_len: dbn::SYMBOL_CSTR_LEN as u16,
            intervals: null(),
            intervals_len: 0,
            layout: layout_bytes.as_ptr(),
            layout_len: layout_bytes.len(),
        };
        let mut error = EncodeError::Encode;
        let handle = unsafe { DbnV4Metadata_from_ref(&metadata_ref, &mut error) };
        assert!(!handle.is_null(), "{error:?}");
        unsafe { DbnMetadata_free(handle) };

        corrupt(&mut metadata_ref);
        assert!(unsafe { DbnV4Metadata_from_ref(&metadata_ref, &mut error) }.is_null());
        assert_eq!(error, expected);
    }
}
