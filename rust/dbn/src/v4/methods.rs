use std::os::raw::c_char;

use crate::{
    pretty::px_to_f64,
    record::{c_chars_to_str, ts_to_dt},
    BboRec, BidAskPair, CbboRec, Cmbp1Rec, ConsolidatedBidAskPair, Error, ErrorRec, FlagSet,
    ImbalanceRec, InstrumentClass, InstrumentDefRec, MatchAlgorithm, MboRec, Mbp10Rec, Mbp1Rec,
    OhlcvRec, Result, SType, SecurityUpdateAction, Side, StatRec, StatType, StatUpdateAction,
    StatusRec, SymbolMappingRec, SystemRec, TradeRec, UserDefinedInstrument,
};

use super::*;

impl MboRec for MboMsg {
    #[inline]
    fn order_id(&self) -> u64 {
        self.order_id
    }

    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn channel_id(&self) -> u8 {
        self.channel_id
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }
}

impl MboRec for Ref<'_, MboMsg> {
    #[inline]
    fn order_id(&self) -> u64 {
        self.order_id
    }

    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn channel_id(&self) -> u8 {
        self.channel_id
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }
}

impl TradeRec for TradeMsg {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }
}

impl TradeRec for Ref<'_, TradeMsg> {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }
}

impl Mbp1Rec for Mbp1Msg {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }

    #[inline]
    fn levels(&self) -> &[BidAskPair; 1] {
        &self.levels
    }
}

impl Mbp1Rec for Ref<'_, Mbp1Msg> {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }

    #[inline]
    fn levels(&self) -> &[BidAskPair; 1] {
        &self.levels
    }
}

impl Mbp10Rec for Mbp10Msg {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn depth(&self) -> u8 {
        self.depth
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }

    #[inline]
    fn levels(&self) -> &[BidAskPair; 10] {
        &self.levels
    }
}

impl Mbp10Rec for Ref<'_, Mbp10Msg> {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn depth(&self) -> u8 {
        self.depth
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }

    #[inline]
    fn levels(&self) -> &[BidAskPair; 10] {
        &self.levels
    }
}

impl BboRec for BboMsg {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }

    #[inline]
    fn levels(&self) -> &[BidAskPair; 1] {
        &self.levels
    }
}

impl BboRec for Ref<'_, BboMsg> {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }

    #[inline]
    fn levels(&self) -> &[BidAskPair; 1] {
        &self.levels
    }
}

impl Cmbp1Rec for Cmbp1Msg {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn levels(&self) -> &[ConsolidatedBidAskPair; 1] {
        &self.levels
    }
}

impl Cmbp1Rec for Ref<'_, Cmbp1Msg> {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_action(&self) -> c_char {
        self.action
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn levels(&self) -> &[ConsolidatedBidAskPair; 1] {
        &self.levels
    }
}

impl CbboRec for CbboMsg {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn levels(&self) -> &[ConsolidatedBidAskPair; 1] {
        &self.levels
    }
}

impl CbboRec for Ref<'_, CbboMsg> {
    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn size(&self) -> u32 {
        self.size
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn flags(&self) -> FlagSet {
        self.flags
    }

    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn levels(&self) -> &[ConsolidatedBidAskPair; 1] {
        &self.levels
    }
}

impl OhlcvRec for OhlcvMsg {
    #[inline]
    fn open(&self) -> i64 {
        self.open
    }

    #[inline]
    fn high(&self) -> i64 {
        self.high
    }

    #[inline]
    fn low(&self) -> i64 {
        self.low
    }

    #[inline]
    fn close(&self) -> i64 {
        self.close
    }

    #[inline]
    fn volume(&self) -> u64 {
        self.volume
    }
}

impl OhlcvRec for Ref<'_, OhlcvMsg> {
    #[inline]
    fn open(&self) -> i64 {
        self.open
    }

    #[inline]
    fn high(&self) -> i64 {
        self.high
    }

    #[inline]
    fn low(&self) -> i64 {
        self.low
    }

    #[inline]
    fn close(&self) -> i64 {
        self.close
    }

    #[inline]
    fn volume(&self) -> u64 {
        self.volume
    }
}

impl StatusRec for StatusMsg {
    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_action(&self) -> u16 {
        self.action
    }

    #[inline]
    fn raw_reason(&self) -> u16 {
        self.reason
    }

    #[inline]
    fn raw_trading_event(&self) -> u16 {
        self.trading_event
    }

    #[inline]
    fn raw_is_trading(&self) -> c_char {
        self.is_trading
    }

