use pyo3::{prelude::*, types::PyType, IntoPyObjectExt, PyTypeInfo};

use super::{field::FieldInfo, record::PyRecordV4};
use crate::{
    pretty::px_to_f64,
    v4::{self, fields, rtype},
};

/// The registry fields Python reads by name.
pub(super) static FIELD_INFOS: &[FieldInfo] = &[
    FieldInfo::decimal("price", fields::PRICE),
    FieldInfo::new("size", fields::SIZE),
    FieldInfo::new("action", fields::ACTION),
    FieldInfo::new("side", fields::SIDE),
    FieldInfo::new("flags", fields::FLAGS),
    FieldInfo::new("depth", fields::DEPTH),
    FieldInfo::timestamp("ts_recv", fields::TS_RECV),
    FieldInfo::new("ts_in_delta", fields::TS_IN_DELTA),
    FieldInfo::new("sequence", fields::SEQUENCE),
    FieldInfo::new("order_id", fields::ORDER_ID),
    FieldInfo::new("trade_condition", fields::TRADE_CONDITION),
    FieldInfo::new("channel_id", fields::CHANNEL_ID),
    FieldInfo::decimal("bid_px", fields::BID_PX),
    FieldInfo::decimal("ask_px", fields::ASK_PX),
    FieldInfo::new("bid_sz", fields::BID_SZ),
    FieldInfo::new("ask_sz", fields::ASK_SZ),
    FieldInfo::new("bid_ct", fields::BID_CT),
    FieldInfo::new("ask_ct", fields::ASK_CT),
    FieldInfo::new("bid_pb", fields::BID_PB),
    FieldInfo::new("ask_pb", fields::ASK_PB),
    FieldInfo::decimal("open", fields::OPEN),
    FieldInfo::decimal("high", fields::HIGH),
    FieldInfo::decimal("low", fields::LOW),
    FieldInfo::decimal("close", fields::CLOSE),
    FieldInfo::new("volume", fields::VOLUME),
    FieldInfo::new("status_action", fields::STATUS_ACTION),
    FieldInfo::new("reason", fields::REASON),
    FieldInfo::new("trading_event", fields::TRADING_EVENT),
    FieldInfo::new("is_trading", fields::IS_TRADING),
    FieldInfo::new("is_quoting", fields::IS_QUOTING),
    FieldInfo::new("is_short_sell_restricted", fields::IS_SHORT_SELL_RESTRICTED),
    FieldInfo::new("raw_symbol", fields::RAW_SYMBOL),
    FieldInfo::decimal("min_price_increment", fields::MIN_PRICE_INCREMENT),
    FieldInfo::decimal("display_factor", fields::DISPLAY_FACTOR),
    FieldInfo::new("raw_instrument_id", fields::RAW_INSTRUMENT_ID),
    FieldInfo::new("min_lot_size_round_lot", fields::MIN_LOT_SIZE_ROUND_LOT),
    FieldInfo::new("security_update_action", fields::SECURITY_UPDATE_ACTION),
    FieldInfo::new("instrument_class", fields::INSTRUMENT_CLASS),
    FieldInfo::new("match_algorithm", fields::MATCH_ALGORITHM),
    FieldInfo::decimal("ref_price", fields::REF_PRICE),
    FieldInfo::decimal("auct_interest_clr_price", fields::AUCT_INTEREST_CLR_PRICE),
    FieldInfo::decimal("cont_book_clr_price", fields::CONT_BOOK_CLR_PRICE),
    FieldInfo::new("total_imbalance_qty", fields::TOTAL_IMBALANCE_QTY),
    FieldInfo::new("paired_qty", fields::PAIRED_QTY),
    FieldInfo::new("auction_type", fields::AUCTION_TYPE),
    FieldInfo::timestamp("ts_ref", fields::TS_REF),
    FieldInfo::new("quantity", fields::QUANTITY),
    FieldInfo::new("stat_type", fields::STAT_TYPE),
    FieldInfo::new("update_action", fields::UPDATE_ACTION),
    FieldInfo::new("stat_flags", fields::STAT_FLAGS),
    FieldInfo::new("subscription_id", fields::SUBSCRIPTION_ID),
    FieldInfo::new("schema", fields::SCHEMA),
    FieldInfo::new("err", fields::ERR),
    FieldInfo::new("error_code", fields::ERROR_CODE),
    FieldInfo::new("is_last", fields::IS_LAST),
    FieldInfo::new("msg", fields::MSG),
    FieldInfo::new("system_code", fields::SYSTEM_CODE),
    FieldInfo::new("stype_in", fields::STYPE_IN),
    FieldInfo::new("stype_out", fields::STYPE_OUT),
    FieldInfo::new("stype_in_symbol", fields::STYPE_IN_SYMBOL),
    FieldInfo::new("stype_out_symbol", fields::STYPE_OUT_SYMBOL),
    FieldInfo::timestamp("start_ts", fields::START_TS),
    FieldInfo::timestamp("end_ts", fields::END_TS),
    FieldInfo::timestamp("ts_out", fields::TS_OUT),
    FieldInfo::timestamp("expiration", fields::EXPIRATION),
    FieldInfo::timestamp("activation", fields::ACTIVATION),
    FieldInfo::decimal("high_limit_price", fields::HIGH_LIMIT_PRICE),
    FieldInfo::decimal("low_limit_price", fields::LOW_LIMIT_PRICE),
    FieldInfo::decimal("max_price_variation", fields::MAX_PRICE_VARIATION),
    FieldInfo::decimal("unit_of_measure_qty", fields::UNIT_OF_MEASURE_QTY),
    FieldInfo::decimal(
        "min_price_increment_amount",
        fields::MIN_PRICE_INCREMENT_AMOUNT,
    ),
    FieldInfo::decimal("price_ratio", fields::PRICE_RATIO),
    FieldInfo::decimal("strike_price", fields::STRIKE_PRICE),
    FieldInfo::decimal("leg_price", fields::LEG_PRICE),
    FieldInfo::decimal("leg_delta", fields::LEG_DELTA),
    FieldInfo::new("inst_attrib_value", fields::INST_ATTRIB_VALUE),
    FieldInfo::new("underlying_id", fields::UNDERLYING_ID),
    FieldInfo::new("market_depth_implied", fields::MARKET_DEPTH_IMPLIED),
    FieldInfo::new("market_depth", fields::MARKET_DEPTH),
    FieldInfo::new("market_segment_id", fields::MARKET_SEGMENT_ID),
    FieldInfo::new("max_trade_vol", fields::MAX_TRADE_VOL),
    FieldInfo::new("min_lot_size", fields::MIN_LOT_SIZE),
    FieldInfo::new("min_lot_size_block", fields::MIN_LOT_SIZE_BLOCK),
    FieldInfo::new("min_trade_vol", fields::MIN_TRADE_VOL),
    FieldInfo::new("contract_multiplier", fields::CONTRACT_MULTIPLIER),
    FieldInfo::new("decay_quantity", fields::DECAY_QUANTITY),
    FieldInfo::new("original_contract_size", fields::ORIGINAL_CONTRACT_SIZE),
    FieldInfo::new("leg_instrument_id", fields::LEG_INSTRUMENT_ID),
    FieldInfo::new(
        "leg_ratio_price_numerator",
        fields::LEG_RATIO_PRICE_NUMERATOR,
    ),
    FieldInfo::new(
        "leg_ratio_price_denominator",
        fields::LEG_RATIO_PRICE_DENOMINATOR,
    ),
    FieldInfo::new("leg_ratio_qty_numerator", fields::LEG_RATIO_QTY_NUMERATOR),
    FieldInfo::new(
        "leg_ratio_qty_denominator",
        fields::LEG_RATIO_QTY_DENOMINATOR,
    ),
    FieldInfo::new("leg_underlying_id", fields::LEG_UNDERLYING_ID),
    FieldInfo::new("appl_id", fields::APPL_ID),
    FieldInfo::new("maturity_year", fields::MATURITY_YEAR),
    FieldInfo::new("decay_start_date", fields::DECAY_START_DATE),
    FieldInfo::new("leg_count", fields::LEG_COUNT),
    FieldInfo::new("leg_index", fields::LEG_INDEX),
    FieldInfo::new("currency", fields::CURRENCY),
    FieldInfo::new("settl_currency", fields::SETTL_CURRENCY),
    FieldInfo::new("secsubtype", fields::SECSUBTYPE),
    FieldInfo::new("group", fields::GROUP),
    FieldInfo::new("exchange", fields::EXCHANGE),
    FieldInfo::new("asset", fields::ASSET),
    FieldInfo::new("cfi", fields::CFI),
    FieldInfo::new("security_type", fields::SECURITY_TYPE),
    FieldInfo::new("unit_of_measure", fields::UNIT_OF_MEASURE),
    FieldInfo::new("underlying", fields::UNDERLYING),
    FieldInfo::new("strike_price_currency", fields::STRIKE_PRICE_CURRENCY),
    FieldInfo::new("leg_raw_symbol", fields::LEG_RAW_SYMBOL),
    FieldInfo::new("main_fraction", fields::MAIN_FRACTION),
    FieldInfo::new("price_display_format", fields::PRICE_DISPLAY_FORMAT),
    FieldInfo::new("sub_fraction", fields::SUB_FRACTION),
    FieldInfo::new("underlying_product", fields::UNDERLYING_PRODUCT),
    FieldInfo::new("maturity_month", fields::MATURITY_MONTH),
    FieldInfo::new("maturity_day", fields::MATURITY_DAY),
    FieldInfo::new("maturity_week", fields::MATURITY_WEEK),
    FieldInfo::new("user_defined_instrument", fields::USER_DEFINED_INSTRUMENT),
    FieldInfo::new("contract_multiplier_unit", fields::CONTRACT_MULTIPLIER_UNIT),
    FieldInfo::new("flow_schedule_type", fields::FLOW_SCHEDULE_TYPE),
    FieldInfo::new("tick_rule", fields::TICK_RULE),
    FieldInfo::new("leg_instrument_class", fields::LEG_INSTRUMENT_CLASS),
    FieldInfo::new("leg_side", fields::LEG_SIDE),
    FieldInfo::decimal("trading_reference_price", fields::TRADING_REFERENCE_PRICE),
    FieldInfo::new("trading_reference_date", fields::TRADING_REFERENCE_DATE),
    FieldInfo::new(
        "md_security_trading_status",
        fields::MD_SECURITY_TRADING_STATUS,
    ),
    FieldInfo::new("settl_price_type", fields::SETTL_PRICE_TYPE),
    FieldInfo::timestamp("auction_time", fields::AUCTION_TIME),
    FieldInfo::decimal("ssr_filling_price", fields::SSR_FILLING_PRICE),
    FieldInfo::decimal("ind_match_price", fields::IND_MATCH_PRICE),
    FieldInfo::decimal("upper_collar", fields::UPPER_COLLAR),
    FieldInfo::decimal("lower_collar", fields::LOWER_COLLAR),
    FieldInfo::new("market_imbalance_qty", fields::MARKET_IMBALANCE_QTY),
    FieldInfo::new("unpaired_qty", fields::UNPAIRED_QTY),
    FieldInfo::new("auction_status", fields::AUCTION_STATUS),
    FieldInfo::new("freeze_status", fields::FREEZE_STATUS),
    FieldInfo::new("num_extensions", fields::NUM_EXTENSIONS),
    FieldInfo::new("unpaired_side", fields::UNPAIRED_SIDE),
    FieldInfo::new("significant_imbalance", fields::SIGNIFICANT_IMBALANCE),
    FieldInfo::new("trade_id", fields::TRADE_ID),
    FieldInfo::date("ref_date", fields::REF_DATE),
];

