//! Encoders for encoding DBN records to various formats: DBN binary, CSV, JSON, Apache
//! Arrow, and Apache Parquet.
//!
//! Each encoding has a dedicated encoder ([`DbnEncoder`], [`CsvEncoder`],
//! [`JsonEncoder`], `ArrowEncoder`, and `ParquetEncoder`). When the encoding is
//! chosen at runtime, use [`DynEncoder`] with [`DynEncoderBuilder`].
//!
//! Sync encoders implement the [`EncodeDbn`] trait. With the `async` feature flag,
//! async variants are also available. Zstandard compression and the `Dyn` encoders and
//! writers require the `zstd` feature flag, which is enabled by default.
//!
//! # Examples
//!
//! Encode records to DBN in memory:
//! ```
//! use dbn::{
//!     MboMsg, Metadata, Schema, SType,
//!     encode::{DbnEncoder, EncodeRecord},
//!     decode::{DbnDecoder, DecodeRecord},
//! };
//!
//! let metadata = Metadata::builder()
//!     .dataset("GLBX.MDP3")
//!     .schema(Some(Schema::Mbo))
//!     .start(0)
//!     .stype_in(Some(SType::InstrumentId))
//!     .stype_out(SType::InstrumentId)
//!     .build();
//!
//! let mut buf = Vec::new();
//! let mut encoder = DbnEncoder::new(&mut buf, &metadata)?;
//! encoder.encode_record(&MboMsg::default())?;
//! drop(encoder);
//!
//! // Read back
//! let mut decoder = DbnDecoder::new(buf.as_slice())?;
//! let rec = decoder.decode_record::<MboMsg>()?.unwrap();
//! assert_eq!(*rec, MboMsg::default());
//! # Ok::<(), dbn::Error>(())
//! ```
#[cfg(feature = "arrow")]
pub mod arrow;
pub mod csv;
pub mod dbn;
#[cfg(feature = "zstd")]
mod dyn_encoder;
#[cfg(feature = "zstd")]
mod dyn_writer;
mod io_utils;
pub mod json;
#[cfg(feature = "parquet")]
pub mod parquet;
pub(crate) mod resolved_layout;
mod split;

#[cfg(feature = "zstd")]
use std::io;
use std::{fmt, num::NonZeroU64};

use fallible_streaming_iterator::FallibleStreamingIterator;

// Re-exports
pub use self::{
    csv::Encoder as CsvEncoder,
    dbn::{
        Encoder as DbnEncoder, MetadataEncoder as DbnMetadataEncoder,
        RecordEncoder as DbnRecordEncoder,
    },
    json::Encoder as JsonEncoder,
    split::{
        NoSchemaBehavior, SchemaSplitter, SizeSplitter, SplitDuration, SplitEncoder, Splitter,
        SymbolSplitter, TimeSplitter,
    },
};

#[cfg(feature = "arrow")]
pub use self::arrow::{ColumnarEncoder, ColumnarEncoderBuilder, Encoder as ArrowEncoder};
#[cfg(feature = "parquet")]
pub use self::parquet::Encoder as ParquetEncoder;
#[cfg(feature = "async")]
pub use self::{
    dbn::{
        AsyncEncoder as AsyncDbnEncoder, AsyncMetadataEncoder as AsyncDbnMetadataEncoder,
        AsyncRecordEncoder as AsyncDbnRecordEncoder,
    },
    json::AsyncEncoder as AsyncJsonEncoder,
};
#[cfg(feature = "zstd")]
#[doc(inline)]
pub use self::{
    dyn_encoder::{DynEncoder, DynEncoderBuilder},
    dyn_writer::DynWriter,
};

#[cfg(feature = "async")]
#[doc(inline)]
pub use self::dyn_writer::{DynAsyncBufWriter, DynAsyncWriter};

use crate::{
    decode::{DbnMetadata, DecodeRecordRef},
    rtype_dispatch, Encoding, Error, Record, RecordRef, Result,
};

/// An output format this build of the crate can write.
///
/// A superset of [`Encoding`], which lists only the encodings the Databento API
/// serves. Any [`Encoding`] converts into an `OutputEncoding`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OutputEncoding {
    /// Databento Binary Encoding.
    Dbn,
    /// Comma-separated values.
    Csv,
    /// JavaScript object notation.
    Json,
    /// Apache Parquet columnar format.
    #[cfg(feature = "parquet")]
    Parquet,
    /// Apache Arrow IPC file format (Feather v2).
    #[cfg(feature = "arrow")]
    Arrow,
}

use self::{csv::serialize::CsvSerialize, json::serialize::JsonSerialize};