    #[inline]
    fn raw_is_quoting(&self) -> c_char {
        self.is_quoting
    }

    #[inline]
    fn raw_is_short_sell_restricted(&self) -> c_char {
        self.is_short_sell_restricted
    }
}

impl StatusRec for Ref<'_, StatusMsg> {
    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn raw_action(&self) -> u16 {
        self.action
    }

    #[inline]
    fn raw_reason(&self) -> u16 {
        self.reason
    }

    #[inline]
    fn raw_trading_event(&self) -> u16 {
        self.trading_event
    }

    #[inline]
    fn raw_is_trading(&self) -> c_char {
        self.is_trading
    }

    #[inline]
    fn raw_is_quoting(&self) -> c_char {
        self.is_quoting
    }

    #[inline]
    fn raw_is_short_sell_restricted(&self) -> c_char {
        self.is_short_sell_restricted
    }
}

impl InstrumentDefMsg {
    /// Parses the capture-server-received timestamp into a datetime.
    /// Returns `None` if `ts_recv` contains the sentinel for a null timestamp.
    pub fn ts_recv(&self) -> Option<time::OffsetDateTime> {
        ts_to_dt(self.ts_recv)
    }

    /// Converts the minimum constant tick to a floating point.
    ///
    /// `UNDEF_PRICE` will be converted to NaN.
    ///
    /// <div class="warning">
    /// This may introduce floating-point error.
    /// </div>
    pub fn min_price_increment_f64(&self) -> f64 {
        px_to_f64(self.min_price_increment)
    }

    /// Converts the display factor to a floating point.
    ///
    /// `UNDEF_PRICE` will be converted to NaN.
    ///
    /// <div class="warning">
    /// This may introduce floating-point error.
    /// </div>
    pub fn display_factor_f64(&self) -> f64 {
        px_to_f64(self.display_factor)
    }

    /// Parses the security update action into an enum.
    ///
    /// # Errors
    /// This function returns an error if the `security_update_action` field does not
    /// contain a valid [`SecurityUpdateAction`].
    #[allow(
        clippy::unnecessary_cast,
        reason = "c_char is u8 on some targets like aarch64 Linux"
    )]
    pub fn security_update_action(&self) -> crate::Result<SecurityUpdateAction> {
        SecurityUpdateAction::try_from(self.security_update_action as u8).map_err(|_| {
            Error::conversion::<SecurityUpdateAction>(format_args!(
                "{:#04X}",
                self.security_update_action as u8
            ))
        })
    }

    /// Parses the instrument class into an enum.
    ///
    /// # Errors
    /// This function returns an error if the `instrument_class` field does not
    /// contain a valid [`InstrumentClass`].
    #[allow(
        clippy::unnecessary_cast,
        reason = "c_char is u8 on some targets like aarch64 Linux"
    )]
    pub fn instrument_class(&self) -> crate::Result<InstrumentClass> {
        InstrumentClass::try_from(self.instrument_class as u8).map_err(|_| {
            Error::conversion::<InstrumentClass>(format_args!(
                "{:#04X}",
                self.instrument_class as u8
            ))
        })
    }

    /// Parses the match algorithm into an enum.
    ///
    /// # Errors
    /// This function returns an error if the `match_algorithm` field does not
    /// contain a valid [`MatchAlgorithm`].
    #[allow(
        clippy::unnecessary_cast,
        reason = "c_char is u8 on some targets like aarch64 Linux"
    )]
    pub fn match_algorithm(&self) -> crate::Result<MatchAlgorithm> {
        MatchAlgorithm::try_from(self.match_algorithm as u8).map_err(|_| {
            Error::conversion::<MatchAlgorithm>(format_args!("{:#04X}", self.match_algorithm as u8))
        })
    }
}

