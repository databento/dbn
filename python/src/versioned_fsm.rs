use std::{mem, sync::Arc};

use pyo3::{
    exceptions::{PyRuntimeError, PyValueError},
    prelude::*,
    IntoPyObjectExt,
};

use dbn::{
    decode::dbn::{
        dbn_version_of,
        fsm::{DbnFsm, ProcessResult},
    },
    python::{
        to_py_err,
        v4::{group_to_py, record_to_py, StreamCtx},
    },
    rtype_dispatch,
    v4::{
        self,
        framing::{is_framing_rtype, RecordGroupHeaderMsg},
    },
    HasRType, RecordHeader, VersionUpgradePolicy,
};

/// A decoding state machine for decoding both v1-3 records and v4 records
pub enum VersionedFsm {
    Pending {
        buffer: Vec<u8>,
        upgrade_policy: VersionUpgradePolicy,
    },
    // versions 1 through 3
    V3(DbnFsm),
    V4 {
        fsm: DbnFsm<v4::RecordHeader>,
        stream: Option<Arc<StreamCtx>>,
    },
}

impl VersionedFsm {
    pub fn new(
        has_metadata: bool,
        ts_out: bool,
        input_version: Option<u8>,
        upgrade_policy: VersionUpgradePolicy,
    ) -> PyResult<Self> {
        match upgrade_policy {
            VersionUpgradePolicy::UpgradeToV4 | VersionUpgradePolicy::ExpectV4 => {
                Self::new_v4(has_metadata, ts_out, input_version, upgrade_policy)
            }
            _ if has_metadata => Ok(Self::Pending {
                buffer: Vec::new(),
                upgrade_policy,
            }),
            VersionUpgradePolicy::AsIs if input_version == Some(v4::DBN_VERSION) => {
                Self::new_v4(has_metadata, ts_out, input_version, upgrade_policy)
            }
            _ => Self::new_v3(has_metadata, ts_out, input_version, upgrade_policy),
        }
    }

    fn new_v3(
        has_metadata: bool,
        ts_out: bool,
        input_version: Option<u8>,
        upgrade_policy: VersionUpgradePolicy,
    ) -> PyResult<Self> {
        let fsm = DbnFsm::builder()
            .ts_out(ts_out)
            .input_dbn_version(input_version)
            .map_err(to_py_err)?
            .upgrade_policy(upgrade_policy)
            .skip_metadata(!has_metadata)
            .compat_size(if upgrade_policy == VersionUpgradePolicy::AsIs {
                0
            } else {
                DbnFsm::DEFAULT_BUF_SIZE
            })
            .build()
            .map_err(to_py_err)?;
        Ok(Self::V3(fsm))
    }

    fn new_v4(
        has_metadata: bool,
        ts_out: bool,
        input_version: Option<u8>,
        upgrade_policy: VersionUpgradePolicy,
    ) -> PyResult<Self> {
        // Without metadata, `decode_v4` builds the upgraded stream at the first record
        if !has_metadata && !input_version.is_some_and(|v| v < v4::DBN_VERSION) {
            return Err(PyValueError::new_err(
                "decoding DBN version 4 records requires metadata for their stream layout. \
                 Without metadata, only version 1 to 3 records with an `input_version` can \
                 be upgraded to version 4",
            ));
        }
        let fsm = DbnFsm::builder()
            .header::<v4::RecordHeader>()
            .ts_out(ts_out)
            .input_dbn_version(input_version)
            .map_err(to_py_err)?
            .upgrade_policy(upgrade_policy)
            .skip_metadata(!has_metadata)
            .skip_framing_records(false)
            .build()
            .map_err(to_py_err)?;
        Ok(Self::V4 { fsm, stream: None })
    }

    pub fn write_all(&mut self, bytes: &[u8]) -> PyResult<()> {
        match self {
            Self::Pending {
                buffer,
                upgrade_policy,
            } => {
                buffer.extend_from_slice(bytes);
                // The version follows the three-byte prefix
                if buffer.len() < 4 {
                    return Ok(());
                }
                let buffer = mem::take(buffer);
                let upgrade_policy = *upgrade_policy;
                *self = match (dbn_version_of(&buffer), upgrade_policy) {
                    (Some(v4::DBN_VERSION), VersionUpgradePolicy::AsIs) => {
                        Self::new_v4(true, false, None, upgrade_policy)?
                    }
                    (Some(v4::DBN_VERSION), _) => {
                        return Err(to_py_err(
                            "decoding DBN version 4 requires \
                             `upgrade_policy=VersionUpgradePolicy.UPGRADE_TO_V4` or \
                             `VersionUpgradePolicy.EXPECT_V4`",
                        ));
                    }
                    // The version 1 to 3 decoder rejects input that isn't DBN
                    _ => Self::new_v3(true, false, None, upgrade_policy)?,
                };
                self.write_all(&buffer)?;
            }
            Self::V3(fsm) => fsm.write_all(bytes),
            Self::V4 { fsm, .. } => fsm.write_all(bytes),
        }
        Ok(())
    }