/// Trait alias for [`Record`], `CsvSerialize`, [`fmt::Debug`], and `JsonSerialize`.
pub trait DbnEncodable: Record + CsvSerialize + fmt::Debug + JsonSerialize + 'static {}
impl<T> DbnEncodable for T where T: Record + CsvSerialize + fmt::Debug + JsonSerialize + 'static {}

/// Trait for types that encode a DBN record of a specific type.
pub trait EncodeRecord {
    /// Encodes a single DBN record of type `R`.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_record<R: DbnEncodable>(&mut self, record: &R) -> Result<()>;

    /// Encodes a slice of DBN records.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_records<R: DbnEncodable>(&mut self, records: &[R]) -> Result<()> {
        for record in records {
            self.encode_record(record)?;
        }
        Ok(())
    }

    /// Flushes any buffered content to the true output.
    ///
    /// # Errors
    /// This function returns an error if it's unable to flush the underlying writer.
    fn flush(&mut self) -> Result<()>;
}

/// Trait for types that encode DBN records with mixed schemas.
pub trait EncodeRecordRef {
    /// Encodes a single DBN [`RecordRef`].
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_record_ref(&mut self, record: RecordRef) -> Result<()>;

    /// Encodes a slice of [`RecordRef`]s.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_record_refs(&mut self, records: &[RecordRef]) -> Result<()> {
        for record in records {
            self.encode_record_ref(*record)?;
        }
        Ok(())
    }

    /// Encodes a single DBN [`RecordRef`] with an optional `ts_out` (see
    /// [`record::WithTsOut`](crate::record::WithTsOut)).
    ///
    /// # Safety
    /// `ts_out` must be `false` if `record` does not have an appended `ts_out`.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    unsafe fn encode_record_ref_ts_out(&mut self, record: RecordRef, ts_out: bool) -> Result<()>;

    /// Encodes a single DBN [`RecordRef`] with an appended `ts_out` timestamp.
    ///
    /// This writes the record with the header length modified to account for the
    /// additional 8 bytes of `ts_out`.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_record_ref_with_ts_out(&mut self, record: RecordRef, ts_out: u64) -> Result<()>;

    /// Encodes a slice of [`RecordRef`]s, each with the same appended `ts_out` timestamp.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_record_refs_with_ts_out(&mut self, records: &[RecordRef], ts_out: u64) -> Result<()> {
        for record in records {
            self.encode_record_ref_with_ts_out(*record, ts_out)?;
        }
        Ok(())
    }
}

/// Trait for types that encode DBN records with a specific record type.
pub trait EncodeDbn: EncodeRecord + EncodeRecordRef {
    /// Encodes a stream of DBN records.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_stream<R: DbnEncodable>(
        &mut self,
        mut stream: impl FallibleStreamingIterator<Item = R, Error = Error>,
    ) -> Result<()> {
        while let Some(record) = stream.next()? {
            self.encode_record(record)?;
        }
        self.flush()?;
        Ok(())
    }

    /// Encodes DBN records directly from a DBN decoder.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_decoded<D: DecodeRecordRef + DbnMetadata>(&mut self, mut decoder: D) -> Result<()> {
        let ts_out = decoder.metadata().ts_out;
        while let Some(record) = decoder.decode_record_ref()? {
            // Safety: It's safe to cast to `WithTsOut` because we're passing in the `ts_out`
            // from the metadata header.
            unsafe { self.encode_record_ref_ts_out(record, ts_out) }?;
        }
        self.flush()?;
        Ok(())
    }

    /// Encodes DBN records directly from a DBN decoder, outputting no more than
    /// `limit` records.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_decoded_with_limit<D: DecodeRecordRef + DbnMetadata>(
        &mut self,
        mut decoder: D,
        limit: NonZeroU64,
    ) -> Result<()> {
        let ts_out = decoder.metadata().ts_out;
        let mut i = 0;
        while let Some(record) = decoder.decode_record_ref()? {
            // Safety: It's safe to cast to `WithTsOut` because we're passing in the `ts_out`
            // from the metadata header.
            unsafe { self.encode_record_ref_ts_out(record, ts_out) }?;
            i += 1;
            if i == limit.get() {
                break;
            }
        }
        self.flush()?;
        Ok(())
    }
}