impl InstrumentDefRec for Ref<'_, InstrumentDefMsg> {
    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn min_price_increment(&self) -> i64 {
        self.min_price_increment
    }

    #[inline]
    fn display_factor(&self) -> i64 {
        self.display_factor
    }

    #[inline]
    fn raw_instrument_id(&self) -> u64 {
        self.raw_instrument_id
    }

    #[inline]
    fn min_lot_size_round_lot(&self) -> i32 {
        self.min_lot_size_round_lot
    }

    #[inline]
    fn raw_security_update_action(&self) -> c_char {
        self.security_update_action
    }

    #[inline]
    fn raw_instrument_class(&self) -> c_char {
        self.instrument_class
    }

    #[inline]
    fn raw_match_algorithm(&self) -> c_char {
        self.match_algorithm
    }

    #[inline]
    fn channel_id(&self) -> u8 {
        self.channel_id
    }

    #[inline]
    fn raw_symbol(&self) -> Result<&str> {
        self.field(fields::RAW_SYMBOL)
            .ok_or_else(|| Error::conversion::<&str>("`raw_symbol`"))
    }

    #[inline]
    fn raw_expiration(&self) -> Option<u64> {
        self.field(fields::EXPIRATION)
    }

    #[inline]
    fn raw_activation(&self) -> Option<u64> {
        self.field(fields::ACTIVATION)
    }

    #[inline]
    fn high_limit_price(&self) -> Option<i64> {
        self.field(fields::HIGH_LIMIT_PRICE).map(|px| px.raw)
    }

    #[inline]
    fn low_limit_price(&self) -> Option<i64> {
        self.field(fields::LOW_LIMIT_PRICE).map(|px| px.raw)
    }

    #[inline]
    fn max_price_variation(&self) -> Option<i64> {
        self.field(fields::MAX_PRICE_VARIATION).map(|px| px.raw)
    }

    #[inline]
    fn unit_of_measure_qty(&self) -> Option<i64> {
        self.field(fields::UNIT_OF_MEASURE_QTY).map(|px| px.raw)
    }

    #[inline]
    fn min_price_increment_amount(&self) -> Option<i64> {
        self.field(fields::MIN_PRICE_INCREMENT_AMOUNT)
            .map(|px| px.raw)
    }

    #[inline]
    fn price_ratio(&self) -> Option<i64> {
        self.field(fields::PRICE_RATIO).map(|px| px.raw)
    }

    #[inline]
    fn strike_price(&self) -> Option<i64> {
        self.field(fields::STRIKE_PRICE).map(|px| px.raw)
    }

    #[inline]
    fn leg_price(&self) -> Option<i64> {
        self.field(fields::LEG_PRICE).map(|px| px.raw)
    }

    #[inline]
    fn leg_delta(&self) -> Option<i64> {
        self.field(fields::LEG_DELTA).map(|px| px.raw)
    }

    #[inline]
    fn user_defined_instrument(&self) -> Result<Option<UserDefinedInstrument>> {
        self.field(fields::USER_DEFINED_INSTRUMENT)
            .map(|value| value.get())
            .transpose()
    }

    #[inline]
    fn leg_instrument_class(&self) -> Result<Option<InstrumentClass>> {
        self.field(fields::LEG_INSTRUMENT_CLASS)
            .map(|value| value.get())
            .transpose()
    }

    #[inline]
    fn leg_side(&self) -> Result<Option<Side>> {
        self.field(fields::LEG_SIDE)
            .map(|value| value.get())
            .transpose()
    }

    #[inline]
    fn leg_count(&self) -> Option<u16> {
        self.field(fields::LEG_COUNT)
    }

    #[inline]
    fn leg_index(&self) -> Option<u16> {
        self.field(fields::LEG_INDEX)
    }

    #[inline]
    fn group(&self) -> Result<Option<&str>> {
        self.declared_field(fields::GROUP)
            .map(|value| value.ok_or_else(|| Error::conversion::<&str>("`group`")))
            .transpose()
    }
}

impl ImbalanceMsg {
    /// Parses the capture-server-received timestamp into a datetime.
    /// Returns `None` if `ts_recv` contains the sentinel for a null timestamp.
    pub fn ts_recv(&self) -> Option<time::OffsetDateTime> {
        ts_to_dt(self.ts_recv)
    }

    /// Converts the ref price to a floating point.
    ///
    /// `UNDEF_PRICE` will be converted to NaN.
    ///
    /// <div class="warning">
    /// This may introduce floating-point error.
    /// </div>
    pub fn ref_price_f64(&self) -> f64 {
        px_to_f64(self.ref_price)
    }

    /// Converts the cont book clr price to a floating point.
    ///
    /// `UNDEF_PRICE` will be converted to NaN.
    ///
    /// <div class="warning">
    /// This may introduce floating-point error.
    /// </div>
    pub fn cont_book_clr_price_f64(&self) -> f64 {
        px_to_f64(self.cont_book_clr_price)
    }

    /// Converts the auct interest clr price to a floating point.
    ///
    /// `UNDEF_PRICE` will be converted to NaN.
    ///
    /// <div class="warning">
    /// This may introduce floating-point error.
    /// </div>
    pub fn auct_interest_clr_price_f64(&self) -> f64 {
        px_to_f64(self.auct_interest_clr_price)
    }