#[pyclass(
    module = "databento_dbn.v4",
    name = "MBOMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyMboMsg;

#[pymethods]
impl PyMboMsg {}

#[pyclass(
    module = "databento_dbn.v4",
    name = "TradeMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyTradeMsg;

#[pymethods]
impl PyTradeMsg {}

#[pyclass(
    module = "databento_dbn.v4",
    name = "MBP1Msg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyMbp1Msg;

#[pymethods]
impl PyMbp1Msg {
    #[getter]
    fn get_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp1Msg>(slf.as_super())?.levels[0].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp1Msg>(slf.as_super())?.levels[0].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp1Msg>(slf.as_super())?.levels[0].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp1Msg>(slf.as_super())?.levels[0].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp1Msg>(slf.as_super())?.levels[0].bid_sz)
    }
    #[getter]
    fn get_ask_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp1Msg>(slf.as_super())?.levels[0].ask_sz)
    }
    #[getter]
    fn get_bid_ct_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp1Msg>(slf.as_super())?.levels[0].bid_ct)
    }
    #[getter]
    fn get_ask_ct_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp1Msg>(slf.as_super())?.levels[0].ask_ct)
    }
}

#[pyclass(
    module = "databento_dbn.v4",
    name = "MBP10Msg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyMbp10Msg;