/// Extension trait for text encodings.
pub trait EncodeRecordTextExt: EncodeRecord + EncodeRecordRef {
    /// Encodes a single DBN record of type `R` along with the record's text symbol.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_record_with_sym<R: DbnEncodable>(
        &mut self,
        record: &R,
        symbol: Option<&str>,
    ) -> Result<()>;

    /// Encodes a single DBN [`RecordRef`] along with the record's text symbol.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    fn encode_ref_with_sym(&mut self, record: RecordRef, symbol: Option<&str>) -> Result<()> {
        rtype_dispatch!(record, self.encode_record_with_sym(symbol))?
    }

    /// Encodes a single DBN [`RecordRef`] with an optional `ts_out` (see
    /// [`record::WithTsOut`](crate::record::WithTsOut)) along with the record's text
    /// symbol.
    ///
    /// # Safety
    /// `ts_out` must be `false` if `record` does not have an appended `ts_out`.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    unsafe fn encode_ref_ts_out_with_sym(
        &mut self,
        record: RecordRef,
        ts_out: bool,
        symbol: Option<&str>,
    ) -> Result<()> {
        rtype_dispatch!(record, ts_out: ts_out, self.encode_record_with_sym(symbol))?
    }
}

/// The default Zstandard compression level used.
pub const ZSTD_COMPRESSION_LEVEL: i32 = 0;

#[cfg(feature = "zstd")]
fn zstd_encoder<'a, W: io::Write>(writer: W) -> Result<zstd::stream::AutoFinishEncoder<'a, W>> {
    zstd_encoder_with_clevel(writer, ZSTD_COMPRESSION_LEVEL)
}

#[cfg(feature = "zstd")]
fn zstd_encoder_with_clevel<'a, W: io::Write>(
    writer: W,
    level: i32,
) -> Result<zstd::stream::AutoFinishEncoder<'a, W>> {
    Ok(raw_zstd_encoder_with_clevel(writer, level)?.auto_finish())
}

#[cfg(feature = "zstd")]
fn raw_zstd_encoder<'a, W: io::Write>(writer: W) -> Result<zstd::stream::Encoder<'a, W>> {
    raw_zstd_encoder_with_clevel(writer, ZSTD_COMPRESSION_LEVEL)
}

#[cfg(feature = "zstd")]
fn raw_zstd_encoder_with_clevel<'a, W: io::Write>(
    writer: W,
    level: i32,
) -> Result<zstd::stream::Encoder<'a, W>> {
    let mut zstd_encoder =
        zstd::Encoder::new(writer, level).map_err(|e| Error::io(e, "creating zstd encoder"))?;
    zstd_encoder
        .include_checksum(true)
        .map_err(|e| Error::io(e, "setting zstd checksum"))?;
    Ok(zstd_encoder)
}

#[cfg(feature = "async")]
fn async_zstd_encoder<W: tokio::io::AsyncWriteExt + Unpin>(
    writer: W,
) -> async_compression::tokio::write::ZstdEncoder<W> {
    async_zstd_encoder_with_clevel(writer, ZSTD_COMPRESSION_LEVEL)
}

#[cfg(feature = "async")]
fn async_zstd_encoder_with_clevel<W: tokio::io::AsyncWriteExt + Unpin>(
    writer: W,
    level: i32,
) -> async_compression::tokio::write::ZstdEncoder<W> {
    async_compression::tokio::write::ZstdEncoder::with_quality_and_params(
        writer,
        async_compression::Level::Precise(level),
        &[async_compression::zstd::CParameter::checksum_flag(true)],
    )
}

/// Trait for async encoding of DBN records of a specific type.
#[cfg(feature = "async")]
#[allow(async_fn_in_trait)] // the futures can't be Send because self is borrowed mutably
pub trait AsyncEncodeRecord {
    /// Encodes a single DBN record of type `R`.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async fn encode_record<R: DbnEncodable>(&mut self, record: &R) -> Result<()>;

    /// Encodes a slice of DBN records.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async fn encode_records<R: DbnEncodable>(&mut self, records: &[R]) -> Result<()> {
        for record in records {
            self.encode_record(record).await?;
        }
        Ok(())
    }

    /// Flushes any buffered content to the true output.
    ///
    /// # Errors
    /// This function returns an error if it's unable to flush the underlying writer.
    async fn flush(&mut self) -> Result<()>;

    /// Initiates or attempts to shut down the inner writer.
    ///
    /// # Errors
    /// This function returns an error if the shut down did not complete successfully.
    async fn shutdown(&mut self) -> Result<()>;
}

/// Trait for async encoding of DBN of [`RecordRef`] records.
#[cfg(feature = "async")]
#[allow(async_fn_in_trait)] // the futures can't be Send because self is borrowed mutably
pub trait AsyncEncodeRecordRef {
    /// Encodes a single [`RecordRef`].
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async fn encode_record_ref(&mut self, record_ref: RecordRef) -> Result<()>;

