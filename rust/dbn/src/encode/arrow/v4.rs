//! Encoding DBN version 4 records into the Arrow IPC and Parquet columnar formats.

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::slice::ChunksExact;

use arrow::array::ArrayRef;
use arrow::datatypes::Field;

use super::serialize::{ArrowField, CChar, FixedPrice, UnixDays, UnixNanos};
use super::sync::{metadata_json, Batches, Options, Rows};
use super::{ColumnarWriter, IpcFile};
use crate::{
    encode::resolved_layout::{ResolvedLayout, ResolvedScalar, ResolvedStreamLayout},
    record::HasRType,
    v4::{
        self,
        fields::{DecodeField, ScalarType},
        types::{CStr, Char, Date, TimestampNs},
    },
    Compression, Error, Metadata, RecordRef, Result,
};

/// Synchronous Arrow IPC encoder for DBN version 4 records.
pub type Encoder<W> = ColumnarEncoder<IpcFile<W>>;
/// Builder for the DBN version 4 Arrow IPC encoder.
pub type EncoderBuilder<'a, W> = ColumnarEncoderBuilder<'a, IpcFile<W>>;

/// Columnar encoder for DBN version 4 records, reading each record's fields from the
/// stream layout. Use [`Encoder`] (Arrow IPC) or
/// [`parquet::v4::Encoder`](crate::encode::parquet::v4::Encoder).
///
/// The rtype and thus the columns are fixed when the encoder is built from the
/// metadata's schema. Encoding a record of any other rtype returns an error.
pub struct ColumnarEncoder<B: ColumnarWriter> {
    batches: Batches<B, LayoutRows>,
}

/// Builder for the DBN version 4 columnar encoders. See [`EncoderBuilder`] and
/// [`parquet::v4::EncoderBuilder`](crate::encode::parquet::v4::EncoderBuilder).
pub struct ColumnarEncoderBuilder<'a, B: ColumnarWriter> {
    writer: B::Inner,
    metadata: &'a Metadata,
    options: Options,
}

impl<'a, B: ColumnarWriter> ColumnarEncoderBuilder<'a, B> {
    /// Creates a new builder for records described by `metadata`'s layout and schema.
    /// The metadata is embedded as JSON under the `databento:metadata` key in the
    /// output file's schema.
    pub fn new(writer: B::Inner, metadata: &'a Metadata) -> Self {
        Self {
            writer,
            metadata,
            options: Options::default(),
        }
    }

    /// Sets the number of records per Arrow record batch.
    /// Defaults to 65,536.
    pub fn batch_size(mut self, size: NonZeroUsize) -> Self {
        self.options.batch_size = size;
        self
    }

    /// Sets whether price fields are written as `Float64` (scaled). Defaults to
    /// `false` (`Int64` with fixed-point metadata).
    pub fn pretty_px(mut self, pretty_px: bool) -> Self {
        self.options.pretty_px = pretty_px;
        self
    }

    /// Sets whether the schema gets a trailing nullable `symbol` column, populated by
    /// [`encode_ref_with_sym`](ColumnarEncoder::encode_ref_with_sym).
    ///
    /// Defaults to `false`. When `true`, the methods without a symbol return an error;
    /// when `false`, the methods with a symbol return an error.
    pub fn with_symbol(mut self, with_symbol: bool) -> Self {
        self.options.with_symbol = with_symbol;
        self
    }

    /// Sets the compression codec. Defaults to no compression.
    ///
    /// `Compression::Zstd` maps to Zstd level 3 for Parquet and to ZSTD body
    /// compression for Arrow IPC.
    pub fn compression(mut self, compression: Compression) -> Self {
        self.options.compression = compression;
        self
    }

    /// Sets additional key-value pairs to embed in the output file's schema metadata
    /// alongside the DBN metadata. Defaults to none.
    ///
    /// [`build()`](Self::build) returns an error if any key is `databento:metadata`.
    pub fn extra_metadata(mut self, extra_metadata: HashMap<String, String>) -> Self {
        self.options.extra_metadata = extra_metadata;
        self
    }