    /// Parses the side into an enum.
    ///
    /// # Errors
    /// This function returns an error if the `side` field does not
    /// contain a valid [`Side`].
    #[allow(
        clippy::unnecessary_cast,
        reason = "c_char is u8 on some targets like aarch64 Linux"
    )]
    pub fn side(&self) -> crate::Result<Side> {
        Side::try_from(self.side as u8)
            .map_err(|_| Error::conversion::<Side>(format_args!("{:#04X}", self.side as u8)))
    }
}

impl ImbalanceRec for Ref<'_, ImbalanceMsg> {
    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn ref_price(&self) -> i64 {
        self.ref_price
    }

    #[inline]
    fn cont_book_clr_price(&self) -> i64 {
        self.cont_book_clr_price
    }

    #[inline]
    fn auct_interest_clr_price(&self) -> i64 {
        self.auct_interest_clr_price
    }

    #[inline]
    fn paired_qty(&self) -> u32 {
        self.paired_qty
    }

    #[inline]
    fn total_imbalance_qty(&self) -> u32 {
        self.total_imbalance_qty
    }

    #[inline]
    fn auction_type(&self) -> c_char {
        self.auction_type
    }

    #[inline]
    fn raw_side(&self) -> c_char {
        self.side
    }

    #[inline]
    fn raw_auction_time(&self) -> Option<u64> {
        self.field(fields::AUCTION_TIME)
    }

    #[inline]
    fn ssr_filling_price(&self) -> Option<i64> {
        self.field(fields::SSR_FILLING_PRICE).map(|px| px.raw)
    }

    #[inline]
    fn ind_match_price(&self) -> Option<i64> {
        self.field(fields::IND_MATCH_PRICE).map(|px| px.raw)
    }

    #[inline]
    fn upper_collar(&self) -> Option<i64> {
        self.field(fields::UPPER_COLLAR).map(|px| px.raw)
    }

    #[inline]
    fn lower_collar(&self) -> Option<i64> {
        self.field(fields::LOWER_COLLAR).map(|px| px.raw)
    }

    #[inline]
    fn unpaired_side(&self) -> Result<Option<Side>> {
        self.field(fields::UNPAIRED_SIDE)
            .map(|value| value.get())
            .transpose()
    }
}

impl StatMsg {
    /// Parses the capture-server-received timestamp into a datetime.
    /// Returns `None` if `ts_recv` contains the sentinel for a null timestamp.
    pub fn ts_recv(&self) -> Option<time::OffsetDateTime> {
        ts_to_dt(self.ts_recv)
    }

    /// Converts the value for price statistics to a floating point.
    ///
    /// `UNDEF_PRICE` will be converted to NaN.
    ///
    /// <div class="warning">
    /// This may introduce floating-point error.
    /// </div>
    pub fn price_f64(&self) -> f64 {
        px_to_f64(self.price)
    }

    /// Parses the difference between `ts_recv` and the matching-engine-sending timestamp into a duration.
    pub fn ts_in_delta(&self) -> time::Duration {
        time::Duration::new(0, self.ts_in_delta)
    }

    /// Parses the type of statistic value into an enum.
    ///
    /// # Errors
    /// This function returns an error if the `stat_type` field does not
    /// contain a valid [`StatType`].
    pub fn stat_type(&self) -> crate::Result<StatType> {
        StatType::try_from(self.stat_type)
            .map_err(|_| Error::conversion::<StatType>(format_args!("{:#04X}", self.stat_type)))
    }

    /// Parses the update action into an enum.
    ///
    /// # Errors
    /// This function returns an error if the `update_action` field does not
    /// contain a valid [`StatUpdateAction`].
    pub fn update_action(&self) -> crate::Result<StatUpdateAction> {
        StatUpdateAction::try_from(self.update_action).map_err(|_| {
            Error::conversion::<StatUpdateAction>(format_args!("{:#04X}", self.update_action))
        })
    }
}

impl StatRec for Ref<'_, StatMsg> {
    #[inline]
    fn raw_ts_recv(&self) -> u64 {
        self.ts_recv
    }

    #[inline]
    fn price(&self) -> i64 {
        self.price
    }

    #[inline]
    fn quantity(&self) -> i64 {
        self.quantity
    }

    #[inline]
    fn sequence(&self) -> u32 {
        self.sequence
    }

    #[inline]
    fn raw_ts_in_delta(&self) -> i32 {
        self.ts_in_delta
    }

    #[inline]
    fn raw_stat_type(&self) -> u16 {
        self.stat_type
    }

    #[inline]
    fn channel_id(&self) -> u8 {
        self.channel_id
    }

    #[inline]
    fn raw_update_action(&self) -> u8 {
        self.update_action
    }

    #[inline]
    fn stat_flags(&self) -> u8 {
        self.stat_flags
    }

    #[inline]
    fn raw_ts_ref(&self) -> Option<u64> {
        self.field(fields::TS_REF)
    }

    #[inline]
    fn raw_ref_date(&self) -> Option<u32> {
        self.field(fields::REF_DATE)
    }
}