#[pymethods]
impl PyMbp10Msg {
    #[getter]
    fn get_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[0].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[0].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[0].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[0].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[0].bid_sz)
    }
    #[getter]
    fn get_ask_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[0].ask_sz)
    }
    #[getter]
    fn get_bid_ct_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[0].bid_ct)
    }
    #[getter]
    fn get_ask_ct_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[0].ask_ct)
    }
    #[getter]
    fn get_bid_px_01(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[1].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_01(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[1].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_01(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[1].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_01(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[1].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_01(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[1].bid_sz)
    }
    #[getter]
    fn get_ask_sz_01(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[1].ask_sz)
    }
    #[getter]
    fn get_bid_ct_01(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[1].bid_ct)
    }
    #[getter]
    fn get_ask_ct_01(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[1].ask_ct)
    }
    #[getter]
    fn get_bid_px_02(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[2].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_02(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[2].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_02(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[2].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_02(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[2].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_02(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[2].bid_sz)
    }
    #[getter]
    fn get_ask_sz_02(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[2].ask_sz)
    }
    #[getter]
    fn get_bid_ct_02(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[2].bid_ct)
    }
    #[getter]
    fn get_ask_ct_02(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[2].ask_ct)
    }
    #[getter]
    fn get_bid_px_03(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[3].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_03(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[3].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_03(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[3].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_03(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[3].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_03(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[3].bid_sz)
    }
    #[getter]
    fn get_ask_sz_03(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[3].ask_sz)
    }
    #[getter]
    fn get_bid_ct_03(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[3].bid_ct)
    }
    #[getter]
    fn get_ask_ct_03(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[3].ask_ct)
    }
    #[getter]
    fn get_bid_px_04(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[4].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_04(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[4].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_04(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[4].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_04(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[4].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_04(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[4].bid_sz)
    }
    #[getter]
    fn get_ask_sz_04(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[4].ask_sz)
    }
    #[getter]
    fn get_bid_ct_04(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[4].bid_ct)
    }
    #[getter]
    fn get_ask_ct_04(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[4].ask_ct)
    }
    #[getter]
    fn get_bid_px_05(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[5].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_05(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[5].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_05(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[5].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_05(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[5].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_05(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[5].bid_sz)
    }
    #[getter]
    fn get_ask_sz_05(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[5].ask_sz)
    }
    #[getter]
    fn get_bid_ct_05(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[5].bid_ct)
    }
    #[getter]
    fn get_ask_ct_05(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[5].ask_ct)
    }
    #[getter]
    fn get_bid_px_06(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[6].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_06(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[6].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_06(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[6].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_06(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[6].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_06(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[6].bid_sz)
    }
    #[getter]
    fn get_ask_sz_06(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[6].ask_sz)
    }
    #[getter]
    fn get_bid_ct_06(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[6].bid_ct)
    }
    #[getter]
    fn get_ask_ct_06(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[6].ask_ct)
    }
    #[getter]
    fn get_bid_px_07(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[7].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_07(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[7].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_07(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[7].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_07(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[7].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_07(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[7].bid_sz)
    }
    #[getter]
    fn get_ask_sz_07(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[7].ask_sz)
    }
    #[getter]
    fn get_bid_ct_07(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[7].bid_ct)
    }
    #[getter]
    fn get_ask_ct_07(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[7].ask_ct)
    }
    #[getter]
    fn get_bid_px_08(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[8].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_08(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[8].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_08(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[8].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_08(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[8].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_08(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[8].bid_sz)
    }
    #[getter]
    fn get_ask_sz_08(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[8].ask_sz)
    }
    #[getter]
    fn get_bid_ct_08(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[8].bid_ct)
    }
    #[getter]
    fn get_ask_ct_08(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[8].ask_ct)
    }
    #[getter]
    fn get_bid_px_09(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[9].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_09(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[9].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_09(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[9].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_09(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[9].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_09(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[9].bid_sz)
    }
    #[getter]
    fn get_ask_sz_09(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[9].ask_sz)
    }
    #[getter]
    fn get_bid_ct_09(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[9].bid_ct)
    }
    #[getter]
    fn get_ask_ct_09(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Mbp10Msg>(slf.as_super())?.levels[9].ask_ct)
    }
}