    /// Builds the encoder and writes the file header.
    ///
    /// # Errors
    /// This function returns an error if the metadata has no schema, carries no stream
    /// layout, the layout is invalid, doesn't describe the schema, or contains a
    /// field the encoder doesn't support, if an
    /// [`extra_metadata()`](Self::extra_metadata) key is `databento:metadata`, or if it
    /// fails to write to the underlying writer.
    pub fn build(self) -> Result<ColumnarEncoder<B>> {
        let Some(schema) = self.metadata.schema else {
            return Err(Error::encode(
                "can't encode columnar format with mixed schemas; a single schema is required",
            ));
        };
        let stream_layout = ResolvedStreamLayout::from_metadata(self.metadata)?;
        let rtype = self
            .metadata
            .layout
            .as_ref()
            .and_then(|layout| layout.schema_record_layout(schema))
            .ok_or_else(|| {
                Error::encode(format!("stream layout has no record layout for {schema}"))
            })?
            .rtype;
        let layout = stream_layout.get(rtype)?.clone();
        let mut fields = Vec::with_capacity(layout.columns.len());
        for column in &layout.columns {
            (ColumnFns::new(column.scalar.ty).field)(
                &column.name,
                self.options.pretty_px,
                &mut fields,
            );
        }
        let capacity = self.options.batch_size.get() * usize::from(layout.record_size);
        let rows = Box::new(LayoutRows {
            layout,
            bytes: Vec::with_capacity(capacity),
        });
        Ok(ColumnarEncoder {
            batches: Batches::open(
                self.writer,
                fields,
                rows,
                self.options,
                Some(metadata_json(self.metadata)),
            )?,
        })
    }
}

impl<B: ColumnarWriter> ColumnarEncoder<B> {
    /// Creates a builder for records described by `metadata`'s layout and schema.
    pub fn builder(writer: B::Inner, metadata: &Metadata) -> ColumnarEncoderBuilder<'_, B> {
        ColumnarEncoderBuilder::new(writer, metadata)
    }

    /// Returns `true` if the encoder has been closed.
    pub fn is_closed(&self) -> bool {
        self.batches.is_closed()
    }

    /// Returns a reference to the underlying writer.
    pub fn get_ref(&self) -> &B::Inner {
        self.batches.get_ref()
    }

    /// Returns a mutable reference to the underlying writer.
    pub fn get_mut(&mut self) -> &mut B::Inner {
        self.batches.get_mut()
    }

    /// Encodes a single record.
    ///
    /// # Errors
    /// This function returns an error if `record`'s header describes a record of a
    /// different size, the encoder was built
    /// [`with_symbol(true)`](ColumnarEncoderBuilder::with_symbol), the record's rtype
    /// differs from the schema's, the record is shorter than its layout, or it fails to
    /// write to the underlying writer.
    pub fn encode_record<R>(&mut self, record: &R) -> Result<()>
    where
        R: HasRType<Header = v4::RecordHeader>,
    {
        crate::encode::record_bytes(record)?;
        self.encode_record_ref(RecordRef::from(record))
    }

    /// Encodes a single record.
    ///
    /// # Errors
    /// This function returns an error if the encoder was built
    /// [`with_symbol(true)`](ColumnarEncoderBuilder::with_symbol), the record's rtype
    /// differs from the schema's, the record is shorter than its layout, or it fails to
    /// write to the underlying writer.
    pub fn encode_record_ref(&mut self, record: RecordRef<'_, v4::RecordHeader>) -> Result<()> {
        self.batches
            .append(|rows| rows.push(record), "encode_ref_with_sym")
    }

    /// Encodes a single record along with the record's text symbol.
    ///
    /// # Errors
    /// This function returns an error if `record`'s header describes a record of a
    /// different size, the encoder wasn't built
    /// [`with_symbol(true)`](ColumnarEncoderBuilder::with_symbol), the record's rtype
    /// differs from the schema's, the record is shorter than its layout, or it fails to
    /// write to the underlying writer.
    pub fn encode_record_with_sym<R>(&mut self, record: &R, symbol: Option<&str>) -> Result<()>
    where
        R: HasRType<Header = v4::RecordHeader>,
    {
        crate::encode::record_bytes(record)?;
        self.encode_ref_with_sym(RecordRef::from(record), symbol)
    }

    /// Encodes a single record along with the record's text symbol.
    ///
    /// # Errors
    /// This function returns an error if the encoder wasn't built
    /// [`with_symbol(true)`](ColumnarEncoderBuilder::with_symbol), the record's rtype
    /// differs from the schema's, the record is shorter than its layout, or it fails to
    /// write to the underlying writer.
    pub fn encode_ref_with_sym(
        &mut self,
        record: RecordRef<'_, v4::RecordHeader>,
        symbol: Option<&str>,
    ) -> Result<()> {
        self.batches
            .append_with_sym(|rows| rows.push(record), symbol, "encode_record_ref")
    }

    /// Writes any buffered records as a batch and flushes the underlying writer
    /// without finalizing the file.
    ///
    /// # Errors
    /// This function returns an error if the encoder has been closed or it fails to
    /// write to the underlying writer.
    pub fn flush(&mut self) -> Result<()> {
        self.batches.flush()
    }

    /// Flushes any buffered records and finalizes the file. Calling this a second
    /// time has no effect.
    ///
    /// # Errors
    /// Returns an error if flushing or closing the writer fails.
    pub fn close(&mut self) -> Result<()> {
        self.batches.close()
    }
}

