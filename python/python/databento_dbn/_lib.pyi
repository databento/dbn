# ruff: noqa: PYI021, PYI011
import datetime as dt
from collections.abc import Iterable
from collections.abc import Sequence
from enum import Enum
from typing import BinaryIO
from typing import ClassVar
from typing import Literal
from typing import Self
from typing import TextIO

from databento_dbn import DBNRecord
from databento_dbn import DBNRecordV4
from databento_dbn.metadata import MappingIntervalDict
from databento_dbn.metadata import SymbolInterval
from databento_dbn.metadata import SymbolIntervalDict
from databento_dbn.metadata import SymbolMapping

DBN_VERSION: int
FIXED_PRICE_SCALE: int
UNDEF_PRICE: int
UNDEF_ORDER_SIZE: int
UNDEF_STAT_QUANTITY: int
UNDEF_TIMESTAMP: int
F_LAST: int
F_TOB: int
F_SNAPSHOT: int
F_MBP: int
F_BAD_TS_RECV: int
F_MAYBE_BAD_BOOK: int
F_PUBLISHER_SPECIFIC: int
SYMBOL_CSTR_LEN: int
SYMBOL_CSTR_LEN_V1: int
SYMBOL_CSTR_LEN_V2: int
SYMBOL_CSTR_LEN_V3: int

class DBNError(Exception):
    """
    An exception from databento_dbn Rust code.
    """