#[pyclass(
    module = "databento_dbn.v4",
    name = "BBOMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyBboMsg;

#[pymethods]
impl PyBboMsg {
    #[getter]
    fn get_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::BboMsg>(slf.as_super())?.levels[0].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::BboMsg>(slf.as_super())?.levels[0].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::BboMsg>(slf.as_super())?.levels[0].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::BboMsg>(slf.as_super())?.levels[0].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::BboMsg>(slf.as_super())?.levels[0].bid_sz)
    }
    #[getter]
    fn get_ask_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::BboMsg>(slf.as_super())?.levels[0].ask_sz)
    }
    #[getter]
    fn get_bid_ct_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::BboMsg>(slf.as_super())?.levels[0].bid_ct)
    }
    #[getter]
    fn get_ask_ct_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::BboMsg>(slf.as_super())?.levels[0].ask_ct)
    }
}

#[pyclass(
    module = "databento_dbn.v4",
    name = "CMBP1Msg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyCmbp1Msg;

#[pymethods]
impl PyCmbp1Msg {
    #[getter]
    fn get_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Cmbp1Msg>(slf.as_super())?.levels[0].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Cmbp1Msg>(slf.as_super())?.levels[0].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::Cmbp1Msg>(slf.as_super())?.levels[0].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::Cmbp1Msg>(slf.as_super())?.levels[0].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Cmbp1Msg>(slf.as_super())?.levels[0].bid_sz)
    }
    #[getter]
    fn get_ask_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::Cmbp1Msg>(slf.as_super())?.levels[0].ask_sz)
    }
    #[getter]
    fn get_bid_pb_00(slf: &Bound<'_, Self>) -> PyResult<u16> {
        Ok(PyRecordV4::compiled::<v4::Cmbp1Msg>(slf.as_super())?.levels[0].bid_pb)
    }
    #[getter]
    fn get_ask_pb_00(slf: &Bound<'_, Self>) -> PyResult<u16> {
        Ok(PyRecordV4::compiled::<v4::Cmbp1Msg>(slf.as_super())?.levels[0].ask_pb)
    }
}