impl<B: ColumnarWriter> Drop for ColumnarEncoder<B> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

struct LayoutRows {
    layout: ResolvedLayout,
    bytes: Vec<u8>,
}

impl LayoutRows {
    fn push(&mut self, record: RecordRef<'_, v4::RecordHeader>) -> Result<()> {
        let rtype = record.header().rtype;
        if rtype != self.layout.rtype {
            return Err(Error::encode(format!(
                "expected records with rtype {:#06X}, but found rtype {rtype:#06X}. Mixed rtypes cannot be encoded in Parquet or Arrow",
                self.layout.rtype
            )));
        }
        self.bytes
            .extend_from_slice(self.layout.bytes(record.as_ref())?);
        Ok(())
    }

    fn rows(&self) -> ChunksExact<'_, u8> {
        self.bytes
            .chunks_exact(usize::from(self.layout.record_size))
    }
}

impl Rows for LayoutRows {
    fn len(&self) -> usize {
        self.rows().len()
    }

    fn take_columns(&mut self, pretty_px: bool, out: &mut Vec<ArrayRef>) {
        for column in &self.layout.columns {
            (ColumnFns::new(column.scalar.ty).column)(&column.scalar, self.rows(), pretty_px, out);
        }
        self.bytes.clear();
    }
}

struct ColumnFns {
    field: fn(&str, bool, &mut Vec<Field>),
    column: fn(&ResolvedScalar, ChunksExact<'_, u8>, bool, &mut Vec<ArrayRef>),
}

impl ColumnFns {
    fn new(ty: ScalarType) -> Self {
        match ty {
            ScalarType::U8 => Self::of::<u8, u8>(),
            ScalarType::U16 => Self::of::<u16, u16>(),
            ScalarType::U32 => Self::of::<u32, u32>(),
            ScalarType::U64 => Self::of::<u64, u64>(),
            ScalarType::I8 => Self::of::<i8, i8>(),
            ScalarType::I16 => Self::of::<i16, i16>(),
            ScalarType::I32 => Self::of::<i32, i32>(),
            ScalarType::I64 => Self::of::<i64, i64>(),
            ScalarType::F32 => Self::of::<f32, f32>(),
            ScalarType::F64 => Self::of::<f64, f64>(),
            ScalarType::Decimal => Self::of::<i64, FixedPrice>(),
            ScalarType::Timestamp => Self::of::<TimestampNs, UnixNanos>(),
            ScalarType::Date => Self::of::<Date, UnixDays>(),
            ScalarType::Char => Self::of::<Char, CChar>(),
            ScalarType::Str => Self::of::<CStr, CStr>(),
        }
    }

    fn of<T, A>() -> Self
    where
        T: DecodeField,
        for<'a> T::Value<'a>: Default,
        A: for<'a> ArrowField<T::Value<'a>>,
    {
        Self {
            field: <A as ArrowField<T::Value<'static>>>::fields,
            column: column::<T, A>,
        }
    }
}

fn column<T, A>(
    scalar: &ResolvedScalar,
    rows: ChunksExact<'_, u8>,
    pretty_px: bool,
    out: &mut Vec<ArrayRef>,
) where
    T: DecodeField,
    for<'a> T::Value<'a>: Default,
    A: for<'a> ArrowField<T::Value<'a>>,
{
    let values: Vec<_> = rows
        .map(|row| scalar.decode::<T>(row).unwrap_or_default())
        .collect();
    A::columns(&values, |v| v, pretty_px, out);
}
