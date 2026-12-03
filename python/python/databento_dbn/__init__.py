# ruff: noqa: F401, F405
from databento_dbn import v1
from databento_dbn import v2
from databento_dbn import v3
from databento_dbn import v4
from databento_dbn.metadata import MappingInterval
from databento_dbn.metadata import MappingIntervalDict
from databento_dbn.metadata import SymbolMapping

# Import native module
from ._lib import *  # noqa: F403


DBNRecord = (
    MBOMsg
    | TradeMsg
    | MBP1Msg
    | MBP10Msg
    | BBOMsg
    | CMBP1Msg
    | CBBOMsg
    | OHLCVMsg
    | StatusMsg
    | InstrumentDefMsg
    | ImbalanceMsg
    | StatMsg
    | ErrorMsg
    | SymbolMappingMsg
    | SystemMsg
    | ErrorMsgV1
    | InstrumentDefMsgV1
    | StatMsgV1
    | SymbolMappingMsgV1
    | SystemMsgV1
    | InstrumentDefMsgV2
)

DBNRecordV4 = RecordV4 | RecordGroupHeader
