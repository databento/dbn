//! The official crate for working with [**D**atabento](https://databento.com)
//! **B**inary E**n**coding (DBN), an extremely fast message encoding and storage format
//! for normalized market data. The DBN specification includes a simple, self-describing
//! metadata header and a fixed set of struct definitions, which enforce a standardized
//! way to normalize market data.
//!
//! All official Databento client libraries use DBN under the hood, both as a data
//! interchange format and for in-memory representation of data. DBN is also the default
//! encoding for all Databento APIs, including live data streaming, historical data
//! streaming, and batch flat files. For more information about the encoding, read our
//! [introduction to DBN](https://databento.com/docs/conventions/databento-binary-encoding).
//!
//! The crate supports reading and writing DBN files and streams, as well as converting
//! them to other [`Encoding`]s. It can also be used to update legacy
//! DBZ files to DBN.
//!
//! This crate provides:
//! - [Decoders](crate::decode) for DBN and DBZ (the precursor to DBN, with the `zstd`
//!   feature flag), both sync and async, with the `async` feature flag
//! - [Encoders](crate::encode) for CSV, DBN, and JSON, both sync and async,
//!   with the `async` feature flag
//! - [Normalized market data struct definitions](crate::record) corresponding to the
//!   different market data schemas offered by Databento
//! - Wrapper types for dynamically-typed records: [`RecordRef`] (immutable reference),
//!   [`RecordRefMut`] (mutable reference), and [`RecordBuf`] (owned, stack-allocated)
//! - [`RecordEnum`] and [`RecordRefEnum`] for exhaustive pattern matching over all
//!   known record types
//! - Helper functions and [macros] for common tasks
//!
//! # Quick start
//!
//! Reading a DBN file and iterating over records:
//! ```no_run
//! use dbn::{decode::{DbnDecoder, DecodeRecordRef, DbnMetadata}, TradeMsg};
//!
//! let mut decoder = DbnDecoder::from_zstd_file("20241007.trades.dbn.zst")?;
//! println!("Dataset: {}", decoder.metadata().dataset);
//! while let Some(rec_ref) = decoder.decode_record_ref()? {
//!     if let Some(trade) = rec_ref.get::<TradeMsg>() {
//!         println!(
//!             "instrument {} traded at {}",
//!             trade.hd.instrument_id,
//!             dbn::pretty::Px(trade.price),
//!         );
//!     }
//! }
//! # Ok::<(), dbn::Error>(())
//! ```
//!
//! Working with records in memory:
//! ```
//! use dbn::{MboMsg, RecordRef, RecordRefMut, RecordBuf};
//!
//! // Wrap a concrete record in a dynamically-typed reference
//! let mbo = MboMsg::default();
//! let rec_ref = RecordRef::from(&mbo);
//! assert!(rec_ref.has::<MboMsg>());
//!
//! // Mutate through RecordRefMut
//! let mut mbo = MboMsg::default();
//! let mut rec_mut = RecordRefMut::from(&mut mbo);
//! rec_mut.get_mut::<MboMsg>().unwrap().price = 5_000_000_000;
//! assert_eq!(mbo.price, 5_000_000_000);
//!
//! // Own a record of dynamic type on the stack
//! let buf: RecordBuf = RecordBuf::from(MboMsg::default());
//! assert!(buf.has::<MboMsg>());
//! ```
//!
//! # Feature flags
//! - `arrow`: enables Arrow IPC encoding
//! - `async`: enables async decoding and encoding
//! - `parquet`: enables Parquet encoding
//! - `python`: enables `pyo3` bindings
//! - `serde`: enables deriving `serde` traits for types
//! - `trivial_copy`: enables deriving the `Copy` trait for records
//! - `zstd` (default): enables Zstandard compression and decompression, DBZ, and the
//!   `Dyn` readers, writers, decoders, and encoders. Disabling it leaves the crate with
//!   no C dependencies

#![cfg_attr(docsrs, feature(doc_cfg))]
#![deny(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]
#![deny(clippy::missing_errors_doc)]

pub mod compat;
pub mod decode;
pub mod encode;
pub mod enums;
pub mod error;
pub mod flags;
mod json_writer;
pub mod layout;
pub mod macros;
pub mod metadata;
pub mod pretty;
pub mod prelude {
    //! The record traits, for glob importing.

    pub use crate::record::{rec_traits::*, HasRType, Record, RecordMut};
}
pub mod publishers;
#[cfg(feature = "python")]
pub mod python;
pub mod record;
pub mod record_buf;
mod record_enum;
pub mod record_ref;
pub mod symbol_map;
#[cfg(test)]
mod test_utils;
pub mod v1;
pub mod v2;
pub mod v3;
pub mod v4;

#[doc(inline)]
pub use crate::record::rec_traits::*;
#[doc(inline)]
pub use crate::{
    enums::{
        rtype, Action, Compression, Encoding, ErrorCode, InstrumentClass, MatchAlgorithm, RType,
        SType, Schema, SecurityUpdateAction, Side, StatType, StatUpdateAction, StatusAction,
        StatusReason, SystemCode, TradingEvent, TriState, UserDefinedInstrument,
        VersionUpgradePolicy,
    },
    error::{Error, Result},
    flags::FlagSet,
    metadata::{MappingInterval, Metadata, MetadataBuilder, SymbolInterval, SymbolMapping},
    publishers::{Dataset, Publisher, Venue},
    record::{
        Bbo1MMsg, Bbo1SMsg, BboMsg, BidAskPair, Cbbo1MMsg, Cbbo1SMsg, CbboMsg, Cmbp1Msg,
        ConsolidatedBidAskPair, ErrorMsg, HasRType, ImbalanceMsg, InstrumentDefMsg, MboMsg,
        Mbp10Msg, Mbp1Msg, OhlcvMsg, Record, RecordHeader, RecordHeaderKind, RecordHeaderMut,
        RecordMut, StatMsg, StatusMsg, SymbolMappingMsg, SystemMsg, TbboMsg, TcbboMsg, TradeMsg,
        WithTsOut,
    },
    record_buf::RecordBuf,
    record_enum::{RecordEnum, RecordRefEnum},
    record_ref::{RecordRef, RecordRefMut},
    symbol_map::{PitSymbolMap, SymbolIndex, TsSymbolMap},
};