impl ErrorRec for ErrorMsg {
    #[inline]
    fn subscription_id(&self) -> u32 {
        self.subscription_id
    }

    #[inline]
    fn raw_schema(&self) -> u16 {
        self.schema
    }

    #[inline]
    fn raw_code(&self) -> u8 {
        self.code
    }

    #[inline]
    fn is_last(&self) -> u8 {
        self.is_last
    }

    #[inline]
    fn err(&self) -> Result<&str> {
        c_chars_to_str(&self.err)
    }
}

impl ErrorRec for Ref<'_, ErrorMsg> {
    #[inline]
    fn subscription_id(&self) -> u32 {
        self.subscription_id
    }

    #[inline]
    fn raw_schema(&self) -> u16 {
        self.schema
    }

    #[inline]
    fn raw_code(&self) -> u8 {
        self.code
    }

    #[inline]
    fn is_last(&self) -> u8 {
        self.is_last
    }

    #[inline]
    fn err(&self) -> Result<&str> {
        c_chars_to_str(&self.err)
    }
}

impl SymbolMappingMsg {
    /// Parses the start of the mapping interval into a datetime.
    /// Returns `None` if `start_ts` contains the sentinel for a null timestamp.
    pub fn start_ts(&self) -> Option<time::OffsetDateTime> {
        ts_to_dt(self.start_ts)
    }

    /// Parses the end of the mapping interval into a datetime.
    /// Returns `None` if `end_ts` contains the sentinel for a null timestamp.
    pub fn end_ts(&self) -> Option<time::OffsetDateTime> {
        ts_to_dt(self.end_ts)
    }

    /// Parses the stype in into an enum.
    ///
    /// # Errors
    /// This function returns an error if the `stype_in` field does not
    /// contain a valid [`SType`].
    pub fn stype_in(&self) -> crate::Result<SType> {
        SType::try_from(self.stype_in)
            .map_err(|_| Error::conversion::<SType>(format_args!("{:#04X}", self.stype_in)))
    }

    /// Parses the stype out into an enum.
    ///
    /// # Errors
    /// This function returns an error if the `stype_out` field does not
    /// contain a valid [`SType`].
    pub fn stype_out(&self) -> crate::Result<SType> {
        SType::try_from(self.stype_out)
            .map_err(|_| Error::conversion::<SType>(format_args!("{:#04X}", self.stype_out)))
    }
}

impl SymbolMappingRec for Ref<'_, SymbolMappingMsg> {
    #[inline]
    fn raw_start_ts(&self) -> u64 {
        self.start_ts
    }

    #[inline]
    fn raw_end_ts(&self) -> u64 {
        self.end_ts
    }

    #[inline]
    fn raw_stype_in(&self) -> u8 {
        self.stype_in
    }

    #[inline]
    fn raw_stype_out(&self) -> u8 {
        self.stype_out
    }

    #[inline]
    fn stype_in_symbol(&self) -> Result<&str> {
        self.field(fields::STYPE_IN_SYMBOL)
            .ok_or_else(|| Error::conversion::<&str>("`stype_in_symbol`"))
    }

    #[inline]
    fn stype_out_symbol(&self) -> Result<&str> {
        self.field(fields::STYPE_OUT_SYMBOL)
            .ok_or_else(|| Error::conversion::<&str>("`stype_out_symbol`"))
    }
}

impl SystemRec for SystemMsg {
    #[inline]
    fn subscription_id(&self) -> u32 {
        self.subscription_id
    }

    #[inline]
    fn raw_schema(&self) -> u16 {
        self.schema
    }

    #[inline]
    fn raw_code(&self) -> u8 {
        self.code
    }

    #[inline]
    fn msg(&self) -> Result<&str> {
        c_chars_to_str(&self.msg)
    }
}

impl SystemRec for Ref<'_, SystemMsg> {
    #[inline]
    fn subscription_id(&self) -> u32 {
        self.subscription_id
    }

    #[inline]
    fn raw_schema(&self) -> u16 {
        self.schema
    }

    #[inline]
    fn raw_code(&self) -> u8 {
        self.code
    }

    #[inline]
    fn msg(&self) -> Result<&str> {
        c_chars_to_str(&self.msg)
    }
}