    pub fn data(&self) -> &[u8] {
        match self {
            Self::Pending { buffer, .. } => buffer,
            Self::V3(fsm) => fsm.data(),
            Self::V4 { fsm, .. } => fsm.data(),
        }
    }

    pub fn decode(&mut self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        match self {
            Self::Pending { .. } => Ok(Vec::new()),
            Self::V3(fsm) => decode_v3(py, fsm),
            Self::V4 { fsm, stream } => decode_v4(py, fsm, stream),
        }
    }
}

fn decode_v3(py: Python<'_>, fsm: &mut DbnFsm) -> PyResult<Vec<Py<PyAny>>> {
    let mut ts_out = fsm.ts_out();
    let capacity = fsm.data().len() / mem::size_of::<RecordHeader>();
    let mut py_recs = Vec::with_capacity(capacity);
    loop {
        match fsm.process() {
            ProcessResult::ReadMore(_) => return Ok(py_recs),
            ProcessResult::Metadata(metadata) => {
                ts_out = fsm.ts_out();
                py_recs.push(metadata.into_py_any(py)?)
            }
            ProcessResult::Record(_) => {
                // Bug in clippy generates an error here. trivial_copy feature isn't enabled,
                // but clippy thinks these records are `Copy`
                fn push_rec<'py, R>(rec: &R, py: Python<'py>, py_recs: &mut Vec<Py<PyAny>>)
                where
                    R: Clone + HasRType + IntoPyObject<'py>,
                {
                    py_recs.push(rec.clone().into_py_any(py).unwrap());
                }

                let rec = fsm
                    .last_record()
                    .ok_or_else(|| PyRuntimeError::new_err("Error while decoding DBN stream"))?;

                // SAFETY: It's safe to cast to `WithTsOut` because we're passing in the
                // `ts_out` from the metadata header.
                rtype_dispatch!(rec, ts_out: ts_out, push_rec(py, &mut py_recs))
                    .map_err(PyErr::from)?;
            }
            ProcessResult::Err(error) => return Err(PyErr::from(error)),
        }
    }
}