/// The current version of the DBN encoding, which is different from the crate version.
pub const DBN_VERSION: u8 = 3;

pub(crate) const MAX_READ_VERSION: u8 = v4::DBN_VERSION;

/// The length of fixed-length symbol strings.
pub const SYMBOL_CSTR_LEN: usize = v3::SYMBOL_CSTR_LEN;
/// The length of the fixed-length asset string.
pub const ASSET_CSTR_LEN: usize = v3::ASSET_CSTR_LEN;

const METADATA_RESERVED_LEN: usize = 53;

const METADATA_PRELUDE_LEN: usize = 8;
/// Excludes magic string, version, and length.
const METADATA_FIXED_LEN: usize = 100;
const NULL_LIMIT: u64 = 0;
const NULL_RECORD_COUNT: u64 = u64::MAX;
const NULL_SCHEMA: u16 = u16::MAX;
const NULL_STYPE: u8 = u8::MAX;

/// The denominator of fixed prices in DBN.
pub const FIXED_PRICE_SCALE: i64 = 1_000_000_000;
/// The sentinel value for an unset or null price.
pub const UNDEF_PRICE: i64 = i64::MAX;
/// The sentinel value for an unset or null order quantity.
pub const UNDEF_ORDER_SIZE: u32 = u32::MAX;
/// The sentinel value for an unset or null stat quantity.
pub const UNDEF_STAT_QUANTITY: i64 = v3::UNDEF_STAT_QUANTITY;
/// The sentinel value for an unset or null timestamp.
pub const UNDEF_TIMESTAMP: u64 = u64::MAX;
/// The sentinel value for an unset or null date.
pub const UNDEF_DATE: u32 = u32::MAX;
/// The length in bytes of the largest record type.
pub const MAX_RECORD_LEN: usize = std::mem::size_of::<WithTsOut<v3::InstrumentDefMsg>>();

/// New type for validating DBN versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(transparent)]
pub struct DbnVersion(u8);

impl TryFrom<u8> for DbnVersion {
    type Error = crate::Error;

    fn try_from(version: u8) -> crate::Result<Self> {
        if (1..=MAX_READ_VERSION).contains(&version) {
            Ok(Self(version))
        } else {
            Err(Error::BadArgument {
                param_name: "version".to_owned(),
                desc: format!("invalid, must be between 1 and {MAX_READ_VERSION}, inclusive"),
            })
        }
    }
}

impl DbnVersion {
    pub(crate) fn for_header<H: decode::dbn::fsm::DecodeHeader>(
        version: u8,
        upgrade_policy: VersionUpgradePolicy,
    ) -> crate::Result<Self> {
        if version > MAX_READ_VERSION {
            return Err(Error::decode(format!(
                "can't decode newer version of DBN. Decoder version is {MAX_READ_VERSION}, input version is {version}"
            )));
        }
        if !H::INPUT_DBN_VERSIONS.contains(&version) {
            return Err(Error::decode(format!(
                "can't decode DBN version {version} with a decoder for DBN {}",
                readable_versions(&H::INPUT_DBN_VERSIONS)
            )));
        }
        upgrade_policy.validate_compatibility(version)?;
        Self::validate_policy::<H>(upgrade_policy)?;
        if !H::DBN_VERSIONS.contains(&upgrade_policy.output_version(version)) {
            return Err(Error::decode(format!(
                "`VersionUpgradePolicy::{upgrade_policy:?}` can't decode DBN version {version} with a decoder for DBN {}. Choose `{:?}` to convert it",
                readable_versions(&H::DBN_VERSIONS),
                H::DEFAULT_UPGRADE_POLICY
            )));
        }
        Ok(Self(version))
    }

    pub(crate) fn validate_policy<H: RecordHeaderKind>(
        upgrade_policy: VersionUpgradePolicy,
    ) -> crate::Result<()> {
        match upgrade_policy.target_version() {
            Some(target) if !H::DBN_VERSIONS.contains(&target) => Err(Error::decode(format!(
                "can't upgrade to DBN version {target} with a decoder for DBN {}",
                readable_versions(&H::DBN_VERSIONS)
            ))),
            _ => Ok(()),
        }
    }

    /// Returns the version value.
    pub fn get(self) -> u8 {
        self.0
    }
}

fn readable_versions(versions: &std::ops::RangeInclusive<u8>) -> String {
    let (first, last) = (versions.start(), versions.end());
    if first == last {
        format!("version {first}")
    } else {
        format!("versions {first} to {last}")
    }
}

impl PartialEq<u8> for DbnVersion {
    fn eq(&self, other: &u8) -> bool {
        self.0 == *other
    }
}

impl PartialOrd<u8> for DbnVersion {
    fn partial_cmp(&self, other: &u8) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(other)
    }
}