#[pyclass(
    module = "databento_dbn.v4",
    name = "CBBOMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyCbboMsg;

#[pymethods]
impl PyCbboMsg {
    #[getter]
    fn get_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::CbboMsg>(slf.as_super())?.levels[0].bid_px)
    }
    #[getter]
    fn get_pretty_bid_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::CbboMsg>(slf.as_super())?.levels[0].bid_px,
        ))
    }
    #[getter]
    fn get_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<i64> {
        Ok(PyRecordV4::compiled::<v4::CbboMsg>(slf.as_super())?.levels[0].ask_px)
    }
    #[getter]
    fn get_pretty_ask_px_00(slf: &Bound<'_, Self>) -> PyResult<f64> {
        Ok(px_to_f64(
            PyRecordV4::compiled::<v4::CbboMsg>(slf.as_super())?.levels[0].ask_px,
        ))
    }
    #[getter]
    fn get_bid_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::CbboMsg>(slf.as_super())?.levels[0].bid_sz)
    }
    #[getter]
    fn get_ask_sz_00(slf: &Bound<'_, Self>) -> PyResult<u32> {
        Ok(PyRecordV4::compiled::<v4::CbboMsg>(slf.as_super())?.levels[0].ask_sz)
    }
    #[getter]
    fn get_bid_pb_00(slf: &Bound<'_, Self>) -> PyResult<u16> {
        Ok(PyRecordV4::compiled::<v4::CbboMsg>(slf.as_super())?.levels[0].bid_pb)
    }
    #[getter]
    fn get_ask_pb_00(slf: &Bound<'_, Self>) -> PyResult<u16> {
        Ok(PyRecordV4::compiled::<v4::CbboMsg>(slf.as_super())?.levels[0].ask_pb)
    }
}

#[pyclass(
    module = "databento_dbn.v4",
    name = "OHLCVMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyOhlcvMsg;

#[pymethods]
impl PyOhlcvMsg {}

#[pyclass(
    module = "databento_dbn.v4",
    name = "StatusMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyStatusMsg;

#[pymethods]
impl PyStatusMsg {
    #[getter]
    fn get_action<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        let raw = PyRecordV4::compiled::<v4::StatusMsg>(slf.as_super())?.action;
        match crate::StatusAction::try_from(raw) {
            Ok(value) => value.into_bound_py_any(slf.py()),
            Err(_) => raw.into_bound_py_any(slf.py()),
        }
    }
}

#[pyclass(
    module = "databento_dbn.v4",
    name = "InstrumentDefMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyInstrumentDefMsg;

#[pymethods]
impl PyInstrumentDefMsg {}