fn decode_v4(
    py: Python<'_>,
    fsm: &mut DbnFsm<v4::RecordHeader>,
    stream: &mut Option<Arc<StreamCtx>>,
) -> PyResult<Vec<Py<PyAny>>> {
    let capacity = fsm.data().len() / mem::size_of::<v4::RecordHeader>();
    let mut py_recs = Vec::with_capacity(capacity);
    loop {
        match fsm.process() {
            ProcessResult::ReadMore(_) => return Ok(py_recs),
            ProcessResult::Metadata(metadata) => {
                *stream = Some(Arc::new(StreamCtx::new(py, metadata.clone())?));
                py_recs.push(metadata.into_py_any(py)?);
            }
            ProcessResult::Record(_) => {
                let rec = fsm
                    .last_record()
                    .ok_or_else(|| PyRuntimeError::new_err("Error while decoding DBN stream"))?;
                let rtype = rec.header().rtype;
                let py_rec = if rtype == RecordGroupHeaderMsg::RTYPE {
                    group_to_py(py, rec)?
                } else if is_framing_rtype(rtype) {
                    // Like Rust, skip framing records this version doesn't know
                    continue;
                } else {
                    // Only a stream without metadata has records before it
                    let stream = match stream {
                        Some(stream) => stream,
                        None => stream.insert(Arc::new(StreamCtx::upgraded(py, fsm.ts_out())?)),
                    };
                    record_to_py(py, rec, stream)?
                };
                py_recs.push(py_rec.unbind());
            }
            ProcessResult::Err(error) => return Err(PyErr::from(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{ffi::c_char, path::PathBuf};

    use dbn::{
        decode::{
            dbn::{fsm::DbnFsm, v4::Decoder},
            DynReader,
        },
        encode::{dbn::v4::Encoder, dbn::Encoder as V3Encoder, EncodeRecord},
        layout::{RecordLayout, StreamLayout, StreamLayoutBuilder},
        v4::{
            fields::{self, Field},
            types::Decimal,
            MboMsg, TradeMsg,
        },
        Action, Dataset, FlagSet, Metadata, RecordHeaderMut, RecordMut, SType, Schema, Side,
        SymbolInterval, WithTsOut, SYMBOL_CSTR_LEN,
    };
    use pyo3::{
        ffi::c_str,
        types::{PyBytes, PyDict},
    };
    use rstest::*;

    use super::*;
    use crate::tests::{python, TEST_DATA_PATH};

    const TS_EVENT: u64 = 1_609_160_400_000_000_000;
    const TS_RECV: u64 = TS_EVENT + 1_500;
    const TS_OUT: u64 = TS_RECV + 12_000;
    const PRICE: i64 = 4_215_500_000_000;
    const RTYPE_CUSTOM: u16 = 0x01A0;
    const RTYPE_UNDECLARED: u16 = 0x01B0;
    const FUTURE_FIELD: u16 = 0x7000;

    fn v4_trade() -> TradeMsg {
        TradeMsg {
            hd: v4::RecordHeader::new::<TradeMsg>(v4::rtype::MBP_0, 1, 42_000, TS_EVENT),
            price: PRICE,
            size: 7,
            action: Action::Trade as c_char,
            side: Side::Bid as c_char,
            flags: FlagSet::empty(),
            _reserved: 0,
            ts_recv: TS_RECV,
            ts_in_delta: 1_200,
            sequence: 88,
        }
    }

    // Sets the header length to the layout's record size and writes `values` at the
    // offsets the layout declares
    fn write_record(rec: &mut v4::RecordBuf, layout: &RecordLayout, values: &[(u16, &[u8])]) {
        // SAFETY: `v4::RecordBuf` holds the largest record a layout can describe
        unsafe {
            rec.header_mut()
                .set_record_size(usize::from(layout.record_size()))
        };
        let raw = rec.raw_buf_mut();
        for &(field_id, value) in values {
            let def = layout
                .field_defs
                .iter()
                .find(|f| f.field_id == field_id)
                .unwrap();
            raw[usize::from(def.offset)..][..value.len()].copy_from_slice(value);
        }
    }

    fn extension_layout() -> StreamLayout {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_CSTR_LEN as u16);
        let mut trades = sb.layout_of::<TradeMsg>(v4::rtype::MBP_0);
        trades.finish_base();
        trades.field(fields::TRADE_CONDITION, "trade_condition");
        trades.field(fields::TS_OUT, "ts_out");
        trades.finish();
        let mut custom = sb.record(RTYPE_CUSTOM, Schema::Trades as u16, "CustomMsg");
        custom
            .field(fields::PRICE, "price")
            // The registry's `size` is a `u32`
            .field(Field::<Decimal>::new(fields::SIZE.id()), "size")
            .field(Field::<u32>::new(FUTURE_FIELD), "future_field")
            .finish_base();
        custom.field(fields::TS_OUT, "ts_out");
        custom.finish();
        sb.build().unwrap()
    }

    /// A version 4 trades stream whose trades carry `trade_condition` and `ts_out`
    /// extension fields, followed by a record group and a record of an rtype with no
    /// compiled struct.
    fn extension_stream() -> Vec<u8> {
        let layout = extension_layout();
        let ts_out = TS_OUT.to_le_bytes();
        let mut trade = v4::RecordBuf::from(v4_trade());
        write_record(
            &mut trade,
            layout.record_layout(v4::rtype::MBP_0).unwrap(),
            &[
                (fields::TRADE_CONDITION.id(), b"@"),
                (fields::TS_OUT.id(), &ts_out),
            ],
        );
        let mut custom = v4::RecordBuf::from(TradeMsg {
            hd: v4::RecordHeader::new::<TradeMsg>(RTYPE_CUSTOM, 1, 42_000, TS_EVENT),
            ..Default::default()
        });
        custom.raw_buf_mut()[size_of::<v4::RecordHeader>()..].fill(0);
        write_record(
            &mut custom,
            layout.record_layout(RTYPE_CUSTOM).unwrap(),
            &[
                (fields::PRICE.id(), &PRICE.to_le_bytes()),
                (fields::SIZE.id(), &2_500_000_000_i64.to_le_bytes()),
                (FUTURE_FIELD, &77_u32.to_le_bytes()),
                (fields::TS_OUT.id(), &ts_out),
            ],
        );
        let metadata = Metadata::builder()
            .version(v4::DBN_VERSION)
            .dataset(Dataset::OpraPillar)
            .schema(Some(Schema::Trades))
            .start(TS_EVENT)
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .ts_out(true)
            .layout(layout)
            .build();
        let mut encoded = Vec::new();
        let mut encoder = Encoder::new(&mut encoded, &metadata).unwrap();
        encoder.encode_ref(trade.as_rec_ref()).unwrap();
        encoder
            .encode_record_group_header(
                TS_EVENT + 1,
                &[SymbolInterval {
                    start_ts: TS_EVENT + 1,
                    end_ts: TS_EVENT + 2,
                    instrument_id: 42_000,
                    stype_in_symbol: "SPY".to_owned(),
                    stype_out_symbol: "42000".to_owned(),
                }],
            )
            .unwrap();
        encoder.encode_ref(custom.as_rec_ref()).unwrap();
        encoded
    }

    fn run(py: Python<'_>, globals: &Bound<'_, PyDict>, code: &std::ffi::CStr) {
        py.run(code, Some(globals), None)
            .inspect_err(|e| e.display(py))
            .unwrap();
    }

    fn v4_fixtures() -> Vec<PathBuf> {
        let mut paths: Vec<_> = std::fs::read_dir(TEST_DATA_PATH)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_str().unwrap().ends_with(".v4.dbn.zst"))
            .collect();
        paths.sort();
        paths
    }

    fn rust_record_count(path: &PathBuf) -> usize {
        let fsm = DbnFsm::builder()
            .header::<v4::RecordHeader>()
            .build()
            .unwrap();
        let mut decoder = Decoder::with_fsm(DynReader::from_file(path).unwrap(), fsm).unwrap();
        let mut count = 0;
        while decoder.decode_ref().unwrap().is_some() {
            count += 1;
        }
        count
    }

    #[rstest]
    fn test_decodes_every_v4_fixture(_python: ()) {
        let fixtures = v4_fixtures();
        assert_eq!(fixtures.len(), 19);
        Python::attach(|py| {
            let globals = PyDict::new(py);
            for path in fixtures {
                globals.set_item("path", path.to_str().unwrap()).unwrap();
                globals
                    .set_item("expected_count", rust_record_count(&path))
                    .unwrap();
                run(
                    py,
                    &globals,
                    c_str!(
                        r#"from _lib import Compression, DBNDecoder, Metadata, RecordV4, VersionUpgradePolicy

decoder = DBNDecoder(compression=Compression.ZSTD, upgrade_policy=VersionUpgradePolicy.EXPECT_V4)
with open(path, "rb") as fin:
    decoder.write(fin.read())
metadata, *records = decoder.decode()
assert decoder.buffer() == b""
assert isinstance(metadata, Metadata)
assert metadata.version == 4
assert len(records) == expected_count, path
header = {"ts_event", "rtype", "publisher_id", "instrument_id"}
classes = {
    "mbo": "MBOMsg",
    "trades": "TradeMsg",
    "mbp-1": "MBP1Msg",
    "tbbo": "MBP1Msg",
    "mbp-10": "MBP10Msg",
    "bbo-1s": "BBOMsg",
    "bbo-1m": "BBOMsg",
    "cmbp-1": "CMBP1Msg",
    "cbbo-1s": "CBBOMsg",
    "ohlcv-1s": "OHLCVMsg",
    "ohlcv-1m": "OHLCVMsg",
    "ohlcv-1h": "OHLCVMsg",
    "ohlcv-1d": "OHLCVMsg",
    "definition": "InstrumentDefMsg",
    "imbalance": "ImbalanceMsg",
    "statistics": "StatMsg",
    "status": "StatusMsg",
}
class_name = classes[path.split(".")[-4]]
for rec in records:
    assert isinstance(rec, RecordV4)
    assert type(rec).__module__ == "databento_dbn.v4", path
    assert type(rec).__name__ == class_name, path
    assert repr(rec).startswith(class_name + "("), path
    as_dict = rec.to_dict()
    pretty = rec.to_dict(pretty=True)
    assert header <= set(as_dict)
    for name in as_dict.keys() - header:
        value = getattr(rec, name)
        assert name in dir(rec), name
        assert (value is None) == (as_dict[name] is None), name
        # Enums read as variants through attributes but raw through `to_dict`
        if type(value) in (int, float, str):
            assert value == as_dict[name] or value != value, name
        if hasattr(rec, "pretty_" + name):
            pretty_value = getattr(rec, "pretty_" + name)
            assert pretty_value == pretty[name] or pretty_value != pretty_value, name
    if class_name == "StatusMsg":
        # Only the base class names the field for its registry entry
        assert rec.status_action is None and "status_action" not in dir(rec)
"#
                    ),
                );
            }
        });
    }

    #[rstest]
    #[case::mbp_1("mbp-1", 1)]
    #[case::mbp_10("mbp-10", 10)]
    #[case::cbbo_1s("cbbo-1s", 1)]
    fn test_level_attributes_match_v3(_python: (), #[case] schema: &str, #[case] depth: usize) {
        Python::attach(|py| {
            let globals = PyDict::new(py);
            for version in [3, 4] {
                globals
                    .set_item(
                        format!("v{version}_path"),
                        format!("{TEST_DATA_PATH}/test_data.{schema}.v{version}.dbn.zst"),
                    )
                    .unwrap();
            }
            globals.set_item("depth", depth).unwrap();
            run(
                py,
                &globals,
                c_str!(
                    r#"from _lib import Compression, DBNDecoder, VersionUpgradePolicy

def decode(path, upgrade_policy):
    decoder = DBNDecoder(compression=Compression.ZSTD, upgrade_policy=upgrade_policy)
    with open(path, "rb") as fin:
        decoder.write(fin.read())
    return decoder.decode()[1:]

v3_records = decode(v3_path, VersionUpgradePolicy.AS_IS)
v4_records = decode(v4_path, VersionUpgradePolicy.EXPECT_V4)
assert len(v3_records) == len(v4_records) > 0
names = [name for name in dir(v3_records[0]) if name.endswith("_00")]
assert "bid_px_00" in names and "pretty_bid_px_00" in names
for v3, v4 in zip(v3_records, v4_records):
    for level in range(depth):
        for name in names:
            name = name[:-2] + f"{level:02}"
            assert getattr(v4, name) == getattr(v3, name), name
            assert name in dir(v4), name
    assert not hasattr(v4, f"bid_px_{depth:02}")
"#
                ),
            );
        });
    }

    #[rstest]
    fn test_access_rules(_python: ()) {
        Python::attach(|py| {
            let globals = PyDict::new(py);
            globals
                .set_item("data", PyBytes::new(py, &extension_stream()))
                .unwrap();
            globals.set_item("ts_out", TS_OUT).unwrap();
            globals.set_item("price", PRICE).unwrap();
            run(
                py,
                &globals,
                c_str!(
                    r#"from _lib import DBNDecoder, RecordGroupHeader, RecordV4, RType, Side, TradeMsgV4, VersionUpgradePolicy

decoder = DBNDecoder(upgrade_policy=VersionUpgradePolicy.EXPECT_V4)
decoder.write(data)
metadata, trade, group, custom = decoder.decode()

assert isinstance(group, RecordGroupHeader)
assert group.intervals[0]["stype_out_symbol"] == "42000"
assert bytes(group)[2:4] == b"\xfe\x00"

assert type(trade) is TradeMsgV4
assert type(trade).__module__ == "databento_dbn.v4" and type(trade).__name__ == "TradeMsg"
assert isinstance(trade, RecordV4)
assert trade.rtype == RType.MBP_0
assert trade.instrument_id == 42_000
assert trade.price == price
assert trade.pretty_price == 4215.5
assert trade.side == Side.BID
assert trade.trade_condition == "@"
assert trade.ts_out == ts_out

assert trade.ts_index == trade.ts_recv
assert trade.record_size() == 72
try:
    trade.length
    assert False
except AttributeError:
    pass

# A registry field the stream doesn't declare
assert trade.strike_price is None
assert trade.pretty_strike_price is None

# Not a registry field
try:
    trade.sale_conditon
    assert False
except AttributeError:
    pass

names = dir(trade)
assert "trade_condition" in names and "pretty_ts_out" in names and "price" in names
assert "strike_price" not in names and "pretty_strike_price" not in names
assert "to_dict" in names

assert repr(trade).startswith("TradeMsg(ts_recv="), repr(trade)
assert repr(trade).endswith(", trade_condition='@', ts_out=" + str(ts_out) + ")"), repr(trade)
assert len(bytes(trade)) == 56 + 8 + 8
# One object header and `Arc`, then the record
assert trade.__sizeof__() == object().__sizeof__() + 8 + 56 + 8 + 8

# Only decoding creates records
try:
    RecordV4()
    assert False
except TypeError:
    pass
import copy, pickle
class Subclass(RecordV4):
    pass
for make in [
    lambda: Subclass(),
    lambda: object.__new__(Subclass),
    lambda: Subclass.__new__(Subclass),
    lambda: RecordV4.__new__(Subclass),
    lambda: type(trade)(),
    lambda: object.__new__(type(trade)),
    lambda: copy.copy(trade),
    lambda: pickle.loads(pickle.dumps(trade)),
]:
    try:
        make()
        assert False
    except TypeError:
        pass
try:
    trade.price = 1
    assert False
except AttributeError:
    pass

as_dict = trade.to_dict()
assert list(as_dict)[:5] == ["ts_recv", "ts_event", "rtype", "publisher_id", "instrument_id"]
assert list(as_dict)[-2:] == ["trade_condition", "ts_out"]
assert as_dict["trade_condition"] == "@" and as_dict["ts_out"] == ts_out

# An rtype with no compiled struct
assert type(custom) is RecordV4
assert custom.rtype == 0x01A0
assert custom.price == price
# A field newer than the registry reads through `to_dict`
assert custom.to_dict()["future_field"] == 77
assert "future_field=77" in repr(custom), repr(custom)

# The stream declares `size` with a different type than the registry's
try:
    custom.size
    assert False
except TypeError:
    pass

# Equality and hashing go by the bytes
decoder = DBNDecoder(upgrade_policy=VersionUpgradePolicy.EXPECT_V4)
decoder.write(data)
copy = decoder.decode()[1]
assert copy == trade and hash(copy) == hash(trade)
assert copy != custom
"#
                ),
            );
        });
    }

    #[rstest]
    fn test_dir_without_extension_fields(_python: ()) {
        Python::attach(|py| {
            let globals = PyDict::new(py);
            globals
                .set_item(
                    "path",
                    format!("{TEST_DATA_PATH}/test_data.trades.v4.dbn.zst"),
                )
                .unwrap();
            run(
                py,
                &globals,
                c_str!(
                    r#"from _lib import Compression, DBNDecoder, VersionUpgradePolicy

decoder = DBNDecoder(compression=Compression.ZSTD, upgrade_policy=VersionUpgradePolicy.EXPECT_V4)
with open(path, "rb") as fin:
    decoder.write(fin.read())
trade = decoder.decode()[1]
names = dir(trade)
assert "price" in names and "ts_recv" in names
assert "trade_condition" not in names and "ts_out" not in names and "pretty_ts_out" not in names
assert trade.trade_condition is None and trade.ts_out is None
"#
                ),
            );
        });
    }

    #[rstest]
    fn test_undeclared_rtype_decodes(_python: ()) {
        let mut data = extension_stream();
        let mbo = MboMsg {
            hd: v4::RecordHeader::new::<MboMsg>(v4::rtype::MBO, 1, 7, TS_EVENT),
            price: PRICE,
            ..Default::default()
        };
        data.extend_from_slice(mbo.as_ref());
        let mut unknown = [0_u8; 32];
        unknown[0] = 8;
        unknown[2..4].copy_from_slice(&RTYPE_UNDECLARED.to_le_bytes());
        data.extend_from_slice(&unknown);
        Python::attach(|py| {
            let globals = PyDict::new(py);
            globals.set_item("data", PyBytes::new(py, &data)).unwrap();
            run(
                py,
                &globals,
                c_str!(
                    r#"from _lib import DBNDecoder, RecordV4, VersionUpgradePolicy

decoder = DBNDecoder(upgrade_policy=VersionUpgradePolicy.EXPECT_V4)
decoder.write(data)
mbo, unknown = decoder.decode()[-2:]
for rec in [mbo, unknown]:
    # Without its fields declared, even a compiled rtype isn't its subclass
    assert type(rec) is RecordV4
    assert rec.price is None
assert mbo.to_dict() == {"ts_event": mbo.ts_event, "rtype": 0xA0, "publisher_id": 1, "instrument_id": 7}
assert unknown.rtype == 0x01B0
# The header still reads for an rtype the layout doesn't declare
assert unknown.ts_event == 0 and mbo.instrument_id == 7
assert unknown.ts_index == 0 and unknown.record_size() == 32
"#
                ),
            );
        });
    }

    #[rstest]
    fn test_partial_compiled_fields_decode_as_record_v4(_python: ()) {
        let mut sb = StreamLayoutBuilder::new(1, SYMBOL_CSTR_LEN as u16);
        let mut trades = sb.record(v4::rtype::MBP_0, Schema::Trades as u16, "TradeMsg");
        trades
            .field(fields::PRICE, "price")
            .field(fields::SIZE, "size")
            .field(fields::ACTION, "action")
            .field(fields::SIDE, "side")
            .field(fields::FLAGS, "flags");
        trades.finish();
        let layout = sb.build().unwrap();
        let mut trade = v4::RecordBuf::from(v4_trade());
        write_record(
            &mut trade,
            layout.record_layout(v4::rtype::MBP_0).unwrap(),
            &[],
        );
        let metadata = Metadata::builder()
            .version(v4::DBN_VERSION)
            .dataset(Dataset::XnasItch)
            .schema(Some(Schema::Trades))
            .start(TS_EVENT)
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .layout(layout)
            .build();
        let mut data = Vec::new();
        Encoder::new(&mut data, &metadata)
            .unwrap()
            .encode_ref(trade.as_rec_ref())
            .unwrap();
        Python::attach(|py| {
            let globals = PyDict::new(py);
            globals.set_item("data", PyBytes::new(py, &data)).unwrap();
            globals.set_item("price", PRICE).unwrap();
            run(
                py,
                &globals,
                c_str!(
                    r#"from _lib import DBNDecoder, RecordV4, VersionUpgradePolicy

decoder = DBNDecoder(upgrade_policy=VersionUpgradePolicy.EXPECT_V4)
decoder.write(data)
_, trade = decoder.decode()
assert type(trade) is RecordV4
assert trade.price == price and trade.ts_recv is None
"#
                ),
            );
        });
    }

    #[rstest]
    fn test_record_size_mismatch_errors(_python: ()) {
        let mut data = extension_stream();
        // Missing the extension fields the layout declares
        data.extend_from_slice(v4_trade().as_ref());
        Python::attach(|py| {
            let globals = PyDict::new(py);
            globals.set_item("data", PyBytes::new(py, &data)).unwrap();
            run(
                py,
                &globals,
                c_str!(
                    r#"from _lib import DBNDecoder, DBNError, VersionUpgradePolicy

decoder = DBNDecoder(upgrade_policy=VersionUpgradePolicy.EXPECT_V4)
decoder.write(data)
try:
    decoder.decode()
    assert False
except DBNError as err:
    assert "layout declares 72" in str(err), str(err)
"#
                ),
            );
        });
    }

    fn v3_trades_with_ts_out() -> Vec<u8> {
        let metadata = Metadata::builder()
            .dataset(Dataset::XnasItch)
            .schema(Some(Schema::Trades))
            .start(TS_EVENT)
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .ts_out(true)
            .build();
        let trade = dbn::TradeMsg {
            price: PRICE,
            ..Default::default()
        };
        let mut encoded = Vec::new();
        V3Encoder::new(&mut encoded, &metadata)
            .unwrap()
            .encode_record(&WithTsOut::new(trade, TS_OUT))
            .unwrap();
        encoded
    }

    #[rstest]
    #[case::v3_as_is("test_data.mbo.v3.dbn.zst", "AS_IS", Ok(3))]
    #[case::v3_to_v3("test_data.mbo.v3.dbn.zst", "UPGRADE_TO_V3", Ok(3))]
    #[case::v3_to_v4("test_data.mbo.v3.dbn.zst", "UPGRADE_TO_V4", Ok(4))]
    #[case::v3_expect_v4("test_data.mbo.v3.dbn.zst", "EXPECT_V4", Err("ExpectV4"))]
    #[case::v4_as_is("test_data.trades.v4.dbn.zst", "AS_IS", Ok(4))]
    #[case::v4_to_v3("test_data.trades.v4.dbn.zst", "UPGRADE_TO_V3", Err("UpgradeToV3"))]
    #[case::v4_to_v4("test_data.trades.v4.dbn.zst", "UPGRADE_TO_V4", Ok(4))]
    #[case::v4_expect_v4("test_data.trades.v4.dbn.zst", "EXPECT_V4", Ok(4))]
    fn test_metadata_decode_compressed(
        _python: (),
        #[case] file_name: &str,
        #[case] policy: &str,
        #[case] exp: Result<u8, &str>,
    ) {
        Python::attach(|py| {
            let globals = PyDict::new(py);
            globals
                .set_item("path", format!("{TEST_DATA_PATH}/{file_name}"))
                .unwrap();
            globals.set_item("policy", policy).unwrap();
            run(
                py,
                &globals,
                c_str!(
                    r#"from _lib import DBNError, Metadata, VersionUpgradePolicy

with open(path, "rb") as fin:
    data = fin.read()
try:
    result = Metadata.decode(data, upgrade_policy=getattr(VersionUpgradePolicy, policy)).version
except DBNError as err:
    result = str(err)
"#
                ),
            );
            let result = globals.get_item("result").unwrap().unwrap();
            match exp {
                Ok(version) => assert_eq!(result.extract::<u8>().unwrap(), version),
                Err(msg) => {
                    let err = result.extract::<String>().unwrap();
                    assert!(err.contains(msg), "{err}");
                }
            }
        });
    }

    #[rstest]
    fn test_upgrade_policies(_python: ()) {
        let v3 = v3_trades_with_ts_out();
        let metadata_len = v3.len() - size_of::<WithTsOut<dbn::TradeMsg>>();
        Python::attach(|py| {
            let globals = PyDict::new(py);
            globals.set_item("v3", PyBytes::new(py, &v3)).unwrap();
            globals
                .set_item("v3_records", PyBytes::new(py, &v3[metadata_len..]))
                .unwrap();
            globals
                .set_item("v4", PyBytes::new(py, &extension_stream()))
                .unwrap();
            globals.set_item("ts_out", TS_OUT).unwrap();
            globals.set_item("price", PRICE).unwrap();
            run(
                py,
                &globals,
                c_str!(
                    r#"from _lib import DBNDecoder, DBNError, Metadata, RecordV4, TradeMsg, TradeMsgV4, VersionUpgradePolicy as Policy

def decode(data, **kwargs):
    decoder = DBNDecoder(**kwargs)
    decoder.write(data)
    return decoder.decode()

def decode_err(data, **kwargs):
    try:
        decode(data, **kwargs)
    except DBNError as err:
        return str(err)
    assert False

# The default stays version 3
metadata, trade = decode(v3)
assert metadata.version == 3 and type(trade) is TradeMsg
assert "UPGRADE_TO_V4" in decode_err(v4) and "EXPECT_V4" in decode_err(v4)
assert "UPGRADE_TO_V4" in decode_err(v4, upgrade_policy=Policy.UPGRADE_TO_V3)

metadata, trade = decode(v3, upgrade_policy=Policy.UPGRADE_TO_V4)
assert metadata.version == 4 and type(trade) is TradeMsgV4
assert trade.ts_out == ts_out and trade.price == price
assert type(decode(v4, upgrade_policy=Policy.UPGRADE_TO_V4)[1]) is TradeMsgV4

assert "ExpectV4" in decode_err(v3, upgrade_policy=Policy.EXPECT_V4)
assert type(decode(v4, upgrade_policy=Policy.EXPECT_V4)[1]) is TradeMsgV4

assert type(decode(v3, upgrade_policy=Policy.AS_IS)[1]) is TradeMsg
assert type(decode(v4, upgrade_policy=Policy.AS_IS)[1]) is TradeMsgV4
# The prelude arrives a byte at a time
decoder = DBNDecoder(upgrade_policy=Policy.AS_IS)
for i in range(len(v4)):
    decoder.write(v4[i:i + 1])
assert type(decoder.decode()[1]) is TradeMsgV4

# Without metadata, only fragments of earlier versions upgrade
[trade] = decode(v3_records, has_metadata=False, ts_out=True, input_version=3, upgrade_policy=Policy.UPGRADE_TO_V4)
assert trade.ts_out == ts_out and trade.price == price
for input_version in [None, 4]:
    try:
        DBNDecoder(has_metadata=False, input_version=input_version, upgrade_policy=Policy.UPGRADE_TO_V4)
        assert False
    except ValueError:
        pass

# Version 4 metadata round-trips
metadata = decode(v4, upgrade_policy=Policy.EXPECT_V4)[0]
assert Metadata.decode(bytes(metadata), upgrade_policy=Policy.AS_IS) == metadata
assert Metadata.decode(bytes(metadata), upgrade_policy=Policy.EXPECT_V4) == metadata
assert Metadata.decode(v3, upgrade_policy=Policy.UPGRADE_TO_V4).version == 4
"#
                ),
            );
        });
    }
}
