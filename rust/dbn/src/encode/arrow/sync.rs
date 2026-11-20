//! Synchronous columnar encoder for DBN records.

use std::any::Any;
use std::collections::HashMap;
use std::io::Write;
use std::marker::PhantomData;
use std::num::NonZeroUsize;
use std::sync::Arc;

use arrow::array::{ArrayRef, RecordBatch, StringBuilder};
use arrow::datatypes::{DataType, Field, Schema as ArrowSchema, SchemaRef};

use super::serialize::ArrowSerialize;
use super::METADATA_KEY;
use crate::encode::{
    json::serialize::to_json_in_buf, DbnEncodable, EncodeDbn, EncodeRecord, EncodeRecordRef,
    EncodeRecordTextExt,
};
use crate::{
    rtype_dispatch, schema_dispatch, v3, Compression, Error, Metadata, RecordRef, Result, Schema,
    DBN_VERSION,
};

/// Columnar encoder for DBN records. Use
/// [`ArrowEncoder`](crate::encode::ArrowEncoder) (Arrow IPC) or
/// [`ParquetEncoder`](crate::encode::ParquetEncoder).
///
/// The record type and thus the schema are fixed when the encoder is built from
/// the DBN [`Schema`], `ts_out` flag, and version. Encoding a record of any other
/// type returns an error.
pub struct Encoder<B: ColumnarWriter> {
    batches: Batches<B, dyn AnyRows>,
}

/// Builder for the columnar encoders. See [`ArrowEncoderBuilder`](crate::encode::arrow::EncoderBuilder)
/// and [`ParquetEncoderBuilder`](crate::encode::parquet::EncoderBuilder).
pub struct EncoderBuilder<B: ColumnarWriter> {
    writer: B::Inner,
    options: Options,
    metadata_json: Option<String>,
    schema: Option<Schema>,
    ts_out: bool,
    version: u8,
    _format: PhantomData<B>,
}