#[pyclass(
    module = "databento_dbn.v4",
    name = "ImbalanceMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyImbalanceMsg;

#[pymethods]
impl PyImbalanceMsg {}

#[pyclass(
    module = "databento_dbn.v4",
    name = "StatMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyStatMsg;

#[pymethods]
impl PyStatMsg {}

#[pyclass(
    module = "databento_dbn.v4",
    name = "ErrorMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PyErrorMsg;

#[pymethods]
impl PyErrorMsg {
    #[getter]
    fn get_code<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        let raw = PyRecordV4::compiled::<v4::ErrorMsg>(slf.as_super())?.code;
        match crate::ErrorCode::try_from(raw) {
            Ok(value) => value.into_bound_py_any(slf.py()),
            Err(_) => raw.into_bound_py_any(slf.py()),
        }
    }
}

#[pyclass(
    module = "databento_dbn.v4",
    name = "SymbolMappingMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PySymbolMappingMsg;

#[pymethods]
impl PySymbolMappingMsg {}

#[pyclass(
    module = "databento_dbn.v4",
    name = "SystemMsg",
    extends = PyRecordV4,
    frozen
)]
pub(super) struct PySystemMsg;

#[pymethods]
impl PySystemMsg {
    #[getter]
    fn get_code<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        let raw = PyRecordV4::compiled::<v4::SystemMsg>(slf.as_super())?.code;
        match crate::SystemCode::try_from(raw) {
            Ok(value) => value.into_bound_py_any(slf.py()),
            Err(_) => raw.into_bound_py_any(slf.py()),
        }
    }
}

pub(super) fn rtype_class(py: Python<'_>, rtype: u16) -> Option<Bound<'_, PyType>> {
    Some(match rtype {
        rtype::MBO => PyMboMsg::type_object(py),
        rtype::MBP_0 => PyTradeMsg::type_object(py),
        rtype::MBP_1 | rtype::TBBO => PyMbp1Msg::type_object(py),
        rtype::MBP_10 => PyMbp10Msg::type_object(py),
        rtype::BBO_1S | rtype::BBO_1M => PyBboMsg::type_object(py),
        rtype::CMBP_1 | rtype::TCBBO => PyCmbp1Msg::type_object(py),
        rtype::CBBO_1S | rtype::CBBO_1M => PyCbboMsg::type_object(py),
        rtype::OHLCV_1S
        | rtype::OHLCV_1M
        | rtype::OHLCV_1H
        | rtype::OHLCV_1D
        | rtype::OHLCV_EOD => PyOhlcvMsg::type_object(py),
        rtype::STATUS => PyStatusMsg::type_object(py),
        rtype::INSTRUMENT_DEF => PyInstrumentDefMsg::type_object(py),
        rtype::IMBALANCE => PyImbalanceMsg::type_object(py),
        rtype::STATISTICS => PyStatMsg::type_object(py),
        rtype::ERROR => PyErrorMsg::type_object(py),
        rtype::SYMBOL_MAPPING => PySymbolMappingMsg::type_object(py),
        rtype::SYSTEM => PySystemMsg::type_object(py),
        _ => return None,
    })
}

pub(super) fn record_classes(py: Python<'_>) -> Vec<(&'static str, Bound<'_, PyType>)> {
    vec![
        ("MBOMsgV4", PyMboMsg::type_object(py)),
        ("TradeMsgV4", PyTradeMsg::type_object(py)),
        ("MBP1MsgV4", PyMbp1Msg::type_object(py)),
        ("MBP10MsgV4", PyMbp10Msg::type_object(py)),
        ("BBOMsgV4", PyBboMsg::type_object(py)),
        ("CMBP1MsgV4", PyCmbp1Msg::type_object(py)),
        ("CBBOMsgV4", PyCbboMsg::type_object(py)),
        ("OHLCVMsgV4", PyOhlcvMsg::type_object(py)),
        ("StatusMsgV4", PyStatusMsg::type_object(py)),
        ("InstrumentDefMsgV4", PyInstrumentDefMsg::type_object(py)),
        ("ImbalanceMsgV4", PyImbalanceMsg::type_object(py)),
        ("StatMsgV4", PyStatMsg::type_object(py)),
        ("ErrorMsgV4", PyErrorMsg::type_object(py)),
        ("SymbolMappingMsgV4", PySymbolMappingMsg::type_object(py)),
        ("SystemMsgV4", PySystemMsg::type_object(py)),
    ]
}