class Metadata:
    """
    Information about the data contained in a DBN file or stream. DBN requires
    the Metadata to be included at the start of the encoded data.
    """

    def __init__(
        self,
        dataset: str,
        start: int,
        stype_in: SType | None,
        stype_out: SType,
        schema: Schema | None,
        symbols: list[str] | None = None,
        partial: list[str] | None = None,
        not_found: list[str] | None = None,
        mappings: Sequence[SymbolMapping] | None = None,
        end: int | None = None,
        limit: int | None = None,
        ts_out: bool | None = None,
        version: int | None = None,
        intervals: Sequence[SymbolInterval] | None = None,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    @property
    def version(self) -> int:
        """
        The DBN schema version number.

        Returns
        -------
        int

        """

    @property
    def dataset(self) -> str:
        """
        The dataset code.

        Returns
        -------
        str

        """

    @property
    def schema(self) -> str | None:
        """
        The data record schema. Specifies which record type is stored in the
        Zstd-compressed DBN file.

        Returns
        -------
        str | None

        """

    @property
    def start(self) -> int:
        """
        The UNIX nanosecond timestamp of the query start, or the first record
        if the file was split.

        Returns
        -------
        int

        """

    @property
    def end(self) -> int:
        """
        The UNIX nanosecond timestamp of the query end, or the last record if
        the file was split.

        Returns
        -------
        int

        """

    @property
    def limit(self) -> int:
        """
        The optional maximum number of records for the query.

        Returns
        -------
        int

        """

    @property
    def stype_in(self) -> SType | None:
        """
        The input symbology type to map from.

        Returns
        -------
        SType | None

        """

    @property
    def stype_out(self) -> SType:
        """
        The output symbology type to map to.

        Returns
        -------
        SType

        """

    @property
    def ts_out(self) -> bool:
        """
        `true` if this store contains live data with send timestamps appended
        to each record.

        Returns
        -------
        bool

        """

    @property
    def symbols(self) -> list[str]:
        """
        The original query input symbols from the request.

        Returns
        -------
        list[str]

        """

    @property
    def partial(self) -> list[str]:
        """
        Symbols that did not resolve for at least one day in the query time
        range.

        Returns
        -------
        list[str]

        """

    @property
    def not_found(self) -> list[str]:
        """
        Symbols that did not resolve for any day in the query time range.

        Returns
        -------
        list[str]

        """

    @property
    def mappings(self) -> dict[str, list[MappingIntervalDict]]:
        """
        Symbol mappings containing a native symbol and its mapping intervals.

        Returns
        -------
        dict[str, list[dict[str, Any]]]:

        """

    @property
    def intervals(self) -> list[SymbolIntervalDict]:
        """
        Symbol mappings with nanosecond-precision intervals. Only used in DBN version 4.

        Returns
        -------
        list[SymbolIntervalDict]

        """

    @classmethod
    def decode(cls, data: bytes, upgrade_policy: VersionUpgradePolicy | None = None) -> Self:
        """
        Decode the given Python `bytes` to `Metadata`. Returns a `Metadata`
        object with all the DBN metadata attributes.

        Parameters
        ----------
        data : bytes
            The bytes to decode from.
        upgrade_policy : VersionUpgradePolicy, default UPGRADE
            How to decode data from prior DBN versions. Defaults to upgrade decoding.

        Returns
        -------
        Metadata

        Raises
        ------
        DBNError
            When a Metadata instance cannot be parsed from `data`.

        """

    def encode(self) -> bytes:
        """
        Encode the Metadata to bytes.

        Returns
        -------
        bytes

        Raises
        ------
        DBNError
            When the Metadata object cannot be encoded.

        """

class RType(Enum):
    """
    A record type sentinel.

    MBP_0
        Denotes a market-by-price record with a book depth of 0 (used for the
        `Trades` schema).
    MBP_1
        Denotes a market-by-price record with a book depth of 1 (also used for the
        `Tbbo` schema).
    MBP_10
        Denotes a market-by-price record with a book depth of 10.
    OHLCV_DEPRECATED
        Denotes an open, high, low, close, and volume record at an unspecified cadence.
    OHLCV_1S
        Denotes an open, high, low, close, and volume record at a 1-second cadence.
    OHLCV_1M
        Denotes an open, high, low, close, and volume record at a 1-minute cadence.
    OHLCV_1H
        Denotes an open, high, low, close, and volume record at an hourly cadence.
    OHLCV_1D
        Denotes an open, high, low, close, and volume record at a daily cadence
        based on the UTC date.
    OHLCV_EOD
        Denotes an open, high, low, close, and volume record at a daily cadence
        based on the end of the trading session.
    STATUS
        Denotes an exchange status record.
    INSTRUMENT_DEF
        Denotes an instrument definition record.
    IMBALANCE
        Denotes an order imbalance record.
    ERROR
        Denotes an error from gateway.
    SYMBOL_MAPPING
        Denotes a symbol mapping record.
    SYSTEM
        Denotes a non-error message from the gateway. Also used for heartbeats.
    STATISTICS
        Denotes a statistics record from the publisher (not calculated by Databento).
    MBO
        Denotes a market-by-order record.
    CMBP_1
        Denotes a consolidated best bid and offer record.
    CBBO_1S
        Denotes a consolidated best bid and offer record subsampled on a one-second
        interval.
    CBBO_1M
        Denotes a consolidated best bid and offer record subsampled on a one-minute
        interval.
    TCBBO
        Denotes a consolidated best bid and offer trade record containing the
        consolidated BBO before the trade
    BBO_1S
        Denotes a best bid and offer record subsampled on a one-second interval.
    BBO_1M
        Denotes a best bid and offer record subsampled on a one-minute interval.
    TBBO
        Denotes a market-by-price record with a book depth of 1 accompanying a trade.
        Version 4 onward; earlier versions carry these records under `MBP_1`.

    """  # noqa: D405, D411

    MBP_0: int
    MBP_1: int
    MBP_10: int
    OHLCV_DEPRECATED: int
    OHLCV_1S: int
    OHLCV_1M: int
    OHLCV_1H: int
    OHLCV_1D: int
    OHLCV_EOD: int
    STATUS: int
    INSTRUMENT_DEF: int
    IMBALANCE: int
    ERROR: int
    SYMBOL_MAPPING: int
    SYSTEM: int
    STATISTICS: int
    MBO: int
    CMBP_1: int
    CBBO_1S: int
    CBBO_1M: int
    TCBBO: int
    BBO_1S: int
    BBO_1M: int
    TBBO: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    def interval(self) -> dt.timedelta | None:
        """
        Return the interval of the subsampled record type, or `None` if it isn't
        subsampled.

        Returns
        -------
        datetime.timedelta | None

        """

    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def from_schema(cls, value: Schema) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class Side(Enum):
    """
    A [side](https://databento.com/docs/conventions/common-fields-enums-types)
    of the market. The side of the market for resting orders, or the side of the
    aggressor for trades.

    ASK
        A sell order or sell aggressor in a trade.
    BID
        A buy order or a buy aggressor in a trade.
    NONE
        No side specified by the original source.

    """

    ASK: str
    BID: str
    NONE: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class Action(Enum):
    """
    An [order event or order book operation](https://databento.com/docs/api-reference-historical/basics/schemas-and-conventions).

    For example usage see:
    - [Order actions](https://databento.com/docs/examples/order-book/order-actions)
    - [Order tracking](https://databento.com/docs/examples/order-book/order-tracking)

    MODIFY
        An existing order was modified: price and/or size.
    TRADE
        An aggressing order traded. Does not affect the book.
    FILL
        An existing order was filled. Does not affect the book.
    CANCEL
        An order was fully or partially cancelled.
    ADD
        A new order was added to the book.
    CLEAR
        Reset the book; clear all orders for an instrument.
    NONE
        Has no effect on the book, but may carry `flags` or other information.

    """

    MODIFY: str
    TRADE: str
    FILL: str
    CANCEL: str
    ADD: str
    CLEAR: str
    NONE: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class InstrumentClass(Enum):
    """
    The class of instrument.

    For example usage see
    [Getting options with their underlying](https://databento.com/docs/examples/options/options-and-futures).

    BOND
        A bond.
    CALL
        A call option.
    FUTURE
        A future.
    INDEX
        An index.
    STOCK
        A stock.
    MIXED_SPREAD
        A spread composed of multiple instrument classes.
    PUT
        A put option.
    FUTURE_SPREAD
        A spread composed of futures.
    OPTION_SPREAD
        A spread composed of options.
    FX_SPOT
        A foreign exchange spot.
    COMMODITY_SPOT
        A commodity being traded for immediate delivery.

    """

    BOND: str
    CALL: str
    FUTURE: str
    INDEX: str
    STOCK: str
    MIXED_SPREAD: str
    PUT: str
    FUTURE_SPREAD: str
    OPTION_SPREAD: str
    FX_SPOT: str
    COMMODITY_SPOT: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class MatchAlgorithm(Enum):
    """
    The type of matching algorithm used for the instrument at the exchange.

    UNDEFINED
        No matching algorithm was specified.
    FIFO
        First-in-first-out matching.
    CONFIGURABLE
        A configurable match algorithm.
    PRO_RATA
        Trade quantity is allocated to resting orders based on a pro-rata percentage:
        resting order quantity divided by total quantity.
    FIFO_LMM
        Like FIFO, but with LMM allocations prior to FIFO allocations.
    THRESHOLD_PRO_RATA
        Like Pro-Rata, but includes a configurable allocation to the first order that
        improves the market. Minimum order thresholds may exist.
    FIFO_TOP_LMM
        Like FIFO with LMM, but includes a configurable allocation to the first order that
        improves the market.
    THRESHOLD_PRO_RATA_LMM
        Like Threshold Pro-Rata, but includes a special priority to LMMs.
    EURODOLLAR_FUTURES
        Special variant used only for Eurodollar futures on CME.
    TIME_PRO_RATA
        Trade quantity is shared between all orders at the best price. Orders with the
        highest time priority receive a higher matched quantity.
    INSTITUTIONAL_PRIORITIZATION
        A two-pass FIFO algorithm. The first pass fills the Institutional Group the aggressing
        order is associated with. The second pass matches orders without an Institutional Group
        association. See [CME documentation](https://cmegroupclientsite.atlassian.net/wiki/spaces/EPICSANDBOX/pages/457217267#InstitutionalPrioritizationMatchAlgorithm).
    ALLOCATION
        Like Pro-Rata, but includes a configurable allocation to the first order that
        improves the market.

    """

    UNDEFINED: str
    FIFO: str
    CONFIGURABLE: str
    PRO_RATA: str
    FIFO_LMM: str
    THRESHOLD_PRO_RATA: str
    FIFO_TOP_LMM: str
    THRESHOLD_PRO_RATA_LMM: str
    EURODOLLAR_FUTURES: str
    TIME_PRO_RATA: str
    INSTITUTIONAL_PRIORITIZATION: str
    ALLOCATION: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class UserDefinedInstrument(Enum):
    """
    Whether the instrument is user-defined.

    For example usage see
    [Getting options with their underlying](https://databento.com/docs/examples/options/options-and-futures).

    NO
        The instrument is not user-defined.
    YES
        The instrument is user-defined.

    """

    NO: str
    YES: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class SecurityUpdateAction(Enum):
    """
    The type of `InstrumentDefMsg` update.

    ADD
        A new instrument definition.
    MODIFY
        A modified instrument definition of an existing one.
    DELETE
        Removal of an instrument definition.
    INVALID

    """

    ADD: str
    MODIFY: str
    DELETE: str
    INVALID: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class SType(Enum):
    """
    A symbology type. Refer to the
    [symbology documentation](https://databento.com/docs/api-reference-historical/basics/symbology)
    for more information.

    INSTRUMENT_ID
        Symbology using a unique numeric ID.
    RAW_SYMBOL
        Symbology using the original symbols provided by the publisher.
    SMART
        A set of Databento-specific symbologies for referring to groups of symbols.
    CONTINUOUS
        A Databento-specific symbology where one symbol may point to different
        instruments at different points of time, e.g. to always refer to the front month
        future.
    PARENT
        A Databento-specific symbology for referring to a group of symbols by one
        "parent" symbol, e.g. ES.FUT to refer to all ES futures.
    NASDAQ_SYMBOL
        Symbology for US equities using NASDAQ Integrated suffix conventions.
    CMS_SYMBOL
        Symbology for US equities using CMS suffix conventions.
    ISIN
        Symbology using International Security Identification Numbers (ISIN) - ISO 6166.
    US_CODE
        Symbology using US domestic Committee on Uniform Securities Identification Procedure (CUSIP) codes.
    BBG_COMP_ID
        Symbology using Bloomberg composite global IDs.
    BBG_COMP_TICKER
        Symbology using Bloomberg composite tickers.
    FIGI
        Symbology using Bloomberg FIGI exchange-level IDs.
    FIGI_TICKER
        Symbology using Bloomberg exchange-level tickers.
    LISTING_ID
        Symbology using the Databento-specific listing ID, only available for the reference data API.
    ISSUER_ID
        Symbology using the Databento-specific issuer ID, only available for the reference data API.
    SECURITY_ID
        Symbology using the Databento-specific security ID, only available for the reference data API.

    """

    INSTRUMENT_ID: str
    RAW_SYMBOL: str
    SMART: str
    CONTINUOUS: str
    PARENT: str
    NASDAQ_SYMBOL: str
    CMS_SYMBOL: str
    ISIN: str
    US_CODE: str
    BBG_COMP_ID: str
    BBG_COMP_TICKER: str
    FIGI: str
    FIGI_TICKER: str
    LISTING_ID: str
    ISSUER_ID: str
    SECURITY_ID: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class Schema(Enum):
    """
    A data record schema.

    Each schema has a particular record type associated with it.

    See [List of supported market data schemas](https://databento.com/docs/schemas-and-data-formats/whats-a-schema)
    for an overview of the differences and use cases of each schema.

    MBO
        Market by order.
    MBP_1
        Market by price with a book depth of 1.
    MBP_10
        Market by price with a book depth of 10.
    TBBO
        All trade events with the best bid and offer (BBO) immediately **before** the effect of
        the trade.
    TRADES
        All trade events.
    OHLCV_1S
        Open, high, low, close, and volume at a one-second interval.
    OHLCV_1M
        Open, high, low, close, and volume at a one-minute interval.
    OHLCV_1H
        Open, high, low, close, and volume at an hourly interval.
    OHLCV_1D
        Open, high, low, close, and volume at a daily interval based on the UTC date.
    DEFINITION
        Instrument definitions.
    STATISTICS
        Additional data disseminated by publishers.
    STATUS
        Trading status events.
    IMBALANCE
        Auction imbalance events.
    OHLCV_EOD
        Open, high, low, close, and volume at a daily cadence based on the end of the trading
        session.
    CMBP_1
        Consolidated best bid and offer.
    CBBO_1S
        Consolidated best bid and offer subsampled at one-second intervals, in addition to
        trades.
    CBBO_1M
        Consolidated best bid and offer subsampled at one-minute intervals, in addition to
        trades.
    TCBBO
        All trade events with the consolidated best bid and offer (CBBO) immediately **before**
        the effect of the trade.
    BBO_1S
        Best bid and offer subsampled at one-second intervals, in addition to trades.
    BBO_1M
        Best bid and offer subsampled at one-minute intervals, in addition to trades.

    """

    MBO: str
    MBP_1: str
    MBP_10: str
    TBBO: str
    TRADES: str
    OHLCV_1S: str
    OHLCV_1M: str
    OHLCV_1H: str
    OHLCV_1D: str
    DEFINITION: str
    STATISTICS: str
    STATUS: str
    IMBALANCE: str
    OHLCV_EOD: str
    CMBP_1: str
    CBBO_1S: str
    CBBO_1M: str
    TCBBO: str
    BBO_1S: str
    BBO_1M: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    def interval(self) -> dt.timedelta | None:
        """
        Return the interval of the subsampled schema, or `None` if it isn't
        subsampled.

        Returns
        -------
        datetime.timedelta | None

        """

    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class Encoding(Enum):
    """
    A data encoding format.

    DBN
        Databento Binary Encoding.
    CSV
        Comma-separated values.
    JSON
        JavaScript object notation.

    """

    DBN: str
    CSV: str
    JSON: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class Compression(Enum):
    """
    A compression format or none if uncompressed.

    NONE
        Uncompressed.
    ZSTD
        Zstandard compressed.

    """

    NONE: str
    ZSTD: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class StatType(Enum):
    """
    The type of statistic contained in a `StatMsg`.

    OPENING_PRICE
        The price of the first trade of an instrument. `price` will be set.
        `quantity` will be set when provided by the venue.
    INDICATIVE_OPENING_PRICE
        The probable price of the first trade of an instrument published during pre-
        open. Both `price` and `quantity` will be set.
    SETTLEMENT_PRICE
        The settlement price of an instrument. `price` will be set and `flags` indicate
        whether the price is final or preliminary and actual or theoretical. `ts_ref`
        will indicate the trading date of the settlement price.
    TRADING_SESSION_LOW_PRICE
        The lowest trade price of an instrument during the trading session. `price` will
        be set.
    TRADING_SESSION_HIGH_PRICE
        The highest trade price of an instrument during the trading session. `price` will
        be set.
    CLEARED_VOLUME
        The number of contracts cleared for an instrument on the previous trading date.
        `quantity` will be set. `ts_ref` will indicate the trading date of the volume.
    LOWEST_OFFER
        The lowest offer price for an instrument during the trading session. `price`
        will be set.
    HIGHEST_BID
        The highest bid price for an instrument during the trading session. `price`
        will be set.
    OPEN_INTEREST
        The current number of outstanding contracts of an instrument. `quantity` will
        be set. `ts_ref` will indicate the trading date for which the open interest was
        calculated.
    FIXING_PRICE
        The volume-weighted average price (VWAP) for a fixing period. `price` will be
        set.
    CLOSE_PRICE
        The last trade price during a trading session. `price` will be set.
        `quantity` will be set when provided by the venue.
    NET_CHANGE
        The change in price from the close price of the previous trading session to the
        most recent trading session. `price` will be set.
    VWAP
        The volume-weighted average price (VWAP) during the trading session.
        `price` will be set to the VWAP while `quantity` will be the traded
        volume.
    VOLATILITY
        The implied volatility associated with the settlement price. `price` will be set
        with the standard precision.
    DELTA
        The option delta associated with the settlement price. `price` will be set with
        the standard precision.
    UNCROSSING_PRICE
        The auction uncrossing price. This is used for auctions that are neither the
        official opening auction nor the official closing auction. `price` will be set.
        `quantity` will be set when provided by the venue.
    UPPER_PRICE_LIMIT
        The exchange defined upper price limit. `price` will be set with the standard precision.
    LOWER_PRICE_LIMIT
        The exchange defined lower price limit. `price` will be set with the standard precision.
    BLOCK_VOLUME
        The number of Block contracts cleared for an instrument on the previous trading date.
        `quantity` will be set. `ts_ref` will indicate the trading date of the volume.
    INDICATIVE_CLOSE_PRICE
        The probable price of the last trade of an instrument published during the trading
        session. `price` will be set.
    MWCB_LEVEL_1
        The Market-Wide Circuit Breaker (MWCB) Level 1 threshold (7%), expressed as S&P 500 index points. `price` will be set.
    MWCB_LEVEL_2
        The Market-Wide Circuit Breaker (MWCB) Level 2 threshold (13%), expressed as S&P 500 index points. `price` will be set.
    MWCB_LEVEL_3
        The Market-Wide Circuit Breaker (MWCB) Level 3 threshold (20%), expressed as S&P 500 index points. `price` will be set.
    AUCTION_COLLAR_REFERENCE_PRICE
        The auction collar reference price. `price` will be set.
    AUCTION_COLLAR_UPPER_PRICE
        The auction collar upper price. `price` will be set.
    AUCTION_COLLAR_LOWER_PRICE
        The auction collar lower price. `price` will be set.
    VENUE_SPECIFIC_VOLUME_1
        A venue specific volume statistic. Refer to the venue documentation for more information.
        `quantity` will be set.
    VENUE_SPECIFIC_PRICE_1
        A venue specific price statistic. Refer to the venue documentation for more information.
        `price` will be set.

    """

    OPENING_PRICE: int
    INDICATIVE_OPENING_PRICE: int
    SETTLEMENT_PRICE: int
    TRADING_SESSION_LOW_PRICE: int
    TRADING_SESSION_HIGH_PRICE: int
    CLEARED_VOLUME: int
    LOWEST_OFFER: int
    HIGHEST_BID: int
    OPEN_INTEREST: int
    FIXING_PRICE: int
    CLOSE_PRICE: int
    NET_CHANGE: int
    VWAP: int
    VOLATILITY: int
    DELTA: int
    UNCROSSING_PRICE: int
    UPPER_PRICE_LIMIT: int
    LOWER_PRICE_LIMIT: int
    BLOCK_VOLUME: int
    INDICATIVE_CLOSE_PRICE: int
    MWCB_LEVEL_1: int
    MWCB_LEVEL_2: int
    MWCB_LEVEL_3: int
    AUCTION_COLLAR_REFERENCE_PRICE: int
    AUCTION_COLLAR_UPPER_PRICE: int
    AUCTION_COLLAR_LOWER_PRICE: int
    VENUE_SPECIFIC_VOLUME_1: int
    VENUE_SPECIFIC_PRICE_1: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class StatUpdateAction(Enum):
    """
    The type of `StatMsg` update.

    NEW
        A new statistic.
    DELETE
        A removal of a statistic.

    """

    NEW: int
    DELETE: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class StatusAction(Enum):
    """
    The primary enum for the type of `StatusMsg` update.

    NONE
        No change.
    PRE_OPEN
        The instrument is in a pre-open period.
    PRE_CROSS
        The instrument is in a pre-cross period.
    QUOTING
        The instrument is quoting but not trading.
    CROSS
        The instrument is in a cross/auction.
    ROTATION
        The instrument is being opened through a trading rotation.
    NEW_PRICE_INDICATION
        A new price indication is available for the instrument.
    TRADING
        The instrument is trading.
    HALT
        Trading in the instrument has been halted.
    PAUSE
        Trading in the instrument has been paused.
    SUSPEND
        Trading in the instrument has been suspended.
    PRE_CLOSE
        The instrument is in a pre-close period.
    CLOSE
        Trading in the instrument has closed.
    POST_CLOSE
        The instrument is in a post-close period.
    SSR_CHANGE
        A change in short-selling restrictions.
    NOT_AVAILABLE_FOR_TRADING
        The instrument is not available for trading, either trading has closed or been halted.

    """

    NONE: int
    PRE_OPEN: int
    PRE_CROSS: int
    QUOTING: int
    CROSS: int
    ROTATION: int
    NEW_PRICE_INDICATION: int
    TRADING: int
    HALT: int
    PAUSE: int
    SUSPEND: int
    PRE_CLOSE: int
    CLOSE: int
    POST_CLOSE: int
    SSR_CHANGE: int
    NOT_AVAILABLE_FOR_TRADING: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class StatusReason(Enum):
    """
    The secondary enum for a `StatusMsg` update, explains
    the cause of a halt or other change in `action`.

    NONE
        No reason is given.
    SCHEDULED
        The change in status occurred as scheduled.
    SURVEILLANCE_INTERVENTION
        The instrument stopped due to a market surveillance intervention.
    MARKET_EVENT
        The status changed due to activity in the market.
    INSTRUMENT_ACTIVATION
        The derivative instrument began trading.
    INSTRUMENT_EXPIRATION
        The derivative instrument expired.
    RECOVERY_IN_PROCESS
        Recovery in progress.
    REGULATORY
        The status change was caused by a regulatory action.
    ADMINISTRATIVE
        The status change was caused by an administrative action.
    NON_COMPLIANCE
        The status change was caused by the issuer not being compliance with regulatory
        requirements.
    FILINGS_NOT_CURRENT
        Trading halted because the issuer's filings are not current.
    SEC_TRADING_SUSPENSION
        Trading halted due to an SEC trading suspension.
    NEW_ISSUE
        The status changed because a new issue is available.
    ISSUE_AVAILABLE
        The status changed because an issue is available.
    ISSUES_REVIEWED
        The status changed because the issue(s) were reviewed.
    FILING_REQS_SATISFIED
        The status changed because the filing requirements were satisfied.
    NEWS_PENDING
        Relevant news is pending.
    NEWS_RELEASED
        Relevant news was released.
    NEWS_AND_RESUMPTION_TIMES
        The news has been fully disseminated and times are available for the resumption
        in quoting and trading.
    NEWS_NOT_FORTHCOMING
        The relevant news was not forthcoming.
    ORDER_IMBALANCE
        Halted for order imbalance.
    LULD_PAUSE
        The instrument hit limit up or limit down.
    OPERATIONAL
        An operational issue occurred with the venue.
    ADDITIONAL_INFORMATION_REQUESTED
        The status changed until the exchange receives additional information.
    MERGER_EFFECTIVE
        Trading halted due to merger becoming effective.
    ETF
        Trading is halted in an ETF due to conditions with the component securities.
    CORPORATE_ACTION
        Trading is halted for a corporate action.
    NEW_SECURITY_OFFERING
        Trading is halted because the instrument is a new offering.
    MARKET_WIDE_HALT_LEVEL1
        Halted due to the market-wide circuit breaker level 1.
    MARKET_WIDE_HALT_LEVEL2
        Halted due to the market-wide circuit breaker level 2.
    MARKET_WIDE_HALT_LEVEL3
        Halted due to the market-wide circuit breaker level 3.
    MARKET_WIDE_HALT_CARRYOVER
        Halted due to the carryover of a market-wide circuit breaker from the previous
        trading day.
    MARKET_WIDE_HALT_RESUMPTION
        Resumption due to the end of a market-wide circuit breaker halt.
    QUOTATION_NOT_AVAILABLE
        Halted because quotation is not available.

    """

    NONE: int
    SCHEDULED: int
    SURVEILLANCE_INTERVENTION: int
    MARKET_EVENT: int
    INSTRUMENT_ACTIVATION: int
    INSTRUMENT_EXPIRATION: int
    RECOVERY_IN_PROCESS: int
    REGULATORY: int
    ADMINISTRATIVE: int
    NON_COMPLIANCE: int
    FILINGS_NOT_CURRENT: int
    SEC_TRADING_SUSPENSION: int
    NEW_ISSUE: int
    ISSUE_AVAILABLE: int
    ISSUES_REVIEWED: int
    FILING_REQS_SATISFIED: int
    NEWS_PENDING: int
    NEWS_RELEASED: int
    NEWS_AND_RESUMPTION_TIMES: int
    NEWS_NOT_FORTHCOMING: int
    ORDER_IMBALANCE: int
    LULD_PAUSE: int
    OPERATIONAL: int
    ADDITIONAL_INFORMATION_REQUESTED: int
    MERGER_EFFECTIVE: int
    ETF: int
    CORPORATE_ACTION: int
    NEW_SECURITY_OFFERING: int
    MARKET_WIDE_HALT_LEVEL1: int
    MARKET_WIDE_HALT_LEVEL2: int
    MARKET_WIDE_HALT_LEVEL3: int
    MARKET_WIDE_HALT_CARRYOVER: int
    MARKET_WIDE_HALT_RESUMPTION: int
    QUOTATION_NOT_AVAILABLE: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class TradingEvent(Enum):
    """
    Further information about a status update.

    NONE
        No additional information given.
    NO_CANCEL
        Order entry is allowed. Modification and cancellation are not allowed.
    CHANGE_TRADING_SESSION
        A change of trading session occurred. Daily statistics are reset.
    IMPLIED_MATCHING_ON
        Implied matching is available.
    IMPLIED_MATCHING_OFF
        Implied matching is not available.
    REFERENCE_PRICE_FIXING
        The venue is determining the reference price for an auction.

    """

    NONE: int
    NO_CANCEL: int
    CHANGE_TRADING_SESSION: int
    IMPLIED_MATCHING_ON: int
    IMPLIED_MATCHING_OFF: int
    REFERENCE_PRICE_FIXING: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class TriState(Enum):
    """
    An enum for representing unknown, true, or false values.

    NOT_AVAILABLE
        The value is not applicable or not known.
    NO
        False.
    YES
        True.

    """

    NOT_AVAILABLE: str
    NO: str
    YES: str

    def __init__(self, value: str) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class VersionUpgradePolicy(Enum):
    """
    How to handle decoding DBN data from other versions.

    AS_IS
        Decode data from all supported versions as-is, without converting
        between them.
    UPGRADE_TO_V2
        Decode and convert data from DBN versions prior to version 2 to that version.
        Attempting to decode data from newer versions will fail.
    UPGRADE_TO_V3
        Decode and convert data from DBN versions prior to version 3 to that version.
        Attempting to decode data from newer versions (when they're introduced) will
        fail.
    UPGRADE_TO_V4
        Decode and convert data from DBN versions prior to version 4 to that version.
        The decoder transforms every record, because version 4 widens the record header.
    EXPECT_V4
        Decode only DBN version 4 data and return an error for older input.

    """

    AS_IS: int
    UPGRADE_TO_V2: int
    UPGRADE_TO_V3: int
    UPGRADE_TO_V4: int
    EXPECT_V4: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class ErrorCode(Enum):
    """
    An error code from the live subscription gateway.

    AUTH_FAILED
        The authentication step failed.
    API_KEY_DEACTIVATED
        The user account or API key were deactivated.
    CONNECTION_LIMIT_EXCEEDED
        The user has exceeded their open connection limit.
    SYMBOL_RESOLUTION_FAILED
        One or more symbols failed to resolve.
    INVALID_SUBSCRIPTION
        There was an issue with a subscription request (other than symbol resolution).
    INTERNAL_ERROR
        An error occurred in the gateway.
    SKIPPED_RECORDS_AFTER_SLOW_READING
        A slow client was detected and records were skipped by the gateway to allow catching up.
    REPLAY_DATA_AGED_OUT
        The data for a replay subscription is no longer retained and the schema is incompatible with skipping records.
    UNSET
        No error code was specified or this record was upgraded from a version 1 struct where the code field didn't exist.

    """

    AUTH_FAILED: int
    API_KEY_DEACTIVATED: int
    CONNECTION_LIMIT_EXCEEDED: int
    SYMBOL_RESOLUTION_FAILED: int
    INVALID_SUBSCRIPTION: int
    INTERNAL_ERROR: int
    SKIPPED_RECORDS_AFTER_SLOW_READING: int
    REPLAY_DATA_AGED_OUT: int
    UNSET: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class SystemCode(Enum):
    """
    A `SystemMsg` code indicating the type of message from the live
    subscription gateway.

    HEARTBEAT
        A message sent in the absence of other records to indicate the connection
        remains open.
    SUBSCRIPTION_ACK
        An acknowledgement of a subscription request.
    SLOW_READER_WARNING
        The gateway has detected this session is falling behind real-time.
    REPLAY_COMPLETED
        Indicates a replay subscription has caught up with real-time data.
    END_OF_INTERVAL
        Signals that all records for an interval-based schema have been published for the interval ending at `ts_event`.
    UNSUBSCRIBE_ACK
        An acknowledgement of an unsubscribe request.
    UNSET
        No system code was specified or this record was upgraded from a version 1 struct where
        the code field didn't exist.

    """

    HEARTBEAT: int
    SUBSCRIPTION_ACK: int
    SLOW_READER_WARNING: int
    REPLAY_COMPLETED: int
    END_OF_INTERVAL: int
    UNSUBSCRIBE_ACK: int
    UNSET: int

    def __init__(self, value: int) -> None: ...
    def __index__(self) -> int: ...
    @classmethod
    def from_str(cls, value: str) -> Self: ...
    @classmethod
    def from_int(cls, value: int) -> Self: ...
    @classmethod
    def variants(cls) -> Iterable[Self]: ...

class MBOMsg:
    """
    A market-by-order (MBO) tick message. The record of the MBO schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        order_id: int,
        price: int,
        size: int,
        action: Action,
        side: Side,
        ts_recv: int,
        flags: int | None = None,
        channel_id: int | None = None,
        ts_in_delta: int = 0,
        sequence: int = 0,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """
    order_id: int
    """
    The order ID assigned at the venue.

    """

    @property
    def pretty_price(self) -> float:
        """
        The order price as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The order price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or
    0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    size: int
    """
    The order quantity.

    """

    flags: int
    """
    A bit field indicating event end, message characteristics, and data quality.

    """

    channel_id: int
    """
    The channel ID assigned by Databento as an incrementing integer starting at zero.

    """

    @property
    def action(self) -> Action | str:
        """
        The event action. Can be **A**dd, **C**ancel, **M**odify, clea**R** book, **T**rade, **F**ill, or **N**one.

        See [Action](https://databento.com/docs/conventions/common-fields-enums-types#action).

        Returns
        -------
        Action | str

        """

    @action.setter
    def action(self, value: Action) -> None: ...
    @property
    def side(self) -> Side | str:
        """
        The side that initiates the event. Can be **A**sk for a sell order (or sell aggressor in
        a trade), **B**id for a buy order (or buy aggressor in a trade), or **N**one where no side is specified.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @side.setter
    def side(self, value: Side) -> None: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    ts_in_delta: int
    """
    The matching-engine-sending timestamp expressed as the number of nanoseconds before
    `ts_recv`.

    See [ts_in_delta](https://databento.com/docs/conventions/common-fields-enums-types#ts-in-delta).

    """

    sequence: int
    """
    The message sequence number assigned at the venue.

    """

class BidAskPair:
    """
    A price level.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        bid_px: int = UNDEF_PRICE,
        ask_px: int = UNDEF_PRICE,
        bid_sz: int = 0,
        ask_sz: int = 0,
        bid_ct: int = 0,
        ask_ct: int = 0,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_bid_px(self) -> float:
        """
        The bid price as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px

        """
    bid_px: int
    """
    The bid price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or
    0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_bid_px

    """

    @property
    def pretty_ask_px(self) -> float:
        """
        The ask price as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px

        """
    ask_px: int
    """
    The ask price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or
    0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_ask_px

    """

    bid_sz: int
    """
    The bid size.

    """

    ask_sz: int
    """
    The ask size.

    """

    bid_ct: int
    """
    The bid order count.

    """

    ask_ct: int
    """
    The ask order count.

    """

class ConsolidatedBidAskPair:
    """
    A price level consolidated from multiple venues.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        bid_px: int = UNDEF_PRICE,
        ask_px: int = UNDEF_PRICE,
        bid_sz: int = 0,
        ask_sz: int = 0,
        bid_pb: int = 0,
        ask_pb: int = 0,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_bid_px(self) -> float:
        """
        The bid price as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px

        """
    bid_px: int
    """
    The bid price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or
    0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_bid_px

    """

    @property
    def pretty_ask_px(self) -> float:
        """
        The ask price as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px

        """
    ask_px: int
    """
    The ask price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or
    0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_ask_px

    """

    bid_sz: int
    """
    The bid size.

    """

    ask_sz: int
    """
    The ask size.

    """

    bid_pb: int
    """
    The publisher ID indicating the venue containing the best bid.

    See [Publishers](https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues).

    """

    ask_pb: int
    """
    The publisher ID indicating the venue containing the best ask.

    See [Publishers](https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues).

    """

class TradeMsg:
    """
    Market-by-price implementation with a book depth of 0. Equivalent to MBP-0. The record of the Trades schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        price: int,
        size: int,
        action: Action,
        side: Side,
        depth: int,
        ts_recv: int,
        flags: int | None = None,
        ts_in_delta: int = 0,
        sequence: int = 0,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_price(self) -> float:
        """
        The price as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The trade price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    size: int
    """
    The order quantity.

    """

    @property
    def action(self) -> Action | str:
        """
        The event action. Always **T**rade in the trades schema.

        See [Action](https://databento.com/docs/conventions/common-fields-enums-types#action).

        Returns
        -------
        Action | str

        """

    @action.setter
    def action(self, value: Action) -> None: ...
    @property
    def side(self) -> Side | str:
        """
        The side that initiates the trade. Can be **A**sk for a sell aggressor in a trade, **B**id for a buy aggressor in a trade, or **N**one where no side is specified.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @side.setter
    def side(self, value: Side) -> None: ...

    flags: int
    """
    A bit field indicating event end, message characteristics, and data quality.

    """

    depth: int
    """
    The book level where the update event occurred.

    """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    ts_in_delta: int
    """
    The matching-engine-sending timestamp expressed as the number of nanoseconds before
    `ts_recv`.

    See [ts_in_delta](https://databento.com/docs/conventions/common-fields-enums-types#ts-in-delta).

    """

    sequence: int
    """
    The message sequence number assigned at the venue.

    """

class MBP1Msg:
    """
    Market-by-price implementation with a known book depth of 1. The record of the MBP-1
    schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        price: int,
        size: int,
        action: Action,
        side: Side,
        depth: int,
        ts_recv: int,
        flags: int | None = None,
        ts_in_delta: int = 0,
        sequence: int = 0,
        levels: list[BidAskPair] | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_price(self) -> float:
        """
        The order price as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The order price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or
    0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    size: int
    """
    The order quantity.

    """

    @property
    def action(self) -> Action | str:
        """
        The event action. Can be **A**dd, **C**ancel, **M**odify, clea**R** book, or **T**rade.

        See [Action](https://databento.com/docs/conventions/common-fields-enums-types#action).

        Returns
        -------
        Action | str

        """

    @action.setter
    def action(self, value: Action) -> None: ...
    @property
    def side(self) -> Side | str:
        """
        The side that initiates the event. Can be **A**sk for a sell order (or sell aggressor in
        a trade), **B**id for a buy order (or buy aggressor in a trade), or **N**one where no side is specified.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @side.setter
    def side(self, value: Side) -> None: ...

    flags: int
    """
    A bit field indicating event end, message characteristics, and data quality.

    """

    depth: int
    """
    The book level where the update event occurred.

    """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    ts_in_delta: int
    """
    The matching-engine-sending timestamp expressed as the number of nanoseconds before
    `ts_recv`.

    See [ts_in_delta](https://databento.com/docs/conventions/common-fields-enums-types#ts-in-delta).

    """

    sequence: int
    """
    The message sequence number assigned at the venue.

    """

    @property
    def levels(self) -> list[BidAskPair]:
        """
        The top of the order book.

        Returns
        -------
        list[BidAskPair]

        Notes
        -----
        MBP1Msg contains 1 level of BidAskPair.

        """

    @property
    def pretty_bid_px_00(self) -> float:
        """
        The BidAskPair `bid_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_00

        """
    bid_px_00: int
    """
    The BidAskPair `bid_px` at level 00.

    See Also: pretty_bid_px_00

    """

    @property
    def pretty_ask_px_00(self) -> float:
        """
        The BidAskPair `ask_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_00

        """
    ask_px_00: int
    """
    The BidAskPair `ask_px` at level 00.

    See Also: pretty_ask_px_00

    """

    bid_sz_00: int
    """
    The BidAskPair `bid_sz` at level 00.

    """

    ask_sz_00: int
    """
    The BidAskPair `ask_sz` at level 00.

    """

    bid_ct_00: int
    """
    The BidAskPair `bid_ct` at level 00.

    """

    ask_ct_00: int
    """
    The BidAskPair `ask_ct` at level 00.

    """

class MBP10Msg:
    """
    Market-by-price implementation with a known book depth of 10. The record of the MBP-10
    schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        price: int,
        size: int,
        action: Action,
        side: Side,
        depth: int,
        ts_recv: int,
        flags: int | None = None,
        ts_in_delta: int = 0,
        sequence: int = 0,
        levels: list[BidAskPair] | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_price(self) -> float:
        """
        The order price as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The order price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or
    0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    size: int
    """
    The order quantity.

    """

    @property
    def action(self) -> Action | str:
        """
        The event action. Can be **A**dd, **C**ancel, **M**odify, clea**R** book, or **T**rade.

        See [Action](https://databento.com/docs/conventions/common-fields-enums-types#action).

        Returns
        -------
        Action | str

        """

    @action.setter
    def action(self, value: Action) -> None: ...
    @property
    def side(self) -> Side | str:
        """
        The side that initiates the event. Can be **A**sk for a sell order (or sell aggressor in
        a trade), **B**id for a buy order (or buy aggressor in a trade), or **N**one where no side is specified.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @side.setter
    def side(self, value: Side) -> None: ...

    flags: int
    """
    A bit field indicating event end, message characteristics, and data quality.

    """

    depth: int
    """
    The book level where the update event occurred.

    """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    ts_in_delta: int
    """
    The matching-engine-sending timestamp expressed as the number of nanoseconds before
    `ts_recv`.

    See [ts_in_delta](https://databento.com/docs/conventions/common-fields-enums-types#ts-in-delta).

    """

    sequence: int
    """
    The message sequence number assigned at the venue.

    """

    @property
    def levels(self) -> list[BidAskPair]:
        """
        The top 10 levels of the order book.

        Returns
        -------
        list[BidAskPair]

        Notes
        -----
        MBP10Msg contains 10 levels of BidAskPair.

        """

    @property
    def pretty_bid_px_00(self) -> float:
        """
        The BidAskPair `bid_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_00

        """
    bid_px_00: int
    """
    The BidAskPair `bid_px` at level 00.

    See Also: pretty_bid_px_00

    """

    @property
    def pretty_ask_px_00(self) -> float:
        """
        The BidAskPair `ask_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_00

        """
    ask_px_00: int
    """
    The BidAskPair `ask_px` at level 00.

    See Also: pretty_ask_px_00

    """

    bid_sz_00: int
    """
    The BidAskPair `bid_sz` at level 00.

    """

    ask_sz_00: int
    """
    The BidAskPair `ask_sz` at level 00.

    """

    bid_ct_00: int
    """
    The BidAskPair `bid_ct` at level 00.

    """

    ask_ct_00: int
    """
    The BidAskPair `ask_ct` at level 00.

    """

    @property
    def pretty_bid_px_01(self) -> float:
        """
        The BidAskPair `bid_px` at level 01 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_01

        """
    bid_px_01: int
    """
    The BidAskPair `bid_px` at level 01.

    See Also: pretty_bid_px_01

    """

    @property
    def pretty_ask_px_01(self) -> float:
        """
        The BidAskPair `ask_px` at level 01 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_01

        """
    ask_px_01: int
    """
    The BidAskPair `ask_px` at level 01.

    See Also: pretty_ask_px_01

    """

    bid_sz_01: int
    """
    The BidAskPair `bid_sz` at level 01.

    """

    ask_sz_01: int
    """
    The BidAskPair `ask_sz` at level 01.

    """

    bid_ct_01: int
    """
    The BidAskPair `bid_ct` at level 01.

    """

    ask_ct_01: int
    """
    The BidAskPair `ask_ct` at level 01.

    """

    @property
    def pretty_bid_px_02(self) -> float:
        """
        The BidAskPair `bid_px` at level 02 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_02

        """
    bid_px_02: int
    """
    The BidAskPair `bid_px` at level 02.

    See Also: pretty_bid_px_02

    """

    @property
    def pretty_ask_px_02(self) -> float:
        """
        The BidAskPair `ask_px` at level 02 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_02

        """
    ask_px_02: int
    """
    The BidAskPair `ask_px` at level 02.

    See Also: pretty_ask_px_02

    """

    bid_sz_02: int
    """
    The BidAskPair `bid_sz` at level 02.

    """

    ask_sz_02: int
    """
    The BidAskPair `ask_sz` at level 02.

    """

    bid_ct_02: int
    """
    The BidAskPair `bid_ct` at level 02.

    """

    ask_ct_02: int
    """
    The BidAskPair `ask_ct` at level 02.

    """

    @property
    def pretty_bid_px_03(self) -> float:
        """
        The BidAskPair `bid_px` at level 03 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_03

        """
    bid_px_03: int
    """
    The BidAskPair `bid_px` at level 03.

    See Also: pretty_bid_px_03

    """

    @property
    def pretty_ask_px_03(self) -> float:
        """
        The BidAskPair `ask_px` at level 03 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_03

        """
    ask_px_03: int
    """
    The BidAskPair `ask_px` at level 03.

    See Also: pretty_ask_px_03

    """

    bid_sz_03: int
    """
    The BidAskPair `bid_sz` at level 03.

    """

    ask_sz_03: int
    """
    The BidAskPair `ask_sz` at level 03.

    """

    bid_ct_03: int
    """
    The BidAskPair `bid_ct` at level 03.

    """

    ask_ct_03: int
    """
    The BidAskPair `ask_ct` at level 03.

    """

    @property
    def pretty_bid_px_04(self) -> float:
        """
        The BidAskPair `bid_px` at level 04 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_04

        """
    bid_px_04: int
    """
    The BidAskPair `bid_px` at level 04.

    See Also: pretty_bid_px_04

    """

    @property
    def pretty_ask_px_04(self) -> float:
        """
        The BidAskPair `ask_px` at level 04 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_04

        """
    ask_px_04: int
    """
    The BidAskPair `ask_px` at level 04.

    See Also: pretty_ask_px_04

    """

    bid_sz_04: int
    """
    The BidAskPair `bid_sz` at level 04.

    """

    ask_sz_04: int
    """
    The BidAskPair `ask_sz` at level 04.

    """

    bid_ct_04: int
    """
    The BidAskPair `bid_ct` at level 04.

    """

    ask_ct_04: int
    """
    The BidAskPair `ask_ct` at level 04.

    """

    @property
    def pretty_bid_px_05(self) -> float:
        """
        The BidAskPair `bid_px` at level 05 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_05

        """
    bid_px_05: int
    """
    The BidAskPair `bid_px` at level 05.

    See Also: pretty_bid_px_05

    """

    @property
    def pretty_ask_px_05(self) -> float:
        """
        The BidAskPair `ask_px` at level 05 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_05

        """
    ask_px_05: int
    """
    The BidAskPair `ask_px` at level 05.

    See Also: pretty_ask_px_05

    """

    bid_sz_05: int
    """
    The BidAskPair `bid_sz` at level 05.

    """

    ask_sz_05: int
    """
    The BidAskPair `ask_sz` at level 05.

    """

    bid_ct_05: int
    """
    The BidAskPair `bid_ct` at level 05.

    """

    ask_ct_05: int
    """
    The BidAskPair `ask_ct` at level 05.

    """

    @property
    def pretty_bid_px_06(self) -> float:
        """
        The BidAskPair `bid_px` at level 06 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_06

        """
    bid_px_06: int
    """
    The BidAskPair `bid_px` at level 06.

    See Also: pretty_bid_px_06

    """

    @property
    def pretty_ask_px_06(self) -> float:
        """
        The BidAskPair `ask_px` at level 06 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_06

        """
    ask_px_06: int
    """
    The BidAskPair `ask_px` at level 06.

    See Also: pretty_ask_px_06

    """

    bid_sz_06: int
    """
    The BidAskPair `bid_sz` at level 06.

    """

    ask_sz_06: int
    """
    The BidAskPair `ask_sz` at level 06.

    """

    bid_ct_06: int
    """
    The BidAskPair `bid_ct` at level 06.

    """

    ask_ct_06: int
    """
    The BidAskPair `ask_ct` at level 06.

    """

    @property
    def pretty_bid_px_07(self) -> float:
        """
        The BidAskPair `bid_px` at level 07 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_07

        """
    bid_px_07: int
    """
    The BidAskPair `bid_px` at level 07.

    See Also: pretty_bid_px_07

    """

    @property
    def pretty_ask_px_07(self) -> float:
        """
        The BidAskPair `ask_px` at level 07 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_07

        """
    ask_px_07: int
    """
    The BidAskPair `ask_px` at level 07.

    See Also: pretty_ask_px_07

    """

    bid_sz_07: int
    """
    The BidAskPair `bid_sz` at level 07.

    """

    ask_sz_07: int
    """
    The BidAskPair `ask_sz` at level 07.

    """

    bid_ct_07: int
    """
    The BidAskPair `bid_ct` at level 07.

    """

    ask_ct_07: int
    """
    The BidAskPair `ask_ct` at level 07.

    """

    @property
    def pretty_bid_px_08(self) -> float:
        """
        The BidAskPair `bid_px` at level 08 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_08

        """
    bid_px_08: int
    """
    The BidAskPair `bid_px` at level 08.

    See Also: pretty_bid_px_08

    """

    @property
    def pretty_ask_px_08(self) -> float:
        """
        The BidAskPair `ask_px` at level 08 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_08

        """
    ask_px_08: int
    """
    The BidAskPair `ask_px` at level 08.

    See Also: pretty_ask_px_08

    """

    bid_sz_08: int
    """
    The BidAskPair `bid_sz` at level 08.

    """

    ask_sz_08: int
    """
    The BidAskPair `ask_sz` at level 08.

    """

    bid_ct_08: int
    """
    The BidAskPair `bid_ct` at level 08.

    """

    ask_ct_08: int
    """
    The BidAskPair `ask_ct` at level 08.

    """

    @property
    def pretty_bid_px_09(self) -> float:
        """
        The BidAskPair `bid_px` at level 09 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_09

        """
    bid_px_09: int
    """
    The BidAskPair `bid_px` at level 09.

    See Also: pretty_bid_px_09

    """

    @property
    def pretty_ask_px_09(self) -> float:
        """
        The BidAskPair `ask_px` at level 09 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_09

        """
    ask_px_09: int
    """
    The BidAskPair `ask_px` at level 09.

    See Also: pretty_ask_px_09

    """

    bid_sz_09: int
    """
    The BidAskPair `bid_sz` at level 09.

    """

    ask_sz_09: int
    """
    The BidAskPair `ask_sz` at level 09.

    """

    bid_ct_09: int
    """
    The BidAskPair `bid_ct` at level 09.

    """

    ask_ct_09: int
    """
    The BidAskPair `ask_ct` at level 09.

    """

class BBOMsg:
    """
    Subsampled market by price with a known book depth of 1. The record of the BBO-1s and
    BBO-1m schemas.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        rtype: int,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        price: int,
        size: int,
        side: Side,
        ts_recv: int,
        flags: int | None = None,
        sequence: int = 0,
        levels: list[BidAskPair] | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_price(self) -> float:
        """
        The last trade price as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The last trade price price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000
    or 0.000000001. Will be `UNDEF_PRICE` if there was no last trade in the session.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    size: int
    """
    The quantity of the last trade.

    """

    @property
    def side(self) -> Side | str:
        """
        The side that initiated the last trade. Can be **A**sk for a sell order (or sell
        aggressor in a trade), **B**id for a buy order (or buy aggressor in a trade), or
        **N**one where no side is specified.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @side.setter
    def side(self, value: Side) -> None: ...

    flags: int
    """
    A bit field indicating event end, message characteristics, and data quality.

    """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The end timestamp of the interval capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The end timestamp of the interval capture-server-received timestamp expressed as the
    number of nanoseconds since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    sequence: int
    """
    The message sequence number assigned at the venue of the last update.

    """

    @property
    def levels(self) -> list[BidAskPair]:
        """
        The top of the order book.

        Returns
        -------
        list[BidAskPair]

        Notes
        -----
        BBOMsg contains 1 level of BidAskPair.

        """

    @property
    def pretty_bid_px_00(self) -> float:
        """
        The BidAskPair `bid_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_00

        """
    bid_px_00: int
    """
    The BidAskPair `bid_px` at level 00.

    See Also: pretty_bid_px_00

    """

    @property
    def pretty_ask_px_00(self) -> float:
        """
        The BidAskPair `ask_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_00

        """
    ask_px_00: int
    """
    The BidAskPair `ask_px` at level 00.

    See Also: pretty_ask_px_00

    """

    bid_sz_00: int
    """
    The BidAskPair `bid_sz` at level 00.

    """

    ask_sz_00: int
    """
    The BidAskPair `ask_sz` at level 00.

    """

    bid_ct_00: int
    """
    The BidAskPair `bid_ct` at level 00.

    """

    ask_ct_00: int
    """
    The BidAskPair `ask_ct` at level 00.

    """

class CMBP1Msg:
    """
    Consolidated market-by-price implementation with a known book depth of 1. The record of
    the CMBP-1 schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        rtype: int,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        price: int,
        size: int,
        action: Action,
        side: Side,
        ts_recv: int,
        flags: int | None = None,
        ts_in_delta: int = 0,
        levels: list[ConsolidatedBidAskPair] | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_price(self) -> float:
        """
        The order price as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The order price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or
    0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    size: int
    """
    The order quantity.

    """

    @property
    def action(self) -> Action | str:
        """
        The event action. Can be **A**dd, **C**ancel, **M**odify, clea**R** book, or **T**rade.

        See [Action](https://databento.com/docs/conventions/common-fields-enums-types#action).

        Returns
        -------
        Action | str

        """

    @action.setter
    def action(self, value: Action) -> None: ...
    @property
    def side(self) -> Side | str:
        """
        The side that initiates the event. Can be **A**sk for a sell order (or sell aggressor in
        a trade), **B**id for a buy order (or buy aggressor in a trade), or **N**one where no side is specified.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @side.setter
    def side(self, value: Side) -> None: ...

    flags: int
    """
    A bit field indicating event end, message characteristics, and data quality.

    """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    ts_in_delta: int
    """
    The matching-engine-sending timestamp expressed as the number of nanoseconds before
    `ts_recv`.

    See [ts_in_delta](https://databento.com/docs/conventions/common-fields-enums-types#ts-in-delta).

    """

    @property
    def levels(self) -> list[ConsolidatedBidAskPair]:
        """
        The top of the order book.

        Returns
        -------
        list[ConsolidatedBidAskPair]

        Notes
        -----
        CMBP1Msg contains 1 level of ConsolidatedBidAskPair.

        """

    @property
    def pretty_bid_px_00(self) -> float:
        """
        The ConsolidatedBidAskPair `bid_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_00

        """
    bid_px_00: int
    """
    The ConsolidatedBidAskPair `bid_px` at level 00.

    See Also: pretty_bid_px_00

    """

    @property
    def pretty_ask_px_00(self) -> float:
        """
        The ConsolidatedBidAskPair `ask_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_00

        """
    ask_px_00: int
    """
    The ConsolidatedBidAskPair `ask_px` at level 00.

    See Also: pretty_ask_px_00

    """

    bid_sz_00: int
    """
    The ConsolidatedBidAskPair `bid_sz` at level 00.

    """

    ask_sz_00: int
    """
    The ConsolidatedBidAskPair `ask_sz` at level 00.

    """

    bid_pb_00: int
    """
    The ConsolidatedBidAskPair `bid_pb` at level 00.

    """

    ask_pb_00: int
    """
    The ConsolidatedBidAskPair `ask_pb` at level 00.

    """

class CBBOMsg:
    """
    Subsampled consolidated market by price with a known book depth of 1. The record of the CBBO-1s and CBBO-1m schemas.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        rtype: int,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        price: int,
        size: int,
        side: Side,
        ts_recv: int,
        flags: int | None = None,
        levels: list[ConsolidatedBidAskPair] | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_price(self) -> float:
        """
        The last trade price as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The last trade price price where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000
    or 0.000000001. Will be `UNDEF_PRICE` if there was no last trade in the session.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    size: int
    """
    The quantity of the last trade.

    """

    @property
    def side(self) -> Side | str:
        """
        The side that initiated the last trade. Can be **A**sk for a sell order (or sell
        aggressor in a trade), **B**id for a buy order (or buy aggressor in a trade), or
        **N**one where no side is specified.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @side.setter
    def side(self, value: Side) -> None: ...

    flags: int
    """
    A bit field indicating event end, message characteristics, and data quality.

    """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The end timestamp of the interval capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The end timestamp of the interval capture-server-received timestamp expressed as the
    number of nanoseconds since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    @property
    def levels(self) -> list[ConsolidatedBidAskPair]:
        """
        The top of the order book.

        Returns
        -------
        list[ConsolidatedBidAskPair]

        Notes
        -----
        CBBOMsg contains 1 level of ConsolidatedBidAskPair.

        """

    @property
    def pretty_bid_px_00(self) -> float:
        """
        The ConsolidatedBidAskPair `bid_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        bid_px_00

        """
    bid_px_00: int
    """
    The ConsolidatedBidAskPair `bid_px` at level 00.

    See Also: pretty_bid_px_00

    """

    @property
    def pretty_ask_px_00(self) -> float:
        """
        The ConsolidatedBidAskPair `ask_px` at level 00 as a float.

        Returns
        -------
        float

        See Also
        --------
        ask_px_00

        """
    ask_px_00: int
    """
    The ConsolidatedBidAskPair `ask_px` at level 00.

    See Also: pretty_ask_px_00

    """

    bid_sz_00: int
    """
    The ConsolidatedBidAskPair `bid_sz` at level 00.

    """

    ask_sz_00: int
    """
    The ConsolidatedBidAskPair `ask_sz` at level 00.

    """

    bid_pb_00: int
    """
    The ConsolidatedBidAskPair `bid_pb` at level 00.

    """

    ask_pb_00: int
    """
    The ConsolidatedBidAskPair `ask_pb` at level 00.

    """

TBBOMsg = MBP1Msg

BBO1SMsg = BBOMsg

BBO1MMsg = BBOMsg

TCBBOMsg = CMBP1Msg

CBBO1SMsg = CBBOMsg

CBBO1MMsg = CBBOMsg

class OHLCVMsg:
    """
    Open, high, low, close, and volume. The record of the following schemas:
    - OHLCV-1s
    - OHLCV-1m
    - OHLCV-1h
    - OHLCV-1d
    - OHLCV-eod

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        rtype: int,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        open: int,
        high: int,
        low: int,
        close: int,
        volume: int,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_open(self) -> float:
        """
        The open price as a float.

        Returns
        -------
        float

        See Also
        --------
        open

        """
    open: int
    """
    The open price for the bar where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000
    or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_open

    """

    @property
    def pretty_high(self) -> float:
        """
        The high price as a float.

        Returns
        -------
        float

        See Also
        --------
        high

        """
    high: int
    """
    The high price for the bar where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000
    or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_high

    """

    @property
    def pretty_low(self) -> float:
        """
        The low price as a float.

        Returns
        -------
        float

        See Also
        --------
        low

        """
    low: int
    """
    The low price for the bar where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000
    or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_low

    """

    @property
    def pretty_close(self) -> float:
        """
        The close price as a float.

        Returns
        -------
        float

        See Also
        --------
        close

        """
    close: int
    """
    The close price for the bar where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000
    or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_close

    """

    volume: int
    """
    The total volume traded during the aggregation period.

    """

class StatusMsg:
    """
    A trading status update message. The record of the status schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        ts_recv: int,
        action: StatusAction | None = None,
        reason: StatusReason | None = None,
        trading_event: TradingEvent | None = None,
        is_trading: TriState | None = None,
        is_quoting: TriState | None = None,
        is_short_sell_restricted: TriState | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    @property
    def action(self) -> StatusAction | int:
        """
        The type of status change.

        Returns
        -------
        StatusAction | int

        """

    @action.setter
    def action(self, value: StatusAction) -> None: ...
    @property
    def reason(self) -> StatusReason | int:
        """
        Additional details about the cause of the status change.

        Returns
        -------
        StatusReason | int

        """

    @reason.setter
    def reason(self, value: StatusReason) -> None: ...
    @property
    def trading_event(self) -> TradingEvent | int:
        """
        Further information about the status change and its effect on trading.

        Returns
        -------
        TradingEvent | int

        """

    @trading_event.setter
    def trading_event(self, value: TradingEvent) -> None: ...
    @property
    def is_trading(self) -> bool | None:
        """
        The best-efforts state of trading in the instrument, either `Y`, `N` or `~`.

        Returns
        -------
        bool | None

        """

    @property
    def is_quoting(self) -> bool | None:
        """
        The best-efforts state of quoting in the instrument, either `Y`, `N` or `~`.

        Returns
        -------
        bool | None

        """

    @property
    def is_short_sell_restricted(self) -> bool | None:
        """
        The best-efforts state of short sell restrictions for the instrument (if applicable), either `Y`, `N` or `~`.

        Returns
        -------
        bool | None

        """

class InstrumentDefMsg:
    """
    A definition of an instrument. The record of the definition schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        ts_recv: int,
        min_price_increment: int,
        display_factor: int,
        raw_symbol: str,
        asset: str,
        security_type: str,
        instrument_class: InstrumentClass,
        security_update_action: SecurityUpdateAction,
        expiration: int = UNDEF_TIMESTAMP,
        activation: int = UNDEF_TIMESTAMP,
        high_limit_price: int = UNDEF_PRICE,
        low_limit_price: int = UNDEF_PRICE,
        max_price_variation: int = UNDEF_PRICE,
        unit_of_measure_qty: int = UNDEF_PRICE,
        min_price_increment_amount: int = UNDEF_PRICE,
        price_ratio: int = UNDEF_PRICE,
        strike_price: int = UNDEF_PRICE,
        raw_instrument_id: int = 0,
        leg_price: int = UNDEF_PRICE,
        leg_delta: int = UNDEF_PRICE,
        inst_attrib_value: int | None = None,
        underlying_id: int = 0,
        market_depth_implied: int | None = None,
        market_depth: int | None = None,
        market_segment_id: int | None = None,
        max_trade_vol: int | None = None,
        min_lot_size: int | None = None,
        min_lot_size_block: int | None = None,
        min_lot_size_round_lot: int | None = None,
        min_trade_vol: int | None = None,
        contract_multiplier: int | None = None,
        decay_quantity: int | None = None,
        original_contract_size: int | None = None,
        leg_instrument_id: int = 0,
        leg_ratio_price_numerator: int = 0,
        leg_ratio_price_denominator: int = 0,
        leg_ratio_qty_numerator: int = 0,
        leg_ratio_qty_denominator: int = 0,
        leg_underlying_id: int = 0,
        appl_id: int | None = None,
        maturity_year: int | None = None,
        decay_start_date: int | None = None,
        channel_id: int | None = None,
        leg_count: int = 0,
        leg_index: int = 0,
        currency: str = "",
        settl_currency: str = "",
        secsubtype: str = "",
        group: str = "",
        exchange: str = "",
        cfi: str = "",
        unit_of_measure: str = "",
        underlying: str = "",
        strike_price_currency: str = "",
        leg_raw_symbol: str = "",
        match_algorithm: MatchAlgorithm | None = None,
        main_fraction: int | None = None,
        price_display_format: int | None = None,
        sub_fraction: int | None = None,
        underlying_product: int | None = None,
        maturity_month: int | None = None,
        maturity_day: int | None = None,
        maturity_week: int | None = None,
        user_defined_instrument: UserDefinedInstrument | None = None,
        contract_multiplier_unit: int | None = None,
        flow_schedule_type: int | None = None,
        tick_rule: int | None = None,
        leg_instrument_class: InstrumentClass | None = None,
        leg_side: Side | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    @property
    def pretty_min_price_increment(self) -> float:
        """
        The minimum constant tick as a float.

        Returns
        -------
        float

        See Also
        --------
        min_price_increment

        """
    min_price_increment: int
    """
    The minimum constant tick for the instrument where every 1 unit corresponds to 1e-9, i.e.
    1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_min_price_increment

    """

    @property
    def pretty_display_factor(self) -> float:
        """
        The display factor as a float.

        Returns
        -------
        float

        See Also
        --------
        display_factor

        """
    display_factor: int
    """
    The multiplier to convert the venue's display price to the conventional price where every
    1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_display_factor

    """

    @property
    def pretty_expiration(self) -> dt.datetime | None:
        """
        The last eligible trade time as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    expiration: int
    """
    The last eligible trade time expressed as the number of nanoseconds since the
    UNIX epoch.

    Will be `UNDEF_TIMESTAMP` when null, such as for equities. Some publishers
    only provide date-level granularity.

    """

    @property
    def pretty_activation(self) -> dt.datetime | None:
        """
        The time of instrument activation as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    activation: int
    """
    The time of instrument activation expressed as the number of nanoseconds since the
    UNIX epoch.

    Will be `UNDEF_TIMESTAMP` when null, such as for equities. Some publishers
    only provide date-level granularity.

    """

    @property
    def pretty_high_limit_price(self) -> float:
        """
        The high limit price as a float.

        Returns
        -------
        float

        See Also
        --------
        high_limit_price

        """
    high_limit_price: int
    """
    The allowable high limit price for the trading day where every 1 unit corresponds to
    1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_high_limit_price

    """

    @property
    def pretty_low_limit_price(self) -> float:
        """
        The low limit price as a float.

        Returns
        -------
        float

        See Also
        --------
        low_limit_price

        """
    low_limit_price: int
    """
    The allowable low limit price for the trading day where every 1 unit corresponds to
    1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_low_limit_price

    """

    @property
    def pretty_max_price_variation(self) -> float:
        """
        The differential value for price banding as a float.

        Returns
        -------
        float

        See Also
        --------
        max_price_variation

        """
    max_price_variation: int
    """
    The differential value for price banding where every 1 unit corresponds to 1e-9,
    i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_max_price_variation

    """

    @property
    def pretty_unit_of_measure_qty(self) -> float:
        """
        The contract size for each instrument as a float.

        Returns
        -------
        float

        See Also
        --------
        unit_of_measure_qty

        """
    unit_of_measure_qty: int
    """
    The contract size for each instrument, in combination with `unit_of_measure`, where every
    1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_unit_of_measure_qty

    """

    @property
    def pretty_min_price_increment_amount(self) -> float:
        """
        The min price increment amount as a float.

        Returns
        -------
        float

        See Also
        --------
        min_price_increment_amount

        """
    min_price_increment_amount: int
    """
    The minimum price increment amount disseminated by the venue where every 1 unit
    corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_min_price_increment_amount

    """

    @property
    def pretty_price_ratio(self) -> float:
        """
        The price ratio as a float.

        Returns
        -------
        float

        See Also
        --------
        price_ratio

        """
    price_ratio: int
    """
    The value used for price calculation in spread and leg pricing where every 1 unit
    corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_price_ratio

    """

    @property
    def pretty_strike_price(self) -> float:
        """
        The strike price as a float.

        Returns
        -------
        float

        See Also
        --------
        strike_price

        """
    strike_price: int
    """
    The strike price of the option where every 1 unit corresponds to 1e-9, i.e.
    1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_strike_price

    """

    raw_instrument_id: int
    """
    The instrument ID assigned by the publisher. May be the same as `instrument_id`.

    See [Instrument identifiers](https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers)

    """

    @property
    def pretty_leg_price(self) -> float:
        """
        The leg price as a float.

        Returns
        -------
        float

        See Also
        --------
        leg_price

        """
    leg_price: int
    """
    The tied price (if any) of the leg.

    See Also: pretty_leg_price

    """

    @property
    def pretty_leg_delta(self) -> float:
        """
        The leg delta as a float.

        Returns
        -------
        float

        See Also
        --------
        leg_delta

        """
    leg_delta: int
    """
    The associated delta (if any) of the leg.

    See Also: pretty_leg_delta

    """

    inst_attrib_value: int
    """
    Venue-specific instrument attributes.

    Refer to the [venue-specific documentation](https://databento.com/docs/venues-and-datasets).

    """

    underlying_id: int
    """
    The `instrument_id` of the first underlying instrument.

    See [Instrument identifiers](https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers).

    """

    market_depth_implied: int
    """
    The implied book depth on the price level data feed.

    """

    market_depth: int
    """
    The (outright) book depth on the price level data feed.

    """

    market_segment_id: int
    """
    The market segment of the instrument.

    """

    max_trade_vol: int
    """
    The maximum trading volume for the instrument.

    """

    min_lot_size: int
    """
    The minimum order entry quantity for the instrument.

    """

    min_lot_size_block: int
    """
    The minimum quantity required for a block trade of the instrument.

    """

    min_lot_size_round_lot: int
    """
    The minimum quantity required for a round lot of the instrument. Multiples of this
    quantity are also round lots.

    """

    min_trade_vol: int
    """
    The minimum trading volume for the instrument.

    """

    contract_multiplier: int
    """
    The number of deliverables per instrument, i.e. peak days.

    """

    decay_quantity: int
    """
    The quantity that a contract will decay daily, after `decay_start_date` has been reached.

    """

    original_contract_size: int
    """
    The fixed contract value assigned to each instrument.

    """

    leg_instrument_id: int
    """
    The numeric ID assigned to the leg instrument.

    See [Instrument identifiers](https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers).

    """

    leg_ratio_price_numerator: int
    """
    The numerator of the price ratio of the leg within the spread.

    """

    leg_ratio_price_denominator: int
    """
    The denominator of the price ratio of the leg within the spread.

    """

    leg_ratio_qty_numerator: int
    """
    The numerator of the quantity ratio of the leg within the spread.

    """

    leg_ratio_qty_denominator: int
    """
    The denominator of the quantity ratio of the leg within the spread.

    """

    leg_underlying_id: int
    """
    The numeric ID of the leg instrument's underlying instrument.

    See [Instrument identifiers](https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers).

    """

    appl_id: int
    """
    The channel ID assigned at the venue.

    """

    maturity_year: int
    """
    The calendar year reflected in the instrument symbol.

    """

    decay_start_date: int
    """
    The date at which a contract will begin to decay.

    """

    channel_id: int
    """
    The channel ID assigned by Databento as an incrementing integer starting at zero.

    """

    leg_count: int
    """
    The number of legs in the strategy or spread. Will be 0 for outrights.

    """

    leg_index: int
    """
    The 0-based index of the leg.

    """

    @property
    def currency(self) -> str:
        """
        The currency used for price fields.

        Returns
        -------
        str

        """

    @property
    def settl_currency(self) -> str:
        """
        The currency used for settlement, if different from `currency`.

        Returns
        -------
        str

        """

    @property
    def secsubtype(self) -> str:
        """
        The strategy type of the spread.

        Returns
        -------
        str

        """

    @property
    def raw_symbol(self) -> str:
        """
        The instrument raw symbol assigned by the publisher.

        Returns
        -------
        str

        """

    @property
    def group(self) -> str:
        """
        The security group code of the instrument.

        Returns
        -------
        str

        """

    @property
    def exchange(self) -> str:
        """
        The exchange used to identify the instrument.

        Returns
        -------
        str

        """

    @property
    def asset(self) -> str:
        """
        The underlying asset code (product code) of the instrument.

        Returns
        -------
        str

        """

    @property
    def cfi(self) -> str:
        """
        The ISO standard instrument categorization code.

        Returns
        -------
        str

        """

    @property
    def security_type(self) -> str:
        """
        The security type of the instrument, e.g. FUT for future or future spread.

        See [Security type](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#security-type).

        Returns
        -------
        str

        """

    @property
    def unit_of_measure(self) -> str:
        """
        The unit of measure for the instrument’s original contract size, e.g. USD or LBS.

        Returns
        -------
        str

        """

    @property
    def underlying(self) -> str:
        """
        The symbol of the first underlying instrument.

        Returns
        -------
        str

        """

    @property
    def strike_price_currency(self) -> str:
        """
        The currency of `strike_price`.

        Returns
        -------
        str

        """

    @property
    def leg_raw_symbol(self) -> str:
        """
        The leg instrument's raw symbol assigned by the publisher.

        Returns
        -------
        str

        """

    @property
    def instrument_class(self) -> InstrumentClass | str:
        """
        The classification of the instrument.

        See [Instrument class](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#instrument-class).

        Returns
        -------
        InstrumentClass | str

        """

    @instrument_class.setter
    def instrument_class(self, value: InstrumentClass) -> None: ...
    @property
    def match_algorithm(self) -> MatchAlgorithm | str:
        """
        The matching algorithm used for the instrument, typically **F**IFO.

        See [Matching algorithm](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#matching-algorithm).

        Returns
        -------
        MatchAlgorithm | str

        """

    @match_algorithm.setter
    def match_algorithm(self, value: MatchAlgorithm) -> None: ...

    main_fraction: int
    """
    The price denominator of the main fraction.

    """

    price_display_format: int
    """
    The number of digits to the right of the tick mark, to display fractional prices.

    """

    sub_fraction: int
    """
    The price denominator of the sub fraction.

    """

    underlying_product: int
    """
    The product complex of the instrument.

    """

    @property
    def security_update_action(self) -> SecurityUpdateAction | str:
        """
        Indicates if the instrument definition has been added, modified, or deleted.

        Returns
        -------
        SecurityUpdateAction | str

        """

    @security_update_action.setter
    def security_update_action(self, value: SecurityUpdateAction) -> None: ...

    maturity_month: int
    """
    The calendar month reflected in the instrument symbol.

    """

    maturity_day: int
    """
    The calendar day reflected in the instrument symbol, or 0.

    """

    maturity_week: int
    """
    The calendar week reflected in the instrument symbol, or 0.

    """

    @property
    def user_defined_instrument(self) -> UserDefinedInstrument | str:
        """
        Indicates if the instrument is user defined: **Y**es or **N**o.

        Returns
        -------
        UserDefinedInstrument | str

        """

    @user_defined_instrument.setter
    def user_defined_instrument(self, value: UserDefinedInstrument) -> None: ...

    contract_multiplier_unit: int
    """
    The type of `contract_multiplier`. Either `1` for hours, or `2` for days.

    """

    flow_schedule_type: int
    """
    The schedule for delivering electricity.

    """

    tick_rule: int
    """
    The tick rule of the spread.

    """

    @property
    def leg_instrument_class(self) -> InstrumentClass | str:
        """
        The classification of the leg instrument.

        Returns
        -------
        InstrumentClass | str

        """

    @leg_instrument_class.setter
    def leg_instrument_class(self, value: InstrumentClass) -> None: ...
    @property
    def leg_side(self) -> Side | str:
        """
        The side taken for the leg when purchasing the spread.

        Returns
        -------
        Side | str

        """

    @leg_side.setter
    def leg_side(self, value: Side) -> None: ...

class ImbalanceMsg:
    """
    An auction imbalance message.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        ts_recv: int,
        ref_price: int,
        auction_time: int,
        cont_book_clr_price: int,
        auct_interest_clr_price: int,
        paired_qty: int,
        total_imbalance_qty: int,
        auction_type: str,
        side: Side,
        significant_imbalance: str,
        ssr_filling_price: int = UNDEF_PRICE,
        ind_match_price: int = UNDEF_PRICE,
        upper_collar: int = UNDEF_PRICE,
        lower_collar: int = UNDEF_PRICE,
        market_imbalance_qty: int = UNDEF_ORDER_SIZE,
        unpaired_qty: int = UNDEF_ORDER_SIZE,
        auction_status: int = 0,
        freeze_status: int = 0,
        num_extensions: int = 0,
        unpaired_side: Side | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    @property
    def pretty_ref_price(self) -> float:
        """
        The ref price as a float.

        Returns
        -------
        float

        See Also
        --------
        ref_price

        """
    ref_price: int
    """
    The price at which the imbalance shares are calculated, where every 1 unit corresponds
    to 1e-9, i.e. 1/1,000,000,000 or 0.000000001. Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_ref_price

    """

    @property
    def pretty_auction_time(self) -> dt.datetime | None:
        """
        The auction time as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    auction_time: int
    """
    Projected auction timestamp expressed as the number of nanoseconds since the UNIX epoch.
    Will be `UNDEF_TIMESTAMP` when unused.

    """

    @property
    def pretty_cont_book_clr_price(self) -> float:
        """
        The cont book clr price as a float.

        Returns
        -------
        float

        See Also
        --------
        cont_book_clr_price

        """
    cont_book_clr_price: int
    """
    The hypothetical auction-clearing price for both cross and continuous orders where every
    1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001. Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_cont_book_clr_price

    """

    @property
    def pretty_auct_interest_clr_price(self) -> float:
        """
        The auct interest clr price as a float.

        Returns
        -------
        float

        See Also
        --------
        auct_interest_clr_price

        """
    auct_interest_clr_price: int
    """
    The hypothetical auction-clearing price for cross orders only where every 1 unit corresponds
    to 1e-9, i.e. 1/1,000,000,000 or 0.000000001. Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_auct_interest_clr_price

    """

    @property
    def pretty_ssr_filling_price(self) -> float:
        """
        The ssr filling price as a float.

        Returns
        -------
        float

        See Also
        --------
        ssr_filling_price

        """
    ssr_filling_price: int
    """
    The price at which sell short interest will be filed if a sell short restriction is
    in effect, where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.
    Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_ssr_filling_price

    """

    @property
    def pretty_ind_match_price(self) -> float:
        """
        The ind match price as a float.

        Returns
        -------
        float

        See Also
        --------
        ind_match_price

        """
    ind_match_price: int
    """
    The price at which the highest number of shares would trade, subject to auction collars,
    where every 1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.
    Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_ind_match_price

    """

    @property
    def pretty_upper_collar(self) -> float:
        """
        The upper collar as a float.

        Returns
        -------
        float

        See Also
        --------
        upper_collar

        """
    upper_collar: int
    """
    Upper limit of the auction collar, where every 1 unit corresponds
    to 1e-9, i.e. 1/1,000,000,000 or 0.000000001. Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_upper_collar

    """

    @property
    def pretty_lower_collar(self) -> float:
        """
        The lower collar as a float.

        Returns
        -------
        float

        See Also
        --------
        lower_collar

        """
    lower_collar: int
    """
    Upper limit of the auction collar, where every 1 unit corresponds
    to 1e-9, i.e. 1/1,000,000,000 or 0.000000001. Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_lower_collar

    """

    paired_qty: int
    """
    The quantity of shares that are eligible to be matched at `ref_price`.
    Will be `UNDEF_ORDER_SIZE` when unused.

    """

    total_imbalance_qty: int
    """
    The quantity of shares that are not paired at `ref_price`.
    Will be `UNDEF_ORDER_SIZE` when not used.

    """

    market_imbalance_qty: int
    """
    The total market order imbalance quantity at the `ref_price`.
    Will be `UNDEF_ORDER_SIZE` when unused.

    """

    unpaired_qty: int
    """
    During the Closing Auction, the number of unpaired shares priced at or better than the `ref_price`.
    Will be `UNDEF_ORDER_SIZE` when unused.

    """

    auction_type: str
    """
    Venue-specific character code indicating the auction type. Will be `~` when unused.

    Refer to the [venue-specific documentation](https://databento.com/docs/venues-and-datasets).

    """

    @property
    def side(self) -> Side | str:
        """
        The market side of the `total_imbalance_qty`. Can be **A**sk, **B**id, or **N**one.
        Will be **N**one when unused or not applicable.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @side.setter
    def side(self, value: Side) -> None: ...

    auction_status: int
    """
    Venue-specific status code.

    Refer to the [venue-specific documentation](https://databento.com/docs/venues-and-datasets).

    """

    freeze_status: int
    """
    Venue-specific status code.

    Refer to the [venue-specific documentation](https://databento.com/docs/venues-and-datasets).

    """

    num_extensions: int
    """
    The number of times the halt period has been extended.

    """

    @property
    def unpaired_side(self) -> Side | str:
        """
        The side of the `unpaired_qty`. Will be **N**one when unused or not applicable.

        See [Side](https://databento.com/docs/conventions/common-fields-enums-types#side).

        Returns
        -------
        Side | str

        """

    @unpaired_side.setter
    def unpaired_side(self, value: Side) -> None: ...

    significant_imbalance: str
    """
    Venue-specific character code. For Nasdaq, contains the raw Price Variation Indicator.

    Refer to the [venue-specific documentation](https://databento.com/docs/venues-and-datasets).

    """

class StatMsg:
    """
    A statistics message. A catchall for various data disseminated by publishers. The
    `stat_type` indicates the statistic contained in the message.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        ts_recv: int,
        ts_ref: int,
        price: int,
        quantity: int,
        stat_type: StatType,
        sequence: int = 0,
        ts_in_delta: int = 0,
        channel_id: int | None = None,
        update_action: StatUpdateAction | None = None,
        stat_flags: int = 0,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    @property
    def pretty_ts_ref(self) -> dt.datetime | None:
        """
        The reference timestamp of the statistic value as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_ref: int
    """
    The reference timestamp of the statistic value expressed as the number of
    nanoseconds since the UNIX epoch. Will be `UNDEF_TIMESTAMP` when unused.

    """

    @property
    def pretty_price(self) -> float:
        """
        The value for price statistics as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The value for price statistics where every 1 unit corresponds to 1e-9, i.e.
    1/1,000,000,000 or 0.000000001. Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    quantity: int
    """
    The value for non-price statistics. Will be `UNDEF_STAT_QUANTITY`
    when unused.

    """

    sequence: int
    """
    The message sequence number assigned at the venue.

    """

    ts_in_delta: int
    """
    The matching-engine-sending timestamp expressed as the number of nanoseconds before
    `ts_recv`.

    See [ts_in_delta](https://databento.com/docs/conventions/common-fields-enums-types#ts-in-delta).

    """

    @property
    def stat_type(self) -> StatType | int:
        """
        The type of statistic value contained in the message. Refer to the
        `StatType` enum for possible variants.

        Returns
        -------
        StatType | int

        """

    @stat_type.setter
    def stat_type(self, value: StatType) -> None: ...

    channel_id: int
    """
    The channel ID assigned by Databento as an incrementing integer starting at zero.

    """

    @property
    def update_action(self) -> StatUpdateAction | int:
        """
        Indicates if the statistic is newly added (1) or deleted (2). (Deleted is only
        used with some stat types).

        Returns
        -------
        StatUpdateAction | int

        """

    @update_action.setter
    def update_action(self, value: StatUpdateAction) -> None: ...

    stat_flags: int
    """
    Additional flags associate with certain stat types.

    """

class ErrorMsg:
    """
    An error message from the Databento Live Subscription Gateway (LSG).

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        ts_event: int,
        err: str,
        is_last: bool = True,
        code: ErrorCode | None = None,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def err(self) -> str:
        """
        The error message.

        Returns
        -------
        str

        """

    @property
    def code(self) -> ErrorCode | int:
        """
        The error code. See the `ErrorCode` enum for possible values.

        Returns
        -------
        ErrorCode | int

        """

    @code.setter
    def code(self, value: ErrorCode) -> None: ...

    is_last: int
    """
    Sometimes multiple errors are sent together. This field will be non-zero for the
    last error.

    """

class SymbolMappingMsg:
    """
    A symbol mapping message from the live API which maps a symbol from one `SType` to
    another.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        stype_in: SType,
        stype_in_symbol: str,
        stype_out: SType,
        stype_out_symbol: str,
        start_ts: int,
        end_ts: int,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def stype_in(self) -> SType | int:
        """
        The input symbology type of `stype_in_symbol`.

        Returns
        -------
        SType | int

        """

    @stype_in.setter
    def stype_in(self, value: SType) -> None: ...
    @property
    def stype_in_symbol(self) -> str:
        """
        The input symbol.

        Returns
        -------
        str

        """

    @property
    def stype_out(self) -> SType | int:
        """
        The output symbology type of `stype_out_symbol`. Will always be `RAW_SYMBOL`.

        Returns
        -------
        SType | int

        """

    @stype_out.setter
    def stype_out(self, value: SType) -> None: ...
    @property
    def stype_out_symbol(self) -> str:
        """
        The output symbol.

        Returns
        -------
        str

        """

    @property
    def pretty_start_ts(self) -> dt.datetime | None:
        """
        The start of the mapping interval as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    start_ts: int
    """
    The start of the mapping interval expressed as the number of nanoseconds since
    the UNIX epoch.

    """

    @property
    def pretty_end_ts(self) -> dt.datetime | None:
        """
        The end of the mapping interval as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    end_ts: int
    """
    The end of the mapping interval expressed as the number of nanoseconds since
    the UNIX epoch.

    """

class SystemMsg:
    """
    A non-error message from the Databento Live Subscription Gateway (LSG). Also used
    for heartbeating.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self, ts_event: int, msg: str, code: SystemCode | None = None, ts_out: int = UNDEF_TIMESTAMP
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    def is_heartbeat(self) -> bool:
        """
        Return `true` if this message is a heartbeat, used to indicate the connection
        with the gateway is still open.

        Returns
        -------
        bool

        """

    @property
    def msg(self) -> str:
        """
        The message from the Databento gateway.

        Returns
        -------
        str

        """

    @property
    def code(self) -> SystemCode | int:
        """
        Type of system message. See the `SystemCode` enum for possible values.

        Returns
        -------
        SystemCode | int

        """

    @code.setter
    def code(self, value: SystemCode) -> None: ...

class ErrorMsgV1:
    """
    An error message from the Databento Live Subscription Gateway (LSG) in DBN version 1.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(self, ts_event: int, err: str, ts_out: int = UNDEF_TIMESTAMP) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def err(self) -> str:
        """
        The error message.

        Returns
        -------
        str

        """

class InstrumentDefMsgV1:
    """
    A definition of an instrument in DBN version 1. The record of the definition schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        ts_recv: int,
        min_price_increment: int,
        display_factor: int,
        expiration: int,
        activation: int,
        high_limit_price: int,
        low_limit_price: int,
        max_price_variation: int,
        trading_reference_price: int,
        unit_of_measure_qty: int,
        min_price_increment_amount: int,
        price_ratio: int,
        inst_attrib_value: int,
        underlying_id: int,
        raw_instrument_id: int,
        market_depth_implied: int,
        market_depth: int,
        market_segment_id: int,
        max_trade_vol: int,
        min_lot_size: int,
        min_lot_size_block: int,
        min_lot_size_round_lot: int,
        min_trade_vol: int,
        contract_multiplier: int,
        decay_quantity: int,
        original_contract_size: int,
        trading_reference_date: int,
        appl_id: int,
        maturity_year: int,
        decay_start_date: int,
        channel_id: int,
        currency: str,
        settl_currency: str,
        secsubtype: str,
        raw_symbol: str,
        group: str,
        exchange: str,
        asset: str,
        cfi: str,
        security_type: str,
        unit_of_measure: str,
        underlying: str,
        strike_price_currency: str,
        instrument_class: InstrumentClass,
        strike_price: int,
        match_algorithm: MatchAlgorithm,
        md_security_trading_status: int,
        main_fraction: int,
        price_display_format: int,
        settl_price_type: int,
        sub_fraction: int,
        underlying_product: int,
        security_update_action: SecurityUpdateAction,
        maturity_month: int,
        maturity_day: int,
        maturity_week: int,
        user_defined_instrument: UserDefinedInstrument,
        contract_multiplier_unit: int,
        flow_schedule_type: int,
        tick_rule: int,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    @property
    def pretty_min_price_increment(self) -> float:
        """
        The minimum constant tick as a float.

        Returns
        -------
        float

        See Also
        --------
        min_price_increment

        """
    min_price_increment: int
    """
    The minimum constant tick for the instrument where every 1 unit corresponds to 1e-9, i.e.
    1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_min_price_increment

    """

    @property
    def pretty_display_factor(self) -> float:
        """
        The display factor as a float.

        Returns
        -------
        float

        See Also
        --------
        display_factor

        """
    display_factor: int
    """
    The multiplier to convert the venue's display price to the conventional price where every
    1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_display_factor

    """

    @property
    def pretty_expiration(self) -> dt.datetime | None:
        """
        The last eligible trade time as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    expiration: int
    """
    The last eligible trade time expressed as the number of nanoseconds since the
    UNIX epoch.

    Will be `UNDEF_TIMESTAMP` when null, such as for equities. Some publishers
    only provide date-level granularity.

    """

    @property
    def pretty_activation(self) -> dt.datetime | None:
        """
        The time of instrument activation as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    activation: int
    """
    The time of instrument activation expressed as the number of nanoseconds since the
    UNIX epoch.

    Will be `UNDEF_TIMESTAMP` when null, such as for equities. Some publishers
    only provide date-level granularity.

    """

    @property
    def pretty_high_limit_price(self) -> float:
        """
        The high limit price as a float.

        Returns
        -------
        float

        See Also
        --------
        high_limit_price

        """
    high_limit_price: int
    """
    The allowable high limit price for the trading day where every 1 unit corresponds to
    1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_high_limit_price

    """

    @property
    def pretty_low_limit_price(self) -> float:
        """
        The low limit price as a float.

        Returns
        -------
        float

        See Also
        --------
        low_limit_price

        """
    low_limit_price: int
    """
    The allowable low limit price for the trading day where every 1 unit corresponds to
    1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_low_limit_price

    """

    @property
    def pretty_max_price_variation(self) -> float:
        """
        The differential value for price banding as a float.

        Returns
        -------
        float

        See Also
        --------
        max_price_variation

        """
    max_price_variation: int
    """
    The differential value for price banding where every 1 unit corresponds to 1e-9,
    i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_max_price_variation

    """

    @property
    def pretty_trading_reference_price(self) -> float:
        """
        The trading session settlement price as a float.

        Returns
        -------
        float

        See Also
        --------
        trading_reference_price

        """
    trading_reference_price: int
    """
    The trading session settlement price on `trading_reference_date`.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_trading_reference_price

    """

    @property
    def pretty_unit_of_measure_qty(self) -> float:
        """
        The contract size for each instrument as a float.

        Returns
        -------
        float

        See Also
        --------
        unit_of_measure_qty

        """
    unit_of_measure_qty: int
    """
    The contract size for each instrument, in combination with `unit_of_measure`, where every
    1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_unit_of_measure_qty

    """

    @property
    def pretty_min_price_increment_amount(self) -> float:
        """
        The min price increment amount as a float.

        Returns
        -------
        float

        See Also
        --------
        min_price_increment_amount

        """
    min_price_increment_amount: int
    """
    The minimum price increment amount disseminated by the venue where every 1 unit
    corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_min_price_increment_amount

    """

    @property
    def pretty_price_ratio(self) -> float:
        """
        The price ratio as a float.

        Returns
        -------
        float

        See Also
        --------
        price_ratio

        """
    price_ratio: int
    """
    The value used for price calculation in spread and leg pricing where every 1 unit
    corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_price_ratio

    """

    inst_attrib_value: int
    """
    Venue-specific instrument attributes.

    Refer to the [venue-specific documentation](https://databento.com/docs/venues-and-datasets).

    """

    underlying_id: int
    """
    The `instrument_id` of the first underlying instrument.

    See [Instrument identifiers](https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers).

    """

    raw_instrument_id: int
    """
    The instrument ID assigned by the publisher. May be the same as `instrument_id`.

    See [Instrument identifiers](https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers)

    """

    market_depth_implied: int
    """
    The implied book depth on the price level data feed.

    """

    market_depth: int
    """
    The (outright) book depth on the price level data feed.

    """

    market_segment_id: int
    """
    The market segment of the instrument.

    """

    max_trade_vol: int
    """
    The maximum trading volume for the instrument.

    """

    min_lot_size: int
    """
    The minimum order entry quantity for the instrument.

    """

    min_lot_size_block: int
    """
    The minimum quantity required for a block trade of the instrument.

    """

    min_lot_size_round_lot: int
    """
    The minimum quantity required for a round lot of the instrument. Multiples of this
    quantity are also round lots.

    """

    min_trade_vol: int
    """
    The minimum trading volume for the instrument.

    """

    contract_multiplier: int
    """
    The number of deliverables per instrument, i.e. peak days.

    """

    decay_quantity: int
    """
    The quantity that a contract will decay daily, after `decay_start_date` has been reached.

    """

    original_contract_size: int
    """
    The fixed contract value assigned to each instrument.

    """

    trading_reference_date: int
    """
    The trading session date corresponding to the settlement price in
    `trading_reference_price`, in number of days since the UNIX epoch.

    """

    appl_id: int
    """
    The channel ID assigned at the venue.

    """

    maturity_year: int
    """
    The calendar year reflected in the instrument symbol.

    """

    decay_start_date: int
    """
    The date at which a contract will begin to decay.

    """

    channel_id: int
    """
    The channel ID assigned by Databento as an incrementing integer starting at zero.

    """

    @property
    def currency(self) -> str:
        """
        The currency used for price fields.

        Returns
        -------
        str

        """

    @property
    def settl_currency(self) -> str:
        """
        The currency used for settlement, if different from `currency`.

        Returns
        -------
        str

        """

    @property
    def secsubtype(self) -> str:
        """
        The strategy type of the spread.

        Returns
        -------
        str

        """

    @property
    def raw_symbol(self) -> str:
        """
        The instrument raw symbol assigned by the publisher.

        Returns
        -------
        str

        """

    @property
    def group(self) -> str:
        """
        The security group code of the instrument.

        Returns
        -------
        str

        """

    @property
    def exchange(self) -> str:
        """
        The exchange used to identify the instrument.

        Returns
        -------
        str

        """

    @property
    def asset(self) -> str:
        """
        The underlying asset code (product code) of the instrument.

        Returns
        -------
        str

        """

    @property
    def cfi(self) -> str:
        """
        The ISO standard instrument categorization code.

        Returns
        -------
        str

        """

    @property
    def security_type(self) -> str:
        """
        The security type of the instrument, e.g. FUT for future or future spread.

        See [Security type](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#security-type).

        Returns
        -------
        str

        """

    @property
    def unit_of_measure(self) -> str:
        """
        The unit of measure for the instrument’s original contract size, e.g. USD or LBS.

        Returns
        -------
        str

        """

    @property
    def underlying(self) -> str:
        """
        The symbol of the first underlying instrument.

        Returns
        -------
        str

        """

    @property
    def strike_price_currency(self) -> str:
        """
        The currency of `strike_price`.

        Returns
        -------
        str

        """

    @property
    def instrument_class(self) -> InstrumentClass | str:
        """
        The classification of the instrument.

        See [Instrument class](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#instrument-class).

        Returns
        -------
        InstrumentClass | str

        """

    @instrument_class.setter
    def instrument_class(self, value: InstrumentClass) -> None: ...
    @property
    def pretty_strike_price(self) -> float:
        """
        The strike price as a float.

        Returns
        -------
        float

        See Also
        --------
        strike_price

        """
    strike_price: int
    """
    The strike price of the option where every 1 unit corresponds to 1e-9, i.e.
    1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_strike_price

    """

    @property
    def match_algorithm(self) -> MatchAlgorithm | str:
        """
        The matching algorithm used for the instrument, typically **F**IFO.

        See [Matching algorithm](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#matching-algorithm).

        Returns
        -------
        MatchAlgorithm | str

        """

    @match_algorithm.setter
    def match_algorithm(self, value: MatchAlgorithm) -> None: ...

    md_security_trading_status: int
    """
    The current trading state of the instrument.

    """

    main_fraction: int
    """
    The price denominator of the main fraction.

    """

    price_display_format: int
    """
    The number of digits to the right of the tick mark, to display fractional prices.

    """

    settl_price_type: int
    """
    The type indicators for the settlement price, as a bitmap.

    """

    sub_fraction: int
    """
    The price denominator of the sub fraction.

    """

    underlying_product: int
    """
    The product complex of the instrument.

    """

    security_update_action: SecurityUpdateAction
    """
    Indicates if the instrument definition has been added, modified, or deleted.

    """

    maturity_month: int
    """
    The calendar month reflected in the instrument symbol.

    """

    maturity_day: int
    """
    The calendar day reflected in the instrument symbol, or 0.

    """

    maturity_week: int
    """
    The calendar week reflected in the instrument symbol, or 0.

    """

    user_defined_instrument: UserDefinedInstrument
    """
    Indicates if the instrument is user defined: **Y**es or **N**o.

    """

    contract_multiplier_unit: int
    """
    The type of `contract_multiplier`. Either `1` for hours, or `2` for days.

    """

    flow_schedule_type: int
    """
    The schedule for delivering electricity.

    """

    tick_rule: int
    """
    The tick rule of the spread.

    """

class StatMsgV1:
    """
    A statistics message in DBN versions 1 and 2. A catchall for various data disseminated
    by publishers. The `stat_type` indicates the statistic contained in the message.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        ts_recv: int,
        ts_ref: int,
        price: int,
        quantity: int,
        stat_type: StatType,
        sequence: int = 0,
        ts_in_delta: int = 0,
        channel_id: int | None = None,
        update_action: StatUpdateAction | None = None,
        stat_flags: int = 0,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    @property
    def pretty_ts_ref(self) -> dt.datetime | None:
        """
        The reference timestamp of the statistic value as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_ref: int
    """
    The reference timestamp of the statistic value expressed as the number of
    nanoseconds since the UNIX epoch. Will be `UNDEF_TIMESTAMP` when unused.

    """

    @property
    def pretty_price(self) -> float:
        """
        The value for price statistics as a float.

        Returns
        -------
        float

        See Also
        --------
        price

        """
    price: int
    """
    The value for price statistics where every 1 unit corresponds to 1e-9, i.e.
    1/1,000,000,000 or 0.000000001. Will be `UNDEF_PRICE` when unused.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_price

    """

    quantity: int
    """
    The value for non-price statistics. Will be `UNDEF_STAT_QUANTITY`
    when unused.

    """

    sequence: int
    """
    The message sequence number assigned at the venue.

    """

    ts_in_delta: int
    """
    The matching-engine-sending timestamp expressed as the number of nanoseconds before
    `ts_recv`.

    See [ts_in_delta](https://databento.com/docs/conventions/common-fields-enums-types#ts-in-delta).

    """

    @property
    def stat_type(self) -> StatType | int:
        """
        The type of statistic value contained in the message. Refer to the
        `StatType` enum for possible variants.

        Returns
        -------
        StatType | int

        """

    @stat_type.setter
    def stat_type(self, value: StatType) -> None: ...

    channel_id: int
    """
    The channel ID assigned by Databento as an incrementing integer starting at zero.

    """

    @property
    def update_action(self) -> StatUpdateAction | int:
        """
        Indicates if the statistic is newly added (1) or deleted (2). (Deleted is only
        used with some stat types).

        Returns
        -------
        StatUpdateAction | int

        """

    @update_action.setter
    def update_action(self, value: StatUpdateAction) -> None: ...

    stat_flags: int
    """
    Additional flags associate with certain stat types.

    """

class SymbolMappingMsgV1:
    """
    A symbol mapping message from the live API in DBN version 1.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        stype_in_symbol: str,
        stype_out_symbol: str,
        start_ts: int,
        end_ts: int,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def stype_in_symbol(self) -> str:
        """
        The input symbol.

        Returns
        -------
        str

        """

    @property
    def stype_out_symbol(self) -> str:
        """
        The output symbol.

        Returns
        -------
        str

        """

    @property
    def pretty_start_ts(self) -> dt.datetime | None:
        """
        The start of the mapping interval as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    start_ts: int
    """
    The start of the mapping interval expressed as the number of nanoseconds since
    the UNIX epoch.

    """

    @property
    def pretty_end_ts(self) -> dt.datetime | None:
        """
        The end of the mapping interval as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    end_ts: int
    """
    The end of the mapping interval expressed as the number of nanoseconds since
    the UNIX epoch.

    """

class SystemMsgV1:
    """
    A non-error message from the Databento Live Subscription Gateway (LSG) in DBN version 1.
    Also used for heartbeating.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(self, ts_event: int, msg: str, ts_out: int = UNDEF_TIMESTAMP) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    def is_heartbeat(self) -> bool:
        """
        Return `true` if this message is a heartbeat, used to indicate the connection
        with the gateway is still open.

        Returns
        -------
        bool

        """

    @property
    def msg(self) -> str:
        """
        The message from the Databento gateway.

        Returns
        -------
        str

        """

class InstrumentDefMsgV2:
    """
    A definition of an instrument in DBN version 2. The record of the definition schema.

    """

    size_hint: ClassVar[int]
    _dtypes: ClassVar[list[tuple[str, str]]]
    _hidden_fields: ClassVar[list[str]]
    _price_fields: ClassVar[list[str]]
    _ordered_fields: ClassVar[list[str]]
    _timestamp_fields: ClassVar[list[str]]

    def __init__(
        self,
        publisher_id: int,
        instrument_id: int,
        ts_event: int,
        ts_recv: int,
        min_price_increment: int,
        display_factor: int,
        expiration: int,
        activation: int,
        high_limit_price: int,
        low_limit_price: int,
        max_price_variation: int,
        trading_reference_price: int,
        unit_of_measure_qty: int,
        min_price_increment_amount: int,
        price_ratio: int,
        strike_price: int,
        inst_attrib_value: int,
        underlying_id: int,
        raw_instrument_id: int,
        market_depth_implied: int,
        market_depth: int,
        market_segment_id: int,
        max_trade_vol: int,
        min_lot_size: int,
        min_lot_size_block: int,
        min_lot_size_round_lot: int,
        min_trade_vol: int,
        contract_multiplier: int,
        decay_quantity: int,
        original_contract_size: int,
        trading_reference_date: int,
        appl_id: int,
        maturity_year: int,
        decay_start_date: int,
        channel_id: int,
        currency: str,
        settl_currency: str,
        secsubtype: str,
        raw_symbol: str,
        group: str,
        exchange: str,
        asset: str,
        cfi: str,
        security_type: str,
        unit_of_measure: str,
        underlying: str,
        strike_price_currency: str,
        instrument_class: InstrumentClass,
        match_algorithm: MatchAlgorithm,
        md_security_trading_status: int,
        main_fraction: int,
        price_display_format: int,
        settl_price_type: int,
        sub_fraction: int,
        underlying_product: int,
        security_update_action: SecurityUpdateAction,
        maturity_month: int,
        maturity_day: int,
        maturity_week: int,
        user_defined_instrument: UserDefinedInstrument,
        contract_multiplier_unit: int,
        flow_schedule_type: int,
        tick_rule: int,
        ts_out: int = UNDEF_TIMESTAMP,
    ) -> None: ...
    def __bytes__(self) -> bytes: ...
    def record_size(self) -> int:
        """
        Return the size of the record in bytes.

        Returns
        -------
        int

        See Also
        --------
        size_hint

        """

    @property
    def rtype(self) -> RType:
        """
        The record type.

        Returns
        -------
        RType

        """
    publisher_id: int
    """
    The publisher ID assigned by Databento, which denotes the dataset and venue.

    See `Publishers` https://databento.com/docs/conventions/common-fields-enums-types#publishers-datasets-and-venues.

    """

    instrument_id: int
    """
    The numeric instrument ID.

    See `Instrument identifiers` https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers.

    """

    @property
    def ts_index(self) -> int:
        """
        The raw primary timestamp for the record as the number of nanoseconds since the
        UNIX epoch. For records that define a `ts_recv` and `ts_event`, this method will
        return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        The primary timestamp for the record as the expressed as a datetime or a
        `pandas.Timestamp`, if available. For records that define a `ts_recv` and `ts_event`,
        this method will return the appropriate timestamp for indexing based on the record's type.

        This timestamp should be used for sorting records as well as indexing into any
        symbology data structure.

        See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.
        See `ts_recv` https://databento.com/docs/conventions/common-fields-enums-types#ts-recv.

        Returns
        -------
        datetime.datetime

        """

    @property
    def pretty_ts_event(self) -> dt.datetime | None:
        """
        The matching-engine-received timestamp expressed as a
        datetime or a `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_event: int
    """
    The matching-engine-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See `ts_event` https://databento.com/docs/conventions/common-fields-enums-types#ts-event.

    """

    ts_out: int
    """
    The live gateway send timestamp expressed as the number of nanoseconds since the
    UNIX epoch. Returns `UNDEF_TIMESTAMP` when not set.

    See `ts_out` https://databento.com/docs/conventions/common-fields-enums-types#ts-out.

    """

    @property
    def pretty_ts_out(self) -> dt.datetime | None:
        """
        The live gateway send timestamp as a datetime or
        `pandas.Timestamp`, if available. Returns `None` when `ts_out` is not set.

        Returns
        -------
        datetime.datetime | None

        """

    @property
    def pretty_ts_recv(self) -> dt.datetime | None:
        """
        The capture-server-received timestamp as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    ts_recv: int
    """
    The capture-server-received timestamp expressed as the number of nanoseconds
    since the UNIX epoch.

    See [ts_recv](https://databento.com/docs/conventions/common-fields-enums-types#ts-recv).

    """

    @property
    def pretty_min_price_increment(self) -> float:
        """
        The minimum constant tick as a float.

        Returns
        -------
        float

        See Also
        --------
        min_price_increment

        """
    min_price_increment: int
    """
    The minimum constant tick for the instrument where every 1 unit corresponds to 1e-9, i.e.
    1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_min_price_increment

    """

    @property
    def pretty_display_factor(self) -> float:
        """
        The display factor as a float.

        Returns
        -------
        float

        See Also
        --------
        display_factor

        """
    display_factor: int
    """
    The multiplier to convert the venue's display price to the conventional price where every
    1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_display_factor

    """

    @property
    def pretty_expiration(self) -> dt.datetime | None:
        """
        The last eligible trade time as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    expiration: int
    """
    The last eligible trade time expressed as the number of nanoseconds since the
    UNIX epoch.

    Will be `UNDEF_TIMESTAMP` when null, such as for equities. Some publishers
    only provide date-level granularity.

    """

    @property
    def pretty_activation(self) -> dt.datetime | None:
        """
        The time of instrument activation as a datetime or
        `pandas.Timestamp`, if available.

        Returns
        -------
        datetime.datetime

        """
    activation: int
    """
    The time of instrument activation expressed as the number of nanoseconds since the
    UNIX epoch.

    Will be `UNDEF_TIMESTAMP` when null, such as for equities. Some publishers
    only provide date-level granularity.

    """

    @property
    def pretty_high_limit_price(self) -> float:
        """
        The high limit price as a float.

        Returns
        -------
        float

        See Also
        --------
        high_limit_price

        """
    high_limit_price: int
    """
    The allowable high limit price for the trading day where every 1 unit corresponds to
    1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_high_limit_price

    """

    @property
    def pretty_low_limit_price(self) -> float:
        """
        The low limit price as a float.

        Returns
        -------
        float

        See Also
        --------
        low_limit_price

        """
    low_limit_price: int
    """
    The allowable low limit price for the trading day where every 1 unit corresponds to
    1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_low_limit_price

    """

    @property
    def pretty_max_price_variation(self) -> float:
        """
        The differential value for price banding as a float.

        Returns
        -------
        float

        See Also
        --------
        max_price_variation

        """
    max_price_variation: int
    """
    The differential value for price banding where every 1 unit corresponds to 1e-9,
    i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_max_price_variation

    """

    @property
    def pretty_trading_reference_price(self) -> float:
        """
        The trading session settlement price as a float.

        Returns
        -------
        float

        See Also
        --------
        trading_reference_price

        """
    trading_reference_price: int
    """
    The trading session settlement price on `trading_reference_date`.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_trading_reference_price

    """

    @property
    def pretty_unit_of_measure_qty(self) -> float:
        """
        The contract size for each instrument as a float.

        Returns
        -------
        float

        See Also
        --------
        unit_of_measure_qty

        """
    unit_of_measure_qty: int
    """
    The contract size for each instrument, in combination with `unit_of_measure`, where every
    1 unit corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_unit_of_measure_qty

    """

    @property
    def pretty_min_price_increment_amount(self) -> float:
        """
        The min price increment amount as a float.

        Returns
        -------
        float

        See Also
        --------
        min_price_increment_amount

        """
    min_price_increment_amount: int
    """
    The minimum price increment amount disseminated by the venue where every 1 unit
    corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_min_price_increment_amount

    """

    @property
    def pretty_price_ratio(self) -> float:
        """
        The price ratio as a float.

        Returns
        -------
        float

        See Also
        --------
        price_ratio

        """
    price_ratio: int
    """
    The value used for price calculation in spread and leg pricing where every 1 unit
    corresponds to 1e-9, i.e. 1/1,000,000,000 or 0.000000001.

    See Also: pretty_price_ratio

    """

    @property
    def pretty_strike_price(self) -> float:
        """
        The strike price as a float.

        Returns
        -------
        float

        See Also
        --------
        strike_price

        """
    strike_price: int
    """
    The strike price of the option where every 1 unit corresponds to 1e-9, i.e.
    1/1,000,000,000 or 0.000000001.

    See [Prices](https://databento.com/docs/conventions/common-fields-enums-types#prices).

    See Also: pretty_strike_price

    """

    inst_attrib_value: int
    """
    Venue-specific instrument attributes.

    Refer to the [venue-specific documentation](https://databento.com/docs/venues-and-datasets).

    """

    underlying_id: int
    """
    The `instrument_id` of the first underlying instrument.

    See [Instrument identifiers](https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers).

    """

    raw_instrument_id: int
    """
    The instrument ID assigned by the publisher. May be the same as `instrument_id`.

    See [Instrument identifiers](https://databento.com/docs/conventions/common-fields-enums-types#instrument-identifiers)

    """

    market_depth_implied: int
    """
    The implied book depth on the price level data feed.

    """

    market_depth: int
    """
    The (outright) book depth on the price level data feed.

    """

    market_segment_id: int
    """
    The market segment of the instrument.

    """

    max_trade_vol: int
    """
    The maximum trading volume for the instrument.

    """

    min_lot_size: int
    """
    The minimum order entry quantity for the instrument.

    """

    min_lot_size_block: int
    """
    The minimum quantity required for a block trade of the instrument.

    """

    min_lot_size_round_lot: int
    """
    The minimum quantity required for a round lot of the instrument. Multiples of this
    quantity are also round lots.

    """

    min_trade_vol: int
    """
    The minimum trading volume for the instrument.

    """

    contract_multiplier: int
    """
    The number of deliverables per instrument, i.e. peak days.

    """

    decay_quantity: int
    """
    The quantity that a contract will decay daily, after `decay_start_date` has been reached.

    """

    original_contract_size: int
    """
    The fixed contract value assigned to each instrument.

    """

    trading_reference_date: int
    """
    The trading session date corresponding to the settlement price in
    `trading_reference_price`, in number of days since the UNIX epoch.

    """

    appl_id: int
    """
    The channel ID assigned at the venue.

    """

    maturity_year: int
    """
    The calendar year reflected in the instrument symbol.

    """

    decay_start_date: int
    """
    The date at which a contract will begin to decay.

    """

    channel_id: int
    """
    The channel ID assigned by Databento as an incrementing integer starting at zero.

    """

    @property
    def currency(self) -> str:
        """
        The currency used for price fields.

        Returns
        -------
        str

        """

    @property
    def settl_currency(self) -> str:
        """
        The currency used for settlement, if different from `currency`.

        Returns
        -------
        str

        """

    @property
    def secsubtype(self) -> str:
        """
        The strategy type of the spread.

        Returns
        -------
        str

        """

    @property
    def raw_symbol(self) -> str:
        """
        The instrument raw symbol assigned by the publisher.

        Returns
        -------
        str

        """

    @property
    def group(self) -> str:
        """
        The security group code of the instrument.

        Returns
        -------
        str

        """

    @property
    def exchange(self) -> str:
        """
        The exchange used to identify the instrument.

        Returns
        -------
        str

        """

    @property
    def asset(self) -> str:
        """
        The underlying asset code (product code) of the instrument.

        Returns
        -------
        str

        """

    @property
    def cfi(self) -> str:
        """
        The ISO standard instrument categorization code.

        Returns
        -------
        str

        """

    @property
    def security_type(self) -> str:
        """
        The security type of the instrument, e.g. FUT for future or future spread.

        See [Security type](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#security-type).

        Returns
        -------
        str

        """

    @property
    def unit_of_measure(self) -> str:
        """
        The unit of measure for the instrument’s original contract size, e.g. USD or LBS.

        Returns
        -------
        str

        """

    @property
    def underlying(self) -> str:
        """
        The symbol of the first underlying instrument.

        Returns
        -------
        str

        """

    @property
    def strike_price_currency(self) -> str:
        """
        The currency of `strike_price`.

        Returns
        -------
        str

        """

    @property
    def instrument_class(self) -> InstrumentClass | str:
        """
        The classification of the instrument.

        See [Instrument class](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#instrument-class).

        Returns
        -------
        InstrumentClass | str

        """

    @instrument_class.setter
    def instrument_class(self, value: InstrumentClass) -> None: ...
    @property
    def match_algorithm(self) -> MatchAlgorithm | str:
        """
        The matching algorithm used for the instrument, typically **F**IFO.

        See [Matching algorithm](https://databento.com/docs/schemas-and-data-formats/instrument-definitions#matching-algorithm).

        Returns
        -------
        MatchAlgorithm | str

        """

    @match_algorithm.setter
    def match_algorithm(self, value: MatchAlgorithm) -> None: ...

    md_security_trading_status: int
    """
    The current trading state of the instrument.

    """

    main_fraction: int
    """
    The price denominator of the main fraction.

    """

    price_display_format: int
    """
    The number of digits to the right of the tick mark, to display fractional prices.

    """

    settl_price_type: int
    """
    The type indicators for the settlement price, as a bitmap.

    """

    sub_fraction: int
    """
    The price denominator of the sub fraction.

    """

    underlying_product: int
    """
    The product complex of the instrument.

    """

    @property
    def security_update_action(self) -> SecurityUpdateAction | str:
        """
        Indicates if the instrument definition has been added, modified, or deleted.

        Returns
        -------
        SecurityUpdateAction | str

        """

    @security_update_action.setter
    def security_update_action(self, value: SecurityUpdateAction) -> None: ...

    maturity_month: int
    """
    The calendar month reflected in the instrument symbol.

    """

    maturity_day: int
    """
    The calendar day reflected in the instrument symbol, or 0.

    """

    maturity_week: int
    """
    The calendar week reflected in the instrument symbol, or 0.

    """

    user_defined_instrument: UserDefinedInstrument
    """
    Indicates if the instrument is user defined: **Y**es or **N**o.

    """

    contract_multiplier_unit: int
    """
    The type of `contract_multiplier`. Either `1` for hours, or `2` for days.

    """

    flow_schedule_type: int
    """
    The schedule for delivering electricity.

    """

    tick_rule: int
    """
    The tick rule of the spread.

    """

class RecordV4:
    """
    A DBN version 4 record.

    Has an attribute for every field in the field registry. An attribute returns
    `None` if the record doesn't contain the field.
    """

    @property
    def rtype(self) -> RType | int: ...
    @property
    def publisher_id(self) -> int: ...
    @property
    def instrument_id(self) -> int: ...
    @property
    def ts_event(self) -> int: ...
    @property
    def pretty_ts_event(self) -> dt.datetime | None: ...
    @property
    def ts_index(self) -> int:
        """
        The record's index timestamp as the number of nanoseconds since the UNIX epoch:
        `ts_recv` or `ts_event`, depending on the record type. Records of an rtype
        without a compiled struct use `ts_event`.

        Sort records and resolve their symbols by this timestamp.

        Returns
        -------
        int

        """

    @property
    def pretty_ts_index(self) -> dt.datetime | None:
        """
        `ts_index` as a `pandas.Timestamp` if pandas is installed, otherwise as a
        datetime.

        Returns
        -------
        datetime.datetime | None

        """

    def record_size(self) -> int:
        """
        Return the size of the record in bytes, including its extension fields.

        Returns
        -------
        int

        """

    @property
    def price(self) -> int | None: ...
    @property
    def pretty_price(self) -> float | None: ...
    @property
    def size(self) -> int | None: ...
    @property
    def action(self) -> Action | str | None: ...
    @property
    def side(self) -> Side | str | None: ...
    @property
    def flags(self) -> int | None: ...
    @property
    def depth(self) -> int | None: ...
    @property
    def ts_recv(self) -> int | None: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def ts_in_delta(self) -> int | None: ...
    @property
    def sequence(self) -> int | None: ...
    @property
    def order_id(self) -> int | None: ...
    @property
    def trade_condition(self) -> str | None: ...
    @property
    def channel_id(self) -> int | None: ...
    @property
    def bid_px(self) -> int | None: ...
    @property
    def pretty_bid_px(self) -> float | None: ...
    @property
    def ask_px(self) -> int | None: ...
    @property
    def pretty_ask_px(self) -> float | None: ...
    @property
    def bid_sz(self) -> int | None: ...
    @property
    def ask_sz(self) -> int | None: ...
    @property
    def bid_ct(self) -> int | None: ...
    @property
    def ask_ct(self) -> int | None: ...
    @property
    def bid_pb(self) -> int | None: ...
    @property
    def ask_pb(self) -> int | None: ...
    @property
    def open(self) -> int | None: ...
    @property
    def pretty_open(self) -> float | None: ...
    @property
    def high(self) -> int | None: ...
    @property
    def pretty_high(self) -> float | None: ...
    @property
    def low(self) -> int | None: ...
    @property
    def pretty_low(self) -> float | None: ...
    @property
    def close(self) -> int | None: ...
    @property
    def pretty_close(self) -> float | None: ...
    @property
    def volume(self) -> int | None: ...
    @property
    def status_action(self) -> StatusAction | int | None: ...
    @property
    def reason(self) -> StatusReason | int | None: ...
    @property
    def trading_event(self) -> TradingEvent | int | None: ...
    @property
    def is_trading(self) -> TriState | str | None: ...
    @property
    def is_quoting(self) -> TriState | str | None: ...
    @property
    def is_short_sell_restricted(self) -> TriState | str | None: ...
    @property
    def raw_symbol(self) -> str | None: ...
    @property
    def min_price_increment(self) -> int | None: ...
    @property
    def pretty_min_price_increment(self) -> float | None: ...
    @property
    def display_factor(self) -> int | None: ...
    @property
    def pretty_display_factor(self) -> float | None: ...
    @property
    def raw_instrument_id(self) -> int | None: ...
    @property
    def min_lot_size_round_lot(self) -> int | None: ...
    @property
    def security_update_action(self) -> SecurityUpdateAction | str | None: ...
    @property
    def instrument_class(self) -> InstrumentClass | str | None: ...
    @property
    def match_algorithm(self) -> MatchAlgorithm | str | None: ...
    @property
    def ref_price(self) -> int | None: ...
    @property
    def pretty_ref_price(self) -> float | None: ...
    @property
    def auct_interest_clr_price(self) -> int | None: ...
    @property
    def pretty_auct_interest_clr_price(self) -> float | None: ...
    @property
    def cont_book_clr_price(self) -> int | None: ...
    @property
    def pretty_cont_book_clr_price(self) -> float | None: ...
    @property
    def total_imbalance_qty(self) -> int | None: ...
    @property
    def paired_qty(self) -> int | None: ...
    @property
    def auction_type(self) -> str | None: ...
    @property
    def ts_ref(self) -> int | None: ...
    @property
    def pretty_ts_ref(self) -> dt.datetime | None: ...
    @property
    def quantity(self) -> int | None: ...
    @property
    def stat_type(self) -> StatType | int | None: ...
    @property
    def update_action(self) -> StatUpdateAction | int | None: ...
    @property
    def stat_flags(self) -> int | None: ...
    @property
    def subscription_id(self) -> int | None: ...
    @property
    def schema(self) -> Schema | int | None: ...
    @property
    def err(self) -> str | None: ...
    @property
    def error_code(self) -> ErrorCode | int | None: ...
    @property
    def is_last(self) -> int | None: ...
    @property
    def msg(self) -> str | None: ...
    @property
    def system_code(self) -> SystemCode | int | None: ...
    @property
    def stype_in(self) -> SType | int | None: ...
    @property
    def stype_out(self) -> SType | int | None: ...
    @property
    def stype_in_symbol(self) -> str | None: ...
    @property
    def stype_out_symbol(self) -> str | None: ...
    @property
    def start_ts(self) -> int | None: ...
    @property
    def pretty_start_ts(self) -> dt.datetime | None: ...
    @property
    def end_ts(self) -> int | None: ...
    @property
    def pretty_end_ts(self) -> dt.datetime | None: ...
    @property
    def ts_out(self) -> int | None: ...
    @property
    def pretty_ts_out(self) -> dt.datetime | None: ...
    @property
    def expiration(self) -> int | None: ...
    @property
    def pretty_expiration(self) -> dt.datetime | None: ...
    @property
    def activation(self) -> int | None: ...
    @property
    def pretty_activation(self) -> dt.datetime | None: ...
    @property
    def high_limit_price(self) -> int | None: ...
    @property
    def pretty_high_limit_price(self) -> float | None: ...
    @property
    def low_limit_price(self) -> int | None: ...
    @property
    def pretty_low_limit_price(self) -> float | None: ...
    @property
    def max_price_variation(self) -> int | None: ...
    @property
    def pretty_max_price_variation(self) -> float | None: ...
    @property
    def unit_of_measure_qty(self) -> int | None: ...
    @property
    def pretty_unit_of_measure_qty(self) -> float | None: ...
    @property
    def min_price_increment_amount(self) -> int | None: ...
    @property
    def pretty_min_price_increment_amount(self) -> float | None: ...
    @property
    def price_ratio(self) -> int | None: ...
    @property
    def pretty_price_ratio(self) -> float | None: ...
    @property
    def strike_price(self) -> int | None: ...
    @property
    def pretty_strike_price(self) -> float | None: ...
    @property
    def leg_price(self) -> int | None: ...
    @property
    def pretty_leg_price(self) -> float | None: ...
    @property
    def leg_delta(self) -> int | None: ...
    @property
    def pretty_leg_delta(self) -> float | None: ...
    @property
    def inst_attrib_value(self) -> int | None: ...
    @property
    def underlying_id(self) -> int | None: ...
    @property
    def market_depth_implied(self) -> int | None: ...
    @property
    def market_depth(self) -> int | None: ...
    @property
    def market_segment_id(self) -> int | None: ...
    @property
    def max_trade_vol(self) -> int | None: ...
    @property
    def min_lot_size(self) -> int | None: ...
    @property
    def min_lot_size_block(self) -> int | None: ...
    @property
    def min_trade_vol(self) -> int | None: ...
    @property
    def contract_multiplier(self) -> int | None: ...
    @property
    def decay_quantity(self) -> int | None: ...
    @property
    def original_contract_size(self) -> int | None: ...
    @property
    def leg_instrument_id(self) -> int | None: ...
    @property
    def leg_ratio_price_numerator(self) -> int | None: ...
    @property
    def leg_ratio_price_denominator(self) -> int | None: ...
    @property
    def leg_ratio_qty_numerator(self) -> int | None: ...
    @property
    def leg_ratio_qty_denominator(self) -> int | None: ...
    @property
    def leg_underlying_id(self) -> int | None: ...
    @property
    def appl_id(self) -> int | None: ...
    @property
    def maturity_year(self) -> int | None: ...
    @property
    def decay_start_date(self) -> int | None: ...
    @property
    def leg_count(self) -> int | None: ...
    @property
    def leg_index(self) -> int | None: ...
    @property
    def currency(self) -> str | None: ...
    @property
    def settl_currency(self) -> str | None: ...
    @property
    def secsubtype(self) -> str | None: ...
    @property
    def group(self) -> str | None: ...
    @property
    def exchange(self) -> str | None: ...
    @property
    def asset(self) -> str | None: ...
    @property
    def cfi(self) -> str | None: ...
    @property
    def security_type(self) -> str | None: ...
    @property
    def unit_of_measure(self) -> str | None: ...
    @property
    def underlying(self) -> str | None: ...
    @property
    def strike_price_currency(self) -> str | None: ...
    @property
    def leg_raw_symbol(self) -> str | None: ...
    @property
    def main_fraction(self) -> int | None: ...
    @property
    def price_display_format(self) -> int | None: ...
    @property
    def sub_fraction(self) -> int | None: ...
    @property
    def underlying_product(self) -> int | None: ...
    @property
    def maturity_month(self) -> int | None: ...
    @property
    def maturity_day(self) -> int | None: ...
    @property
    def maturity_week(self) -> int | None: ...
    @property
    def user_defined_instrument(self) -> UserDefinedInstrument | str | None: ...
    @property
    def contract_multiplier_unit(self) -> int | None: ...
    @property
    def flow_schedule_type(self) -> int | None: ...
    @property
    def tick_rule(self) -> int | None: ...
    @property
    def leg_instrument_class(self) -> InstrumentClass | str | None: ...
    @property
    def leg_side(self) -> Side | str | None: ...
    @property
    def trading_reference_price(self) -> int | None: ...
    @property
    def pretty_trading_reference_price(self) -> float | None: ...
    @property
    def trading_reference_date(self) -> int | None: ...
    @property
    def md_security_trading_status(self) -> int | None: ...
    @property
    def settl_price_type(self) -> int | None: ...
    @property
    def auction_time(self) -> int | None: ...
    @property
    def pretty_auction_time(self) -> dt.datetime | None: ...
    @property
    def ssr_filling_price(self) -> int | None: ...
    @property
    def pretty_ssr_filling_price(self) -> float | None: ...
    @property
    def ind_match_price(self) -> int | None: ...
    @property
    def pretty_ind_match_price(self) -> float | None: ...
    @property
    def upper_collar(self) -> int | None: ...
    @property
    def pretty_upper_collar(self) -> float | None: ...
    @property
    def lower_collar(self) -> int | None: ...
    @property
    def pretty_lower_collar(self) -> float | None: ...
    @property
    def market_imbalance_qty(self) -> int | None: ...
    @property
    def unpaired_qty(self) -> int | None: ...
    @property
    def auction_status(self) -> int | None: ...
    @property
    def freeze_status(self) -> int | None: ...
    @property
    def num_extensions(self) -> int | None: ...
    @property
    def unpaired_side(self) -> Side | str | None: ...
    @property
    def significant_imbalance(self) -> str | None: ...
    @property
    def trade_id(self) -> int | None: ...
    @property
    def ref_date(self) -> int | None: ...
    @property
    def pretty_ref_date(self) -> dt.date | None: ...
    def to_dict(
        self,
        pretty: bool = False,
    ) -> dict[str, int | float | str | dt.datetime | dt.date | None]:
        """
        Return every field the record's stream declares, by the names the CSV encoder
        gives its columns. Enums and flags are their raw values.

        Parameters
        ----------
        pretty : bool, default False
            Whether to convert prices to floats, timestamps to datetimes, and day
            counts to dates.

        Returns
        -------
        dict[str, int | float | str | dt.datetime | dt.date | None]

        """

    def __bytes__(self) -> bytes: ...

class MBOMsgV4(RecordV4):
    """
    A market-by-order (MBO) tick message. The record of the MBO schema.

    """

    @property
    def order_id(self) -> int: ...
    @property
    def price(self) -> int: ...
    @property
    def pretty_price(self) -> float: ...
    @property
    def size(self) -> int: ...
    @property
    def flags(self) -> int: ...
    @property
    def channel_id(self) -> int: ...
    @property
    def action(self) -> Action | str: ...
    @property
    def side(self) -> Side | str: ...
    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def ts_in_delta(self) -> int: ...
    @property
    def sequence(self) -> int: ...

class TradeMsgV4(RecordV4):
    """
    Market-by-price implementation with a book depth of 0. Equivalent to MBP-0. The record of the Trades schema.

    """

    @property
    def price(self) -> int: ...
    @property
    def pretty_price(self) -> float: ...
    @property
    def size(self) -> int: ...
    @property
    def action(self) -> Action | str: ...
    @property
    def side(self) -> Side | str: ...
    @property
    def flags(self) -> int: ...
    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def ts_in_delta(self) -> int: ...
    @property
    def sequence(self) -> int: ...

class MBP1MsgV4(RecordV4):
    """
    Market-by-price implementation with a known book depth of 1. The record of the MBP-1
    and TBBO schemas.

    """

    @property
    def price(self) -> int: ...
    @property
    def pretty_price(self) -> float: ...
    @property
    def size(self) -> int: ...
    @property
    def action(self) -> Action | str: ...
    @property
    def side(self) -> Side | str: ...
    @property
    def flags(self) -> int: ...
    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def ts_in_delta(self) -> int: ...
    @property
    def sequence(self) -> int: ...
    @property
    def bid_px_00(self) -> int: ...
    @property
    def pretty_bid_px_00(self) -> float: ...
    @property
    def ask_px_00(self) -> int: ...
    @property
    def pretty_ask_px_00(self) -> float: ...
    @property
    def bid_sz_00(self) -> int: ...
    @property
    def ask_sz_00(self) -> int: ...
    @property
    def bid_ct_00(self) -> int: ...
    @property
    def ask_ct_00(self) -> int: ...

class MBP10MsgV4(RecordV4):
    """
    Market-by-price implementation with a known book depth of 10. The record of the MBP-10
    schema.

    """

    @property
    def price(self) -> int: ...
    @property
    def pretty_price(self) -> float: ...
    @property
    def size(self) -> int: ...
    @property
    def action(self) -> Action | str: ...
    @property
    def side(self) -> Side | str: ...
    @property
    def flags(self) -> int: ...
    @property
    def depth(self) -> int: ...
    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def ts_in_delta(self) -> int: ...
    @property
    def sequence(self) -> int: ...
    @property
    def bid_px_00(self) -> int: ...
    @property
    def pretty_bid_px_00(self) -> float: ...
    @property
    def ask_px_00(self) -> int: ...
    @property
    def pretty_ask_px_00(self) -> float: ...
    @property
    def bid_sz_00(self) -> int: ...
    @property
    def ask_sz_00(self) -> int: ...
    @property
    def bid_ct_00(self) -> int: ...
    @property
    def ask_ct_00(self) -> int: ...
    @property
    def bid_px_01(self) -> int: ...
    @property
    def pretty_bid_px_01(self) -> float: ...
    @property
    def ask_px_01(self) -> int: ...
    @property
    def pretty_ask_px_01(self) -> float: ...
    @property
    def bid_sz_01(self) -> int: ...
    @property
    def ask_sz_01(self) -> int: ...
    @property
    def bid_ct_01(self) -> int: ...
    @property
    def ask_ct_01(self) -> int: ...
    @property
    def bid_px_02(self) -> int: ...
    @property
    def pretty_bid_px_02(self) -> float: ...
    @property
    def ask_px_02(self) -> int: ...
    @property
    def pretty_ask_px_02(self) -> float: ...
    @property
    def bid_sz_02(self) -> int: ...
    @property
    def ask_sz_02(self) -> int: ...
    @property
    def bid_ct_02(self) -> int: ...
    @property
    def ask_ct_02(self) -> int: ...
    @property
    def bid_px_03(self) -> int: ...
    @property
    def pretty_bid_px_03(self) -> float: ...
    @property
    def ask_px_03(self) -> int: ...
    @property
    def pretty_ask_px_03(self) -> float: ...
    @property
    def bid_sz_03(self) -> int: ...
    @property
    def ask_sz_03(self) -> int: ...
    @property
    def bid_ct_03(self) -> int: ...
    @property
    def ask_ct_03(self) -> int: ...
    @property
    def bid_px_04(self) -> int: ...
    @property
    def pretty_bid_px_04(self) -> float: ...
    @property
    def ask_px_04(self) -> int: ...
    @property
    def pretty_ask_px_04(self) -> float: ...
    @property
    def bid_sz_04(self) -> int: ...
    @property
    def ask_sz_04(self) -> int: ...
    @property
    def bid_ct_04(self) -> int: ...
    @property
    def ask_ct_04(self) -> int: ...
    @property
    def bid_px_05(self) -> int: ...
    @property
    def pretty_bid_px_05(self) -> float: ...
    @property
    def ask_px_05(self) -> int: ...
    @property
    def pretty_ask_px_05(self) -> float: ...
    @property
    def bid_sz_05(self) -> int: ...
    @property
    def ask_sz_05(self) -> int: ...
    @property
    def bid_ct_05(self) -> int: ...
    @property
    def ask_ct_05(self) -> int: ...
    @property
    def bid_px_06(self) -> int: ...
    @property
    def pretty_bid_px_06(self) -> float: ...
    @property
    def ask_px_06(self) -> int: ...
    @property
    def pretty_ask_px_06(self) -> float: ...
    @property
    def bid_sz_06(self) -> int: ...
    @property
    def ask_sz_06(self) -> int: ...
    @property
    def bid_ct_06(self) -> int: ...
    @property
    def ask_ct_06(self) -> int: ...
    @property
    def bid_px_07(self) -> int: ...
    @property
    def pretty_bid_px_07(self) -> float: ...
    @property
    def ask_px_07(self) -> int: ...
    @property
    def pretty_ask_px_07(self) -> float: ...
    @property
    def bid_sz_07(self) -> int: ...
    @property
    def ask_sz_07(self) -> int: ...
    @property
    def bid_ct_07(self) -> int: ...
    @property
    def ask_ct_07(self) -> int: ...
    @property
    def bid_px_08(self) -> int: ...
    @property
    def pretty_bid_px_08(self) -> float: ...
    @property
    def ask_px_08(self) -> int: ...
    @property
    def pretty_ask_px_08(self) -> float: ...
    @property
    def bid_sz_08(self) -> int: ...
    @property
    def ask_sz_08(self) -> int: ...
    @property
    def bid_ct_08(self) -> int: ...
    @property
    def ask_ct_08(self) -> int: ...
    @property
    def bid_px_09(self) -> int: ...
    @property
    def pretty_bid_px_09(self) -> float: ...
    @property
    def ask_px_09(self) -> int: ...
    @property
    def pretty_ask_px_09(self) -> float: ...
    @property
    def bid_sz_09(self) -> int: ...
    @property
    def ask_sz_09(self) -> int: ...
    @property
    def bid_ct_09(self) -> int: ...
    @property
    def ask_ct_09(self) -> int: ...

class BBOMsgV4(RecordV4):
    """
    Subsampled market by price with a known book depth of 1. The record of the BBO-1s and
    BBO-1m schemas.

    """

    @property
    def price(self) -> int: ...
    @property
    def pretty_price(self) -> float: ...
    @property
    def size(self) -> int: ...
    @property
    def side(self) -> Side | str: ...
    @property
    def flags(self) -> int: ...
    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def sequence(self) -> int: ...
    @property
    def bid_px_00(self) -> int: ...
    @property
    def pretty_bid_px_00(self) -> float: ...
    @property
    def ask_px_00(self) -> int: ...
    @property
    def pretty_ask_px_00(self) -> float: ...
    @property
    def bid_sz_00(self) -> int: ...
    @property
    def ask_sz_00(self) -> int: ...
    @property
    def bid_ct_00(self) -> int: ...
    @property
    def ask_ct_00(self) -> int: ...

class CMBP1MsgV4(RecordV4):
    """
    Consolidated market-by-price implementation with a known book depth of 1. The record of
    the CMBP-1 schema.

    """

    @property
    def price(self) -> int: ...
    @property
    def pretty_price(self) -> float: ...
    @property
    def size(self) -> int: ...
    @property
    def action(self) -> Action | str: ...
    @property
    def side(self) -> Side | str: ...
    @property
    def flags(self) -> int: ...
    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def ts_in_delta(self) -> int: ...
    @property
    def bid_px_00(self) -> int: ...
    @property
    def pretty_bid_px_00(self) -> float: ...
    @property
    def ask_px_00(self) -> int: ...
    @property
    def pretty_ask_px_00(self) -> float: ...
    @property
    def bid_sz_00(self) -> int: ...
    @property
    def ask_sz_00(self) -> int: ...
    @property
    def bid_pb_00(self) -> int: ...
    @property
    def ask_pb_00(self) -> int: ...

class CBBOMsgV4(RecordV4):
    """
    Subsampled consolidated market by price with a known book depth of 1. The record of the CBBO-1s and CBBO-1m schemas.

    """

    @property
    def price(self) -> int: ...
    @property
    def pretty_price(self) -> float: ...
    @property
    def size(self) -> int: ...
    @property
    def side(self) -> Side | str: ...
    @property
    def flags(self) -> int: ...
    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def bid_px_00(self) -> int: ...
    @property
    def pretty_bid_px_00(self) -> float: ...
    @property
    def ask_px_00(self) -> int: ...
    @property
    def pretty_ask_px_00(self) -> float: ...
    @property
    def bid_sz_00(self) -> int: ...
    @property
    def ask_sz_00(self) -> int: ...
    @property
    def bid_pb_00(self) -> int: ...
    @property
    def ask_pb_00(self) -> int: ...

class OHLCVMsgV4(RecordV4):
    """
    Open, high, low, close, and volume. The record of the following schemas:
    - OHLCV-1s
    - OHLCV-1m
    - OHLCV-1h
    - OHLCV-1d
    - OHLCV-eod

    """

    @property
    def open(self) -> int: ...
    @property
    def pretty_open(self) -> float: ...
    @property
    def high(self) -> int: ...
    @property
    def pretty_high(self) -> float: ...
    @property
    def low(self) -> int: ...
    @property
    def pretty_low(self) -> float: ...
    @property
    def close(self) -> int: ...
    @property
    def pretty_close(self) -> float: ...
    @property
    def volume(self) -> int: ...

class StatusMsgV4(RecordV4):
    """
    A trading status update message. The record of the status schema.

    """

    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def action(self) -> StatusAction | int: ...
    @property
    def reason(self) -> StatusReason | int: ...
    @property
    def trading_event(self) -> TradingEvent | int: ...
    @property
    def is_trading(self) -> TriState | str: ...
    @property
    def is_quoting(self) -> TriState | str: ...
    @property
    def is_short_sell_restricted(self) -> TriState | str: ...

class InstrumentDefMsgV4(RecordV4):
    """
    A definition of an instrument. The record of the definition schema.

    """

    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def min_price_increment(self) -> int: ...
    @property
    def pretty_min_price_increment(self) -> float: ...
    @property
    def display_factor(self) -> int: ...
    @property
    def pretty_display_factor(self) -> float: ...
    @property
    def raw_instrument_id(self) -> int: ...
    @property
    def min_lot_size_round_lot(self) -> int: ...
    @property
    def security_update_action(self) -> SecurityUpdateAction | str: ...
    @property
    def instrument_class(self) -> InstrumentClass | str: ...
    @property
    def match_algorithm(self) -> MatchAlgorithm | str: ...
    @property
    def channel_id(self) -> int: ...
    @property
    def raw_symbol(self) -> str: ...

class ImbalanceMsgV4(RecordV4):
    """
    An auction imbalance message.

    """

    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def ref_price(self) -> int: ...
    @property
    def pretty_ref_price(self) -> float: ...
    @property
    def cont_book_clr_price(self) -> int: ...
    @property
    def pretty_cont_book_clr_price(self) -> float: ...
    @property
    def auct_interest_clr_price(self) -> int: ...
    @property
    def pretty_auct_interest_clr_price(self) -> float: ...
    @property
    def paired_qty(self) -> int: ...
    @property
    def total_imbalance_qty(self) -> int: ...
    @property
    def auction_type(self) -> str: ...
    @property
    def side(self) -> Side | str: ...

class StatMsgV4(RecordV4):
    """
    A statistics message. A catchall for various data disseminated by publishers. The
    `stat_type` indicates the statistic contained in the message.

    """

    @property
    def ts_recv(self) -> int: ...
    @property
    def pretty_ts_recv(self) -> dt.datetime | None: ...
    @property
    def price(self) -> int: ...
    @property
    def pretty_price(self) -> float: ...
    @property
    def quantity(self) -> int: ...
    @property
    def sequence(self) -> int: ...
    @property
    def ts_in_delta(self) -> int: ...
    @property
    def stat_type(self) -> StatType | int: ...
    @property
    def channel_id(self) -> int: ...
    @property
    def update_action(self) -> StatUpdateAction | int: ...
    @property
    def stat_flags(self) -> int: ...

class ErrorMsgV4(RecordV4):
    """
    An error message from the Databento Live Subscription Gateway (LSG).

    """

    @property
    def subscription_id(self) -> int: ...
    @property
    def schema(self) -> Schema | int: ...
    @property
    def code(self) -> ErrorCode | int: ...
    @property
    def is_last(self) -> int: ...
    @property
    def err(self) -> str: ...

class SymbolMappingMsgV4(RecordV4):
    """
    A symbol mapping message from the live API which maps a symbol from one `SType` to
    another.

    """

    @property
    def start_ts(self) -> int: ...
    @property
    def pretty_start_ts(self) -> dt.datetime | None: ...
    @property
    def end_ts(self) -> int: ...
    @property
    def pretty_end_ts(self) -> dt.datetime | None: ...
    @property
    def stype_in(self) -> SType | int: ...
    @property
    def stype_out(self) -> SType | int: ...
    @property
    def stype_in_symbol(self) -> str: ...
    @property
    def stype_out_symbol(self) -> str: ...

class SystemMsgV4(RecordV4):
    """
    A non-error message from the Databento Live Subscription Gateway (LSG). Also used
    for heartbeating.

    """

    @property
    def subscription_id(self) -> int: ...
    @property
    def schema(self) -> Schema | int: ...
    @property
    def code(self) -> SystemCode | int: ...
    @property
    def msg(self) -> str: ...

class RecordGroupHeader:
    """
    The header of a DBN version 4 record group: the symbol intervals that apply from
    `start_ts`.
    """

    @property
    def start_ts(self) -> int: ...
    @property
    def intervals(self) -> list[SymbolIntervalDict]: ...
    def __bytes__(self) -> bytes: ...

class DBNDecoder:
    """
    A class for decoding DBN data to Python objects.

    Parameters
    ----------
    has_metadata : bool, default True
        Whether the input bytes begin with DBN metadata. Pass False to decode
        individual records or a fragment of a DBN stream.
    ts_out : bool, default False
        Whether the records include the server send timestamp ts_out. Only needs to be
        specified if `has_metadata` is False.
    input_version : int, default None
        Specify the DBN version of the input. Only used when decoding data without
        metadata.
    upgrade_policy : VersionUpgradePolicy, default UPGRADE
        How to decode data from prior DBN versions. Defaults to upgrade decoding.
    compression : Compression, default NONE
        The compression format of the input data. Use ZSTD for zstd-compressed data.
    """

    def __init__(
        self,
        has_metadata: bool = True,
        ts_out: bool = False,
        input_version: int | None = None,
        upgrade_policy: VersionUpgradePolicy | None = None,
        compression: Compression = Compression.NONE,
    ): ...
    def buffer(self) -> bytes:
        """
        Return the internal buffer of the decoder.

        Returns
        -------
        bytes

        """

    def decode(
        self,
    ) -> list[DBNRecord | DBNRecordV4 | Metadata]:
        """
        Decode the buffered data into DBN records.

        Returns
        -------
        list[DBNRecord | DBNRecordV4 | Metadata]

        Raises
        ------
        DBNError
            When the decoding fails.

        See Also
        --------
        write

        """

    def write(
        self,
        bytes: bytes,
    ) -> None:
        """
        Write a sequence of bytes to the internal buffer of the DBNDecoder.

        Raises
        ------
        DBNError
            When the write to the internal buffer fails.

        See Also
        --------
        decode

        """

    def write_and_decode(
        self,
        bytes: bytes,
    ) -> list[DBNRecord | DBNRecordV4 | Metadata]:
        """
        Write bytes and decode all available records in a single call.
        Equivalent to calling ``write()`` then ``decode()``, but avoids a
        second Python-to-Rust boundary crossing.

        Returns
        -------
        list[DBNRecord | DBNRecordV4 | Metadata]

        Raises
        ------
        DBNError
            When the write or decoding fails.

        """

class Transcoder:
    """
    A class for transcoding DBN i.e. converting it from one compression and encoding to
    another.

    Parameters
    ----------
    file : BinaryIO | TextIO
        The file-like object to write the transcoded output to.
    encoding : Encoding | Literal["arrow", "parquet"]
        The encoding for the output.
        The "arrow" encoding is the Arrow IPC file format, also called Feather v2.
        The "arrow" and "parquet" encodings are experimental. They require metadata
        and write their footer on `finish()`.
    compression : Compression
        The compression for the output.
        With the "arrow" and "parquet" encodings, the compression applies to the data
        within the file.
    pretty_px : bool, default True
        Whether to serialize fixed-precision prices as decimal strings for CSV and JSON,
        or as floats for the "arrow" and "parquet" encodings. Not applicable to DBN.
    pretty_ts : bool, default True | None
        Whether to serialize nanosecond UNIX timestamps as ISO8601 datetime strings.
        Only applicable to CSV and JSON.
    map_symbols : bool, default None
        If symbology mappings from the metadata should be used to create
        a 'symbol' field, mapping the instrument ID to its requested symbol for
        every record. Defaults to False for DBN and True for the other encodings.
    has_metadata : bool, default True
        Whether the input bytes begin with DBN metadata. Pass False to transcode
        individual records or a fragment of a DBN stream.
    ts_out : bool, default False
        Whether the records include the server send timestamp ts_out. Only needs to be
        specified if `has_metadata` is False.
    symbol_interval_map : dict[int, list[tuple[datetime.date, datetime.date, str]]], default None
        Specify the initial symbol mappings to use with map_symbols. If not specified,
        only the mappings in the metadata header will be used.
    schema : Schema | None, default None
        The data record schema to encode. This is required for transcoding Live CSV data,
        as the tabular format is incompatible with mixed schemas.
    input_version : int, default None
        Specify the DBN version of the input. Only used when transcoding data without
        metadata.
    upgrade_policy : VersionUpgradePolicy, default UPGRADE
        How to decode data from prior DBN versions. Defaults to upgrade decoding.
    extra_columnar_metadata : dict[str, str] | None, default None
        Additional key-value pairs to embed in the schema metadata of the "arrow" and
        "parquet" encodings. The `databento:metadata` key is reserved for the DBN
        metadata. Ignored by other encodings.
        Defaults to `None`.
    """

    def __init__(
        self,
        file: BinaryIO | TextIO,
        encoding: Encoding | Literal["arrow", "parquet"],
        compression: Compression,
        pretty_px: bool = True,
        pretty_ts: bool = True,
        map_symbols: bool | None = None,
        has_metadata: bool = True,
        ts_out: bool = False,
        symbol_interval_map: dict[int, list[tuple[dt.date, dt.date, str]]] | None = None,
        schema: Schema | None = None,
        input_version: int | None = None,
        upgrade_policy: VersionUpgradePolicy | None = None,
        extra_columnar_metadata: dict[str, str] | None = None,
    ): ...
    def buffer(self) -> bytes:
        """
        Return the internal buffer of the decoder.

        Returns
        -------
        bytes
        """

    def write(
        self,
        bytes: bytes,
    ) -> None:
        """
        Write a sequence of bytes to the internal buffer for transcoding.

        Raises
        ------
        DBNError
            When the write to the internal buffer or the output fails.
        """

    def flush(
        self,
    ) -> None:
        """
        Flushes remaining bytes from buffer through to the output file.

        Raises
        ------
        DBNError
            When the write to the output fails.
        ValueError
            When the transcoder is already finished.
        """

    def finish(
        self,
    ) -> None:
        """
        Finalize the output stream, writing any epilogue required by the
        compression, i.e. the Zstandard end-of-frame block and checksum.

        Writing to or flushing a finished transcoder raises a `ValueError`.

        Raises
        ------
        DBNError
            When the write to the output fails.
        """

    def __enter__(self) -> Self:
        """
        Enter the context manager which will call `finish()` on exit to
        finalize the output. The call to `finish()` is skipped if the
        context manager exits with an exception.
        """

    def __exit__(
        self,
        exc_type: object,
        exc_value: object,
        traceback: object,
    ) -> None:
        """
        Exit the context manager, calling `finish()` to finalize the output.
        The call to `finish()` is skipped if the context manager exits with
        an exception.
        """

def update_encoded_metadata(
    file: BinaryIO,
    start: int,
    end: int | None = None,
    limit: int | None = None,
) -> None:
    """
    Update existing fields that have already been written to the given file.

    Parameters
    ----------
    file : BinaryIO
        The file handle to update.
    start : int
        The UNIX nanosecond timestamp of the query start, or the
        first record if the file was split.
    end : int | None
        The UNIX nanosecond timestamp of the query end, or the
        last record if the file was split.
    limit : int | None
        The optional maximum number of records for the query.

    Raises
    ------
    DBNError
        When the file update fails.

    """