impl<B: ColumnarWriter> EncoderBuilder<B> {
    /// Creates a new builder.
    pub fn new(writer: B::Inner) -> Self {
        Self {
            writer,
            options: Options::default(),
            metadata_json: None,
            schema: None,
            ts_out: false,
            version: DBN_VERSION,
            _format: PhantomData,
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

    /// Sets whether the schema gets a trailing nullable `symbol` column,
    /// populated by [`encode_record_with_sym`](EncodeRecordTextExt::encode_record_with_sym).
    ///
    /// Defaults to `false`. When `true`, plain
    /// [`encode_record`](EncodeRecord::encode_record) calls return an error;
    /// when `false`, `encode_record_with_sym` returns an error.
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

    /// Sets the schema, `ts_out`, and version from a DBN [`Metadata`] and embeds the
    /// metadata as JSON under the `databento:metadata` key in the output file's schema.
    /// Equivalent to calling [`schema()`](Self::schema), [`ts_out()`](Self::ts_out), and
    /// [`version()`](Self::version) with the respective fields.
    pub fn metadata(mut self, metadata: &Metadata) -> Self {
        self.metadata_json = Some(metadata_json(metadata));
        self.schema = metadata.schema;
        self.ts_out = metadata.ts_out;
        self.version = metadata.version;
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

    /// Sets the DBN schema, which determines the record type and columns. Required.
    pub fn schema(mut self, schema: Schema) -> Self {
        self.schema = Some(schema);
        self
    }

    /// Sets whether records have an appended `ts_out`, adding a `ts_out` column.
    /// Defaults to `false`.
    pub fn ts_out(mut self, ts_out: bool) -> Self {
        self.ts_out = ts_out;
        self
    }

    /// Sets the DBN version, which determines the columns for schemas whose record
    /// changed between versions. Defaults to the current version.
    pub fn version(mut self, version: u8) -> Self {
        self.version = version;
        self
    }

    /// Builds the encoder and writes the file header.
    ///
    /// # Errors
    /// This function returns an error if no schema was set, if an
    /// [`extra_metadata()`](Self::extra_metadata) key is `databento:metadata`, or if
    /// it fails to write to the underlying writer.
    pub fn build(self) -> Result<Encoder<B>> {
        let Some(schema) = self.schema else {
            return Err(Error::encode(
                "can't encode columnar format with mixed schemas; a single schema is required",
            ));
        };
        let (fields, rows) = schema_dispatch!(
            schema,
            version: self.version,
            ts_out: self.ts_out,
            rows_for(self.options.pretty_px, self.options.batch_size.get())
        );
        Ok(Encoder {
            batches: Batches::open(self.writer, fields, rows, self.options, self.metadata_json)?,
        })
    }
}

impl<B: ColumnarWriter> Encoder<B> {
    /// Creates a builder for configuring an `Encoder` object.
    pub fn builder(writer: B::Inner) -> EncoderBuilder<B> {
        EncoderBuilder::new(writer)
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

    /// Flushes any buffered records and finalizes the file. Calling this a second
    /// time has no effect.
    ///
    /// # Errors
    /// Returns an error if flushing or closing the writer fails.
    pub fn close(&mut self) -> Result<()> {
        self.batches.close()
    }

    fn append_record<R: DbnEncodable>(&mut self, record: &R, hint: &str) -> Result<()> {
        self.batches
            .append(|rows| rows.push(record, std::any::type_name::<R>()), hint)
    }

    fn encode_with_ts_out<R: DbnEncodable + v3::HasRType + crate::RecordMut + Clone>(
        &mut self,
        rec: &R,
        ts_out: u64,
    ) -> Result<()> {
        self.encode_record(&crate::WithTsOut::new(rec.clone(), ts_out))
    }
}

impl<B: ColumnarWriter> EncodeRecord for Encoder<B> {
    fn encode_record<R: DbnEncodable>(&mut self, record: &R) -> Result<()> {
        self.append_record(record, "encode_record_with_sym")
    }

    fn flush(&mut self) -> Result<()> {
        self.batches.flush()
    }
}

impl<B: ColumnarWriter> EncodeRecordRef for Encoder<B> {
    fn encode_record_ref(&mut self, record: RecordRef) -> Result<()> {
        rtype_dispatch!(record, self.append_record("encode_ref_with_sym"))?
    }

    unsafe fn encode_record_ref_ts_out(&mut self, record: RecordRef, ts_out: bool) -> Result<()> {
        rtype_dispatch!(record, ts_out: ts_out, self.encode_record())?
    }

    fn encode_record_ref_with_ts_out(&mut self, record: RecordRef, ts_out: u64) -> Result<()> {
        rtype_dispatch!(record, self.encode_with_ts_out(ts_out))?
    }
}

impl<B: ColumnarWriter> EncodeDbn for Encoder<B> {}

impl<B: ColumnarWriter> EncodeRecordTextExt for Encoder<B> {
    fn encode_record_with_sym<R: DbnEncodable>(
        &mut self,
        record: &R,
        symbol: Option<&str>,
    ) -> Result<()> {
        self.batches.append_with_sym(
            |rows| rows.push(record, std::any::type_name::<R>()),
            symbol,
            "encode_record",
        )
    }
}

impl<B: ColumnarWriter> Drop for Encoder<B> {
    fn drop(&mut self) {
        // Best effort: call `close()` to surface errors
        let _ = self.close();
    }
}

pub(super) struct Options {
    pub batch_size: NonZeroUsize,
    pub pretty_px: bool,
    pub with_symbol: bool,
    pub compression: Compression,
    pub extra_metadata: HashMap<String, String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            batch_size: DEFAULT_BATCH_SIZE,
            pretty_px: false,
            with_symbol: false,
            compression: Compression::None,
            extra_metadata: HashMap::new(),
        }
    }
}

pub(super) struct Batches<B, R: ?Sized> {
    writer: B,
    is_closed: bool,
    schema: SchemaRef,
    rows: Box<R>,
    symbol: Option<StringBuilder>,
    pretty_px: bool,
    batch_size: usize,
}

impl<B: ColumnarWriter, R: Rows + ?Sized> Batches<B, R> {
    pub fn open(
        writer: B::Inner,
        mut fields: Vec<Field>,
        rows: Box<R>,
        options: Options,
        metadata_json: Option<String>,
    ) -> Result<Self> {
        if options.extra_metadata.contains_key(METADATA_KEY) {
            return Err(Error::encode(format!(
                "key '{METADATA_KEY}' is reserved for the DBN metadata"
            )));
        }
        let mut metadata = options.extra_metadata;
        metadata.extend(metadata_json.map(|json| (METADATA_KEY.to_owned(), json)));
        let batch_size = options.batch_size.get();
        let symbol = options.with_symbol.then(|| {
            fields.push(Field::new("symbol", DataType::Utf8, true));
            StringBuilder::with_capacity(batch_size, 0)
        });
        let schema = Arc::new(ArrowSchema::new_with_metadata(fields, metadata));
        let writer = B::open(writer, schema.clone(), options.compression)?;
        Ok(Self {
            writer,
            is_closed: false,
            schema,
            rows,
            symbol,
            pretty_px: options.pretty_px,
            batch_size,
        })
    }

    pub fn is_closed(&self) -> bool {
        self.is_closed
    }

    pub fn get_ref(&self) -> &B::Inner {
        self.writer.get_ref()
    }

    pub fn get_mut(&mut self) -> &mut B::Inner {
        self.writer.get_mut()
    }

    pub fn append(&mut self, push: impl FnOnce(&mut R) -> Result<()>, hint: &str) -> Result<()> {
        self.writer()?;
        if self.symbol.is_some() {
            return Err(Error::encode(format!(
                "Encoder configured with with_symbol(true); use {hint}"
            )));
        }
        push(&mut self.rows)?;
        self.write_batch_if_full()
    }

    pub fn append_with_sym(
        &mut self,
        push: impl FnOnce(&mut R) -> Result<()>,
        symbol: Option<&str>,
        hint: &str,
    ) -> Result<()> {
        self.writer()?;
        let Some(symbol_column) = &mut self.symbol else {
            return Err(Error::encode(format!(
                "Encoder not configured with with_symbol(true); use {hint}"
            )));
        };
        push(&mut self.rows)?;
        symbol_column.append_option(symbol);
        self.write_batch_if_full()
    }

    pub fn flush(&mut self) -> Result<()> {
        if self.rows.len() > 0 {
            self.write_batch()?;
        }
        self.writer()?.flush()
    }

    pub fn close(&mut self) -> Result<()> {
        if self.is_closed {
            return Ok(());
        }
        self.is_closed = true;
        if self.rows.len() > 0 {
            let batch = self.finish_batch()?;
            self.writer.write(&batch)?;
        }
        self.writer.close()
    }

    fn writer(&mut self) -> Result<&mut B> {
        if self.is_closed {
            Err(Error::encode("columnar encoder has already been closed"))
        } else {
            Ok(&mut self.writer)
        }
    }

    fn write_batch(&mut self) -> Result<()> {
        let batch = self.finish_batch()?;
        self.writer()?.write(&batch)
    }

    fn write_batch_if_full(&mut self) -> Result<()> {
        if self.rows.len() >= self.batch_size {
            self.write_batch()?;
        }
        Ok(())
    }

    fn finish_batch(&mut self) -> Result<RecordBatch> {
        let mut columns = Vec::with_capacity(self.schema.fields().len());
        self.rows.take_columns(self.pretty_px, &mut columns);
        if let Some(symbol) = &mut self.symbol {
            columns.push(Arc::new(symbol.finish()));
        }
        RecordBatch::try_new(self.schema.clone(), columns)
            .map_err(|e| Error::arrow(e, "finishing Arrow batch"))
    }
}

pub(super) fn metadata_json(metadata: &Metadata) -> String {
    let mut json = String::new();
    to_json_in_buf(&mut json, metadata, false, false, false);
    json.pop();
    json
}

/// Default number of records buffered before a batch is written.
pub(crate) const DEFAULT_BATCH_SIZE: NonZeroUsize = NonZeroUsize::new(65_536).unwrap();

/// A columnar file format that consumes Arrow [`RecordBatch`]es. Implemented by
/// [`IpcFile`](super::IpcFile) and [`ParquetFile`](crate::encode::parquet::ParquetFile).
pub trait ColumnarWriter: private::Sealed + Sized {
    /// The underlying byte sink.
    type Inner: Write + Send;

    /// Opens a new file writing to `writer`. Any key-value metadata on `schema` is
    /// embedded in the file.
    ///
    /// # Errors
    /// This function returns an error if `compression` isn't supported by the format
    /// or if it fails to write the file header to `writer`.
    fn open(writer: Self::Inner, schema: SchemaRef, compression: Compression) -> Result<Self>;
    /// Writes a batch of records.
    ///
    /// # Errors
    /// This function returns an error if it fails to write `batch` to the underlying
    /// writer.
    fn write(&mut self, batch: &RecordBatch) -> Result<()>;
    /// Flushes any buffered output to the underlying writer without finalizing
    /// the file.
    ///
    /// # Errors
    /// This function returns an error if it fails to flush the underlying writer.
    fn flush(&mut self) -> Result<()>;
    /// Finalizes the file (writes footer, magic bytes, etc.). Must be called at
    /// most once.
    ///
    /// # Errors
    /// This function returns an error if it fails to write the file footer to the
    /// underlying writer.
    fn close(&mut self) -> Result<()>;
    /// Returns a reference to the underlying writer.
    fn get_ref(&self) -> &Self::Inner;
    /// Returns a mutable reference to the underlying writer.
    fn get_mut(&mut self) -> &mut Self::Inner;
}

pub(super) trait Rows: Send {
    fn len(&self) -> usize;
    /// Builds the columns from the buffered records and clears the buffer.
    fn take_columns(&mut self, pretty_px: bool, out: &mut Vec<ArrayRef>);
}

trait AnyRows: Rows {
    fn push(&mut self, record: &dyn Any, type_name: &str) -> Result<()>;
}

struct TypedRows<R>(Vec<R>);

impl<R> AnyRows for TypedRows<R>
where
    R: ArrowSerialize + v3::HasRType + Clone + Send + 'static,
{
    fn push(&mut self, record: &dyn Any, type_name: &str) -> Result<()> {
        let Some(record) = record.downcast_ref::<R>() else {
            return Err(Error::encode(format!(
                "expected {} records, but found {type_name}. Mixed schemas cannot be encoded \
                 in Parquet or Arrow",
                std::any::type_name::<R>(),
            )));
        };
        self.0.push(record.clone());
        Ok(())
    }
}

impl<R> Rows for TypedRows<R>
where
    R: ArrowSerialize + v3::HasRType + Clone + Send + 'static,
{
    fn len(&self) -> usize {
        self.0.len()
    }

    fn take_columns(&mut self, pretty_px: bool, out: &mut Vec<ArrayRef>) {
        R::arrow_columns(&self.0, |r| r, pretty_px, out);
        self.0.clear();
    }
}

fn rows_for<R>(pretty_px: bool, capacity: usize) -> (Vec<Field>, Box<dyn AnyRows>)
where
    R: ArrowSerialize + v3::HasRType + Clone + Send + 'static,
{
    let mut fields = Vec::new();
    R::arrow_fields(pretty_px, &mut fields);
    (
        fields,
        Box::new(TypedRows::<R>(Vec::with_capacity(capacity))),
    )
}

mod private {
    use std::io::Write;

    pub trait Sealed {}

    impl<W: Write> Sealed for super::super::IpcFile<W> {}
    #[cfg(feature = "parquet")]
    impl<W: Write + Send> Sealed for crate::encode::parquet::ParquetFile<W> {}
}