    /// Encodes a slice of [`RecordRef`]s.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async fn encode_record_refs(&mut self, record_refs: &[RecordRef<'_>]) -> Result<()> {
        for record_ref in record_refs {
            self.encode_record_ref(*record_ref).await?;
        }
        Ok(())
    }

    /// Encodes a single DBN [`RecordRef`] with an optional `ts_out` (see
    /// [`record::WithTsOut`](crate::record::WithTsOut)).
    ///
    /// # Safety
    /// `ts_out` must be `false` if `record` does not have an appended `ts_out`.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async unsafe fn encode_record_ref_ts_out(
        &mut self,
        record_ref: RecordRef,
        ts_out: bool,
    ) -> Result<()>;

    /// Encodes a single DBN [`RecordRef`] with an appended `ts_out` timestamp.
    ///
    /// This writes the record with the header length modified to account for the
    /// additional 8 bytes of `ts_out`.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async fn encode_record_ref_with_ts_out(
        &mut self,
        record_ref: RecordRef,
        ts_out: u64,
    ) -> Result<()>;

    /// Encodes a slice of [`RecordRef`]s, each with the same appended `ts_out` timestamp.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async fn encode_record_refs_with_ts_out(
        &mut self,
        record_refs: &[RecordRef<'_>],
        ts_out: u64,
    ) -> Result<()> {
        for record_ref in record_refs {
            self.encode_record_ref_with_ts_out(*record_ref, ts_out)
                .await?;
        }
        Ok(())
    }
}

/// Async extension trait for text encodings.
#[cfg(feature = "async")]
#[allow(async_fn_in_trait)] // the futures can't be Send because self is borrowed mutably
pub trait AsyncEncodeRecordTextExt: AsyncEncodeRecord + AsyncEncodeRecordRef {
    /// Encodes a single DBN record of type `R` along with the record's text symbol.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async fn encode_record_with_sym<R: DbnEncodable>(
        &mut self,
        record: &R,
        symbol: Option<&str>,
    ) -> Result<()>;

    /// Encodes a single DBN [`RecordRef`] along with the record's text symbol.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async fn encode_ref_with_sym(
        &mut self,
        record: RecordRef<'_>,
        symbol: Option<&str>,
    ) -> Result<()> {
        rtype_dispatch!(record, self.encode_record_with_sym(symbol).await)?
    }

    /// Encodes a single DBN [`RecordRef`] with an optional `ts_out` (see
    /// [`record::WithTsOut`](crate::record::WithTsOut)) along with the record's text
    /// symbol.
    ///
    /// # Safety
    /// `ts_out` must be `false` if `record` does not have an appended `ts_out`.
    ///
    /// # Errors
    /// This function returns an error if it's unable to write to the underlying writer
    /// or there's a serialization error.
    ///
    /// # Cancel safety
    /// This method is not cancellation safe. If this method is used in a
    /// `tokio::select!` statement and another branch completes first, then the
    /// record may have been partially written, but future calls will begin writing the
    /// encoded record from the beginning.
    async unsafe fn encode_ref_ts_out_with_sym(
        &mut self,
        record: RecordRef<'_>,
        ts_out: bool,
        symbol: Option<&str>,
    ) -> Result<()> {
        rtype_dispatch!(record, ts_out: ts_out, self.encode_record_with_sym(symbol).await)?
    }
}

impl From<Encoding> for OutputEncoding {
    fn from(encoding: Encoding) -> Self {
        match encoding {
            Encoding::Dbn => Self::Dbn,
            Encoding::Csv => Self::Csv,
            Encoding::Json => Self::Json,
        }
    }
}

fn record_bytes<R: Record>(record: &R) -> Result<&[u8]> {
    let bytes = record.as_ref();
    if bytes.len() == record.record_size() {
        Ok(bytes)
    } else {
        Err(Error::encode(format!(
            "`{}` holds {} bytes but its header describes a {}-byte record; encode the \
             `RecordRef` it was borrowed from instead",
            std::any::type_name::<R>(),
            bytes.len(),
            record.record_size()
        )))
    }
}

#[cfg(test)]
mod test_data {
    use crate::record::{BidAskPair, RecordHeader};

    // Common data used in multiple tests
    pub const RECORD_HEADER: RecordHeader = RecordHeader {
        length: 30,
        rtype: 4,
        publisher_id: 1,
        instrument_id: 323,
        ts_event: 1658441851000000000,
    };

    pub const BID_ASK: BidAskPair = BidAskPair {
        bid_px: 372000000000000,
        ask_px: 372500000000000,
        bid_sz: 10,
        ask_sz: 5,
        bid_ct: 5,
        ask_ct: 2,
    };
}
