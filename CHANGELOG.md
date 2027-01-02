# Changelog

## 0.80.0 - Upcoming

### Enhancements
- Added `TradingEvent` variant `ReferencePriceFixing`

### Bug fixes
- Fixed `DbnFsm::space()` returning an empty slice when the buffer was full and the
  caller had taken only part of the last batch from `process_batch()`, or none of the
  buffered records
- Removed the `AsRef<[u8]>` implementation for `Metadata`, which exposed pointers and
  uninitialized memory instead of valid DBN. Use `DbnMetadataEncoder` to serialize
  metadata
- Fixed `DbnDecoder::set_upgrade_policy` and `AsyncDbnDecoder::set_upgrade_policy`
  leaving the metadata at the version of the previous policy when the new policy
  upgrades less, such as `AsIs` after `new()`
- Fixed `SymbolSplitter` dropping the symbols and mappings from each split's metadata
  when `stype_in` is `instrument_id`
- Fixed `--schema tbbo` in the `dbn` CLI filtering out TBBO records when decoding or
  upgrading to DBN version 4 (credit: @wtn)

## 0.79.0 - 2026-12-21

### Enhancements
- Added a date field type to DBN version 4 for the number of days since the UNIX
  epoch, with `UNDEF_DATE` as its null value
- Added the `ref_date` extension field to version 4 `StatMsg` with `raw_ref_date()` and
  `ref_date()` on `StatRec`
- Added `ref_date` and `pretty_ref_date` to Python `RecordV4`. `pretty_ref_date`
  returns a `datetime.date`
- Added DBN version 4 enum and bit set fields labeled by the stream layout

### Breaking changes
- Changed `ts_ref` in version 4 `StatMsg` to an extension field, so `StatRec::raw_ts_ref()`
  now returns an `Option` and version 4 `StatMsg` no longer implements `StatRec`

### Bug fixes
- Fixed `MetadataEncoder` silently truncating the metadata length when the encoded
  metadata exceeds `u32::MAX` bytes. It now returns an error before writing anything
- Fixed `MetadataEncoder::encoded_len()` returning a wrapped length for metadata over
  `u32::MAX` bytes
- Fixed `MetadataEncoder` writing corrupt metadata when `symbol_cstr_len` differs from
  the fixed width of DBN versions 1 to 3, or falls outside 1 to `u16::MAX` in version 4.
  It now returns an error, where before a width of 0 panicked

## 0.78.0 - 2026-12-15

### Enhancements
- Added DBN version 4 decoding to Python
  - `DBNDecoder` decodes version 4, returning `RecordV4` records and
    `RecordGroupHeader`s in stream order
  - Every field in the version 4 field registry can be read as a `RecordV4` attribute,
    or `None` if the record's stream doesn't declare it
  - Added `databento_dbn.v4` with a `RecordV4` subclass for each record type, such as
    `v4.TradeMsg`, for `isinstance` checks. Records of other rtypes are `RecordV4`
- Added `DbnV4Decoder_set_skip_framing_records()` to the C API for changing whether
  `DbnV4Decoder` skips framing records, such as record group headers, at any point in
  a stream
- Added `DbnFsm::set_skip_framing_records()`, previously only available through
  `DbnFsmBuilder::skip_framing_records()`
- Upgraded sync_wrapper to 1.0.3

### Breaking changes
- Removed `passthrough_framing_records` from `DbnV4DecoderOptions` in the C API in
  favor of `DbnV4Decoder_set_skip_framing_records()`

### Bug fixes
- Fixed Python `pretty_` timestamp attributes raising a `ValueError` when pandas isn't
  installed

## 0.77.0 - 2026-12-08

### Enhancements
- Added `v4::ResolvedRef` and `v4::Ref`, DBN version 4 record references that carry
  their rtype's `RecordIndex`, from `LayoutIndex::resolve()` and the v4 decoders'
  `decode_resolved()`. They read extension fields with `field()` and `field_at()`
  without an index argument, format every field the stream layout declares
  with `debug_with()`, and `Ref` implements the `*Rec` traits for every record type. They
  replace `DynFieldAccess`, the `*Offsets` types, and the `Resolved*Ref` types
- Added `layout_index()` to `DbnFsm` and the DBN decoders for the index they resolve
  DBN version 4 records against, and `DbnFsm::set_layout_index()` and
  `DbnFsmBuilder::layout_index()` for streams without metadata
- Added `LayoutIndex::rec_offset()` for resolving a field once across every rtype of a
  record type, for use with `Ref::field_at()`
- Added `DynField::has_type()` for checking a field's type when it's only known at
  runtime
- Changed `LayoutIndex::new()` and `Metadata::layout_index()` to return an error when a
  stream layout lacks a field required by its record type
- Changed `RecordBuf::set()` and `RecordBuf::from()` to store a copy of a DBN version 4
  record struct whose header describes extension fields as a record without them instead
  of panicking. Added `TryFrom<v4::ResolvedRef>` and `TryFrom<v4::Ref>` for copying a
  record with its extension fields
- Changed `DbnFsm::process_many_raw()` to work with version 4's header
- Changed DBN version 4 decoding to return an error for a record whose length isn't a
  multiple of 8 bytes, and stream layout validation to reject a record layout whose size
  with extension fields isn't a multiple of 8 bytes
- Added DBN version 4 support to the C API
  - Added `DbnV4Decoder` for decoding DBN versions 1 to 4 into version 4 records,
    optionally passing through framing records such as record group headers
  - Added `DbnRecordGroup_parse()` and `DbnMetadata_interval()` for reading version 4
    symbology
  - Added `DbnMetadata_layout()` for reading a stream layout's record types with their
    `Verdict`, its fields, and its wire format, and
    `DbnStreamLayoutInfo_offset_of()` for resolving a field's offset if the stream
    declares it with the expected type
  - Added `DbnV4Metadata_from_ref()` and `DbnRecordGroup_encode()` for encoding version
    4 metadata and record group headers
- Added the `@databento/dbn` Node.js package with a `DbnDecoder` that decodes DBN
  versions 1 to 3, raw or Zstandard-compressed, and returns each write's records in one
  buffer
- Improved the performance of decoding DBN records with `DbnFsm::process_batch()` and
  the DBN decoders' `decode_ref()`
- Improved performance of Arrow and Parquet encoding of character fields, such as
  `action` and `side` (credit: @WelokkDev)
- Upgraded async-compression to 0.4.54

### Breaking changes
- Changed `TsSymbolMap` and `PitSymbolMap` to use `u64` instrument IDs to support DBN
  version 4
- Changed `encode_record()` and `encode_records()` of the DBN encoders to return an
  error for a record whose header describes more bytes than the record holds, such as a
  copy of a record borrowed from a buffer with an appended `ts_out`
- Changed `RecordRef::from()` and `RecordRefMut::from()` to panic for a record whose
  header describes more bytes than the record holds
- Changed `RecordRefMut::from()` to only accept types implementing `HasRType`
- Changed `schema_from_rtype()` in the C API to take a 16-bit `rtype` to support DBN
  version 4

### Bug fixes
- Fixed `AsRef<[u8]>` for record structs reading past the struct when its header
  describes a longer record. It now returns only the struct's bytes
- Fixed `RecordRefMut::from()` pointing at the wrapper instead of the record when
  passed a `RecordRef`, `RecordRefMut`, `RecordEnum`, or other type that doesn't begin
  with a record header

## 0.76.0 - 2026-11-30

### Enhancements
- Added DBN version 4 support to Arrow IPC and Parquet encoding and to the `dbn` CLI's
  `--arrow` and `--parquet` output
- Added support for DBN version 4 record groups to the CLI with `--map-symbols` and
  when merging or splitting DBN output
- Added `RecordGroupHeader::intervals()` for decoding a record group's symbol intervals
  and `TsSymbolMap::apply_record_group()` for updating a symbol map with them
- Added off-exchange publishers for HKEX

### Bug fixes
- Fixed formatting `Px` with a precision of 0, which printed the raw fixed-precision
  value instead of the integer part of the price
- Fixed Arrow and Parquet encoding of timestamps above `i64::MAX`, which wrapped to
  negative values instead of being null
- Fixed Python `Transcoder` dropping records with a different `rtype` than the schema
  when transcoding single-schema DBN to Arrow or Parquet, such as `ohlcv-1m` records
  with the deprecated `0x11` rtype

## 0.75.0 - 2026-11-23

### Enhancements
- Added `ColumnarEncoderBuilder::extra_metadata()`,
  `DynEncoderBuilder::extra_columnar_metadata()`, and an `extra_columnar_metadata`
  parameter to the Python `Transcoder` for adding custom metadata to Arrow and Parquet
  output
- Added `leg_count()`, `leg_index()`, and `group()` to `InstrumentDefRec`, including for
  DBN version 4 definitions through `ResolvedInstrumentDefRef`
- Added `RecordHeaderMut` trait for setting record header fields for any DBN version
- Added `RType` and `InstrumentId` associated types to `RecordHeaderKind`

### Breaking changes
- Changed Arrow and Parquet encoding of empty fixed-length string fields from null to an
  empty string. These columns are no longer nullable
- Changed `DynFieldAccess::field()` and `field_at()` to return `u64` for timestamp
  fields and `c_char` for character fields instead of `TimestampNs` and `Char`

## 0.74.0 - 2026-11-17

### Enhancements
- Added a trait for each record type, e.g. `TradeRec` and `InstrumentDefRec`, for
  reading records of any DBN version through the same methods, and a `prelude` module
  for importing them
- Added nanosecond-precision symbology intervals to DBN version 4 metadata to support
  intraday symbology changes
  - Added `SymbolInterval` and `MetadataBuilder::intervals()`
  - Added `intervals` field to `Metadata`
  - `Metadata::upgrade()` to version 4 converts `mappings` into `intervals`
- Added record group symbology to DBN version 4 for symbology changes mid-stream
  - Added `encode_record_group_header()` to the version 4 `Encoder`, `RecordEncoder`,
    `AsyncEncoder`, and `AsyncRecordEncoder`
  - Added `with_symbol_map()` to the sync and async DBN `Decoder` for maintaining a
    `TsSymbolMap` from the metadata and record group symbology, which the decoder
    exposes through `symbol_map()`, `decode_ref_with_symbol()`, and the async
    `decode_record_ref_with_symbol()`
- Added `TsSymbolMap::retain_from()` for removing intervals that end at or before a
  timestamp
- Added `InstrumentDefOffsets`, `ImbalanceOffsets`, and `SymbolMappingOffsets` for
  reading DBN version 4 fields the compiled record structs don't hold, such as
  `raw_symbol`, `strike_price`, and `leg_side`. `ResolvedInstrumentDefRef`,
  `ResolvedImbalanceRef`, and `ResolvedSymbolMappingRef` bind a record to its offsets
  with `resolve()`
- Implemented `Record` and `RecordMut` for `RecordRefMut`, and `RecordMut` for
  `RecordBuf`, for the DBN version 4 `RecordHeader`
- Added support for `seek_to()` and `is_compressed()` to the sync and async
  `RecordDecoder` over a `DynReader` or `AsyncDynReader` when decoding DBN version 4
  records
- Added `StreamLayout::merge()` for combining the layouts of different record types,
  which `Metadata::merge()` uses to merge version 4 metadata of different schemas
- Added the DBN version 4 stream layout to JSON metadata as `layout`, which is `null`
  for earlier DBN versions. Parquet and Arrow metadata also include it
- Added `encode_record_with_sym()` and `encode_ref_with_sym()` to the version 4 JSON
  `Encoder` for adding a `symbol` field
- Added DBN version 4 support to the `dbn` CLI for DBN, CSV, and JSON output
  - `--upgrade 4` upgrades earlier DBN versions to version 4, including fragments
  - Merging, `--schema`, `--limit`, `--map-symbols`, and splitting by schema or time
    support version 4
- Optimized `MergeDecoder` and `MergeRecordDecoder` to reorder the advanced stream in
  place instead of removing and reinserting it
- Added `get_ref` and `get_mut` to `ArrowEncoder` and `ParquetEncoder` for accessing
  the underlying writer
- Added experimental Arrow IPC and Parquet encodings to the Python `Transcoder` with
  `encoding="arrow"` and `encoding="parquet"`
- Added support for free-threaded Python 3.15
- Changed the Python type stubs to use `typing.Self` for enum constructors, `Metadata.decode()`,
  and `Transcoder.__enter__()`
- Added new venues, datasets, and publishers for HKEX
- Upgraded async-compression to 0.4.52

### Breaking changes
- Moved the record methods that convert fields, such as `ts_recv()`, `action()`, and
  `price_f64()`, into the new record traits. Import them from the crate root or with
  `use dbn::prelude::*`
- Replaced `compat::InstrumentDefRec`, `compat::StatRec`, and `compat::SymbolMappingRec`
  with the record traits of the same names in the crate root, which cover DBN versions
  1 through 4
  - `InstrumentDefRec::channel_id()` returns a `u8`, and `asset()` and `security_type()`
    are methods of the version 1 through 3 structs
  - Removed `StatRec::UNDEF_STAT_QUANTITY`. `quantity()` returns `UNDEF_STAT_QUANTITY`
    for a null quantity in every version
- Changed the methods for the definition and imbalance fields DBN version 4 holds
  outside the compiled struct, such as `strike_price_f64()`, `leg_side()`, and
  `user_defined_instrument()`, to return an `Option`
- Added `intervals` field to `Metadata` for the symbology of a DBN version 4 stream
- Removed `NoSchemaBehavior::Broadcast`. `SchemaSplitter` now works with encoders of
  any DBN version
- Changed `is_heartbeat()` to check the message text when `code` is `SystemCode::Unset`
- Changed `--upgrade`/`-u` in the `dbn` CLI to require the DBN version to upgrade to,
  e.g. `--upgrade 3`
- Dropped support for Python 3.10, which has reached end of life

### Bug fixes
- Fixed panic when decoding, transcoding, or encoding a record whose length is shorter
  than its `rtype` requires. `rtype_dispatch!` now returns an error, so the Python
  `DBNDecoder` and `Transcoder` raise `DBNError` instead of `PanicException`
- Fixed decoder panicking instead of returning an error when upgrading a DBN version 1
  or 2 record whose length is shorter than its `rtype` requires (credit: @wtn)
- Fixed `RecordRef::as_enum()` and `RecordBuf::as_enum()` returning a reference past the
  end of a record whose length is shorter than its rtype's struct (credit: @samsonmaximus)
- Fixed DBN version 4 decoders rejecting streams with a symbol width greater than 71
  and reading definition and symbol mapping records dynamically when it was smaller
- Fixed DBN version 4 layout validation accepting a repacked compiled record layout
  smaller than its compiled struct
- Fixed `--zstd`/`-z` in the `dbn` CLI being ignored when the output encoding was
  inferred from the output path

## 0.73.0 - 2026-10-27

This version adds Apache Arrow and Apache Parquet encoding to the `dbn` crate and CLI.
It also adds decoders and DBN, JSON, and CSV encoders for the in-development DBN
version 4.
DBN version 3 remains the default.

### Enhancements
- Added Apache Arrow and Apache Parquet encoding support behind the `arrow` and
  `parquet` feature flags, respectively
  - Added `ArrowEncoder` and `ParquetEncoder` with builders for the batch size,
    compression, and `symbol` column
  - Added `OutputEncoding` enum, a superset of `Encoding` with `Arrow` and `Parquet`
    variants. `DynEncoder` and `DynEncoderBuilder` accept any `impl Into<OutputEncoding>`,
    so passing an `Encoding` continues to work
  - Added `--arrow`/`-A` and `--parquet`/`-P` flags to the `dbn` CLI, which also infers
    the formats from `.arrow`, `.feather`, and `.parquet` output paths. These formats
    reject `--omit-header`, `--metadata`, and fragment input
  - Added `Error::Arrow` and `Error::Parquet` variants
- Added `DynEncoder::finish()` to flush buffered records and finalize the output, which
  surfaces errors that dropping the encoder would swallow, and `SplitEncoder::finish()`
  to do the same for every `DynEncoder` sub-encoder
- Added `SizeSplitter` for splitting encoded output into parts by size, which can be
  nested in the other splitters
- Improved the performance of `SymbolSplitter` with metadata containing many symbols
- Added `decode::dbn::v4::Decoder`, `RecordDecoder`, `MetadataDecoder`, `AsyncDecoder`,
  `AsyncRecordDecoder`, and `AsyncMetadataDecoder` for reading DBN version 4 streams
- Added `UpgradeToV4` and `ExpectV4` variants to `VersionUpgradePolicy`. The version 4
  decoders default to `UpgradeToV4`, which decodes version 1-3 input into version 4
  records, and `ExpectV4` returns an error for input older than version 4
- Added a record header type parameter to `DecodeRecordRef`, `DecodeRecord`,
  `DecodeStream`, `DecodeDbn`, `AsyncDecodeRecordRef`, and `AsyncDecodeRecord`,
  defaulting to the version 3 `RecordHeader`, and implemented them for the version 4
  decoders. `MergeDecoder` and `MergeRecordDecoder` can merge version 4 decoders
- Added `encode::dbn::v4::Encoder`, `RecordEncoder`, `AsyncEncoder`, and `AsyncRecordEncoder`
  for writing DBN version 4 streams
- Added `encode::json::v4::Encoder` for encoding DBN version 4 records as JSON lines
- Added `encode::csv::v4::Encoder` for encoding DBN version 4 records as CSV or TSV
- Increased the maximum dataset code length in version 4 metadata to 37 characters
- Added a `version` parameter to `schema_dispatch!` for dispatching to the record types
  of DBN versions 1 and 2
- Implemented `Debug` for the sync and async DBN `Decoder`, `RecordDecoder`, and
  `MetadataDecoder`
- Changed `Transcoder` in the Python bindings to release the GIL while transcoding
- Upgraded async-compression to 0.4.51

### Breaking changes
- Added a `'static` bound to the `DbnEncodable` trait. All DBN record types satisfy it,
  but generic code that restates the trait's bounds needs to add `'static`
- Changed `DynEncoder` and `DynEncoderBuilder` to require `W: io::Write + Send`
  (previously `W: io::Write`). All standard writers (`File`, `BufWriter`, `Vec<u8>`)
  satisfy this bound
- The CSV `Encoder` now returns `Error::Encode` when `encode_record` and
  `encode_record_with_sym` are mismatched against the builder's `with_symbol`
  setting (previously, mismatches silently produced rows whose column count did
  not match the header). Existing callers that always pair `with_symbol(true)` with
  `encode_record_with_sym` and `with_symbol(false)` with `encode_record` are unaffected.
  The same strictness applies to the new parquet and arrow encoders
- Added required `into_sub_encoders()` method to the `Splitter` trait, which consumes the
  splitter and yields every active sub-encoder

### Bug fixes
- Fixed legacy DBZ metadata decoding allocating memory for the symbol mapping count
  before checking it against the input (credit: @Tyagiquamar)
- Fixed legacy DBZ metadata decoding allocating memory for the metadata length before
  reading the metadata
- Fixed the `requires-python` metadata of `databento_dbn` which prevented installation on
  Python 3.15

## 0.72.0 - 2026-10-13

### Enhancements
- Reduced the memory usage of `TsSymbolMap` for requests spanning many days
- Added `TsSymbolMap::get_for_ts()` for looking up a mapping by UNIX timestamp
- Added `TsSymbolMap::on_record()` and `TsSymbolMap::on_symbol_mapping()` for building a
  `TsSymbolMap` from live `SymbolMappingMsg` records
- Added `interval()` methods to `Schema` and `RType` in the Python bindings, which return
  the subsampling interval as a `datetime.timedelta` or `None`
- Added support for Python 3.15 to `databento_dbn`
- Added a preliminary `v4` module for the in-development DBN version 4
- Added `RecordHeaderKind` trait to abstract over different `RecordHeader`s
- Added `HasRType` and `Record` traits and `RecordRef`, `RecordRefMut`, and `RecordBuf`
  aliases to the `v1`, `v2`, and `v3` modules, bound to the v1-v3 `RecordHeader`
- Added a preliminary `layout` module for describing the fields of DBN version 4
  records
- Added `DynFieldAccess` and `LayoutIndex` for reading DBN version 4 record fields
  through a stream's layout
- Added `Tbbo` variant to `RType` for TBBO records in DBN version 4. Existing versions
  will continue to use the `Mbp1` rtype
- Added `RecordLayoutDesc` and `StructLayoutDesc` traits and derive macros,
  `StreamLayoutBuilder`, `RecordLayoutBuilder`, `StructLayoutBuilder`, and
  `v4::layouts::default_layout()` for building DBN version 4
  layouts from record structs
- Upgraded `pyo3` to 0.29.3
- Upgraded async-compression to 0.4.50

### Breaking changes
- Changed `TsSymbolMap::insert()` to take the `start` and `end` of the mapping as UNIX
  timestamps instead of dates, and `symbol` as `impl Into<String>` instead of
  `impl Into<Arc<String>>`
- `RecordRef`, `RecordRefMut`, and `RecordBuf` are generic over the record header
  layout, which defaults to the v1-v3 `RecordHeader`. `Record` has a new `Header`
  associated type naming the layout a record begins with. Generic code bounded on `T:
  HasRType` that downcasts a `RecordRef` or builds a `RecordBuf` needs `T: v3::HasRType`
- `RecordRef::new()`, `RecordRefMut::new()`, and their `unchecked_from_header()`
  constructors need the header specified
- `HasRType::has_rtype()` takes a `u16`, and `HasRType` no longer requires `RecordMut`
- The `RecordMut` trait now requires `Record` and `RecordMut::header_mut()` returns
  `&mut Self::Header`. Generic code for version 1-3 that uses `header_mut()` will need a
  `v3::HasRType` bound
- `DecodeRecord`, `DecodeStream`, and `AsyncDecodeRecord` decode v1-v3 records, so their
  generic methods require `T: v3::HasRType`
- `WithTsOut`, `transmute_record()`, `transmute_record_bytes()`, and
  `transmute_record_mut()` accept only v1-v3 records, and `InstrumentDefRec`,
  `StatRec`, and `SymbolMappingRec` extend `v3::HasRType`
- `dyn Record` requires naming the header, e.g. `dyn v3::Record`, which can also hold v1
  and v2 records since they share the same header
- Removed `From<&RecordEnum>` and `From<&RecordBuf>` for `RecordRef`, and `From<&mut
  RecordBuf>` for `RecordRefMut`. The blanket `From<&R> for RecordRef` covers every
  `Record`, including these
- Added `layout` field to `Metadata` for the record layouts of a DBN version 4 stream

### Deprecations
- Deprecated `TsSymbolMap::get()` in favor of `get_for_ts()`

## 0.71.0 - 2026-09-29

### Enhancements
- Upgraded async-compression to 0.4.48
- Upgraded zstd to 0.14

### Bug fixes
- Fixed build with some feature combinations, including `cargo test` with default
  features

### Deprecations
- Deprecated `dbn::decode::dbn::async_decode_record_ref_with_fsm`; `DbnFsm` can be
  used directly

## 0.70.0 - 2026-09-18

### Enhancements
- Added `DbnDecoder_process_many` to the C API for decoding a batch of records in a
  single call, which is significantly faster than calling `DbnDecoder_process` for each
  record
- Added `DbnDecoder_take_metadata` to the C API for taking ownership of the metadata
  after a `Metadata` result
- Sped up `decode_ref()` and `decode_record_ref()` on the sync and async record
  decoders, which now decode records in batches
- Added `DbnFsm::process_batch()` for decoding a batch of records in a single call,
  along with `has_buffered_record()` and `next_buffered_record()` for draining the
  batch
- Added new venue, dataset, and publishers for Databento Core Indices
- Upgraded async-compression to 0.4.44

### Breaking changes
- Replaced `Record::header()` with a method per header field: `raw_rtype()`,
  `publisher_id()`, `instrument_id()`, and `raw_ts_event()`, joining the existing
  `record_size()`, `rtype()`, and `publisher()`. `RecordRef`, `RecordRefMut`,
  `RecordBuf`, `RecordEnum`, and `RecordRefEnum` keep a `header()` method of their own,
  and concrete record types keep their `hd` field
- `Record::raw_rtype()` returns `u16` and `Record::instrument_id()` returns `u64`, wider
  than the corresponding `RecordHeader` fields, which are unchanged
- `RType::try_into_schema()` takes a `u16` and returns `None` for values outside the
  range of the `RecordHeader` `rtype` field
- Removed the `read_more` and `metadata` out parameters from `DbnDecoder_process`. Call
  `DbnDecoder_take_metadata` after a `Metadata` result

### Bug fixes
- Fixed `DbnFsm::process_all()` and `DbnFsm::process_many()` returning `Record` with no
  records instead of `ReadMore` when the buffer held no complete record
- Fixed unsound `RecordRefMut` accessors, which returned references outliving the borrow
  of `self` and let safe code hold two mutable references to the same record, or a
  shared reference aliasing a mutable one. `get_mut()` and `get_mut_unchecked()` now
  take `&mut self`, and `header()` returns a reference borrowing `self`
- Fixed undefined behavior when mutating a record through a `RecordRefMut`, where the
  write went through a pointer that permitted only reads, or that did not span the
  whole record
- Fixed `DbnFsm::process_all()` and `DbnFsm::process_many()` discarding the records
  decoded before an invalid record. They now return those records and the error on the
  following call, matching `DbnFsm::process()`

## 0.69.0 - 2026-09-01

### Enhancements
- Added `UnsubscribeAck` to the `SystemCode` enum for acknowledging unsubscribe requests

### Bug fixes
- Fixed unsound `AsRef<[u8]>` for `RecordBuf`, which produced a slice longer than the
  buffer when the header `length` written through `raw_buf_mut()` exceeded the capacity
- Fixed incorrect count in DBN metadata causing decoding to read into the start of
  records

## 0.68.0 - 2026-08-25

### Enhancements
- Added `MetadataEncoder::encoded_len()` for the number of bytes `encode()` will write
- Added `DbnMetadata_encode` and `DbnMetadata_encoded_size` to the C API for encoding
  metadata, including symbols, symbol mappings, and every symbology field
- Added `SType` to the generated C header
- Improved documentation for the `min_price_increment_amount` and `inst_attrib_value`
  fields

### Breaking changes
- Removed `encode_metadata` from the C API. Use `DbnMetadata_encode`, which takes a
  `DbnMetadataRef` describing the full metadata rather than only the dataset, schema,
  and start

## 0.67.0 - 2026-08-18

### Enhancements
- Added `LISTING_ID`, `ISSUER_ID`, and `SECURITY_ID` variants to `SType`, for use
  with the reference data API
- Added `DbnDecoder_reset` to the C API for decoding another stream with the same
  decoder

### Breaking changes
- Updated the minimum supported `tokio` version to 1.47, which was released one year ago

## 0.66.0 - 2026-08-11

### Enhancements
- Improved performance of record field accessors that convert a raw value to an enum, such
  as `side()`, `action()` and `rtype()`, by no longer copying the description when
  constructing the conversion error
- Improved performance of `Record::raw_index_ts()` for records with an unrecognized `rtype`
- Relaxed the bound on `From<&R> for RecordRef` from `R: HasRType` to `R: Record`, so a
  `RecordRef` can be constructed from any record type, including `RecordRef` itself
- Upgraded `pyo3` to 0.29.2

## 0.65.0 - 2026-08-04

### Enhancements
- Added `ReplayDataAgedOut` variant to `ErrorCode` for when the data for a replay
  subscription is no longer retained and the schema is incompatible with skipping records
- Added new publisher values for JPX
- Added a `zstd` feature, enabled by default, gating Zstandard compression and
  decompression, the DBZ format, and the `Dyn` readers, writers, decoders, and
  encoders
- Improved FFI library
  - The static library no longer bundles Zstandard
  - Added a `DBN_C_HEADER_DIR` environment variable to control where the generated
    `dbn.h` is written
  - Added `native-static-libs.txt` to the C static library release archives, recording
    the linker arguments the static library requires
  - Added a shared library to the `libdbn_c` release archives
- Upgraded `time` to 0.3.55
- Upgraded `pyo3` to 0.29.1

### Bug fixes
- Fixed `DbnMetadata_end` in the C API returning 0 for an unset query `end` instead of
  `UNDEF_TIMESTAMP`, the value it's encoded with on the wire

## 0.64.0 - 2026-07-28

### Enhancements
- Added a push-based decoder to the C API, where the caller owns the read loop
  and any decompression, feeding bytes in and draining decoded metadata and
  records out
- Added a `finish()` method to `DynWriter` to flush data and finalize the
  output stream. For compressed data this will write the zstandard end-of-frame
  block
- Added `finish()` method to the Python `Transcoder` and a context manager
  to call this method on exit. This will ensure compressed output contains the
  end-of-frame block
- Upgraded `time` to 0.3.54

### Breaking changes
- Replaced the file-descriptor-based `DbnDecoder_*` C API with the new
  push-based decoder; `DbnDecoder_create` now takes a `DbnDecoderOptions` and
  reports errors through a `DbnDecoderError` out parameter

### Bug fixes
- Fixed `AsRef<[u8]>` for concrete record types encoding only
  `size_of::<Self>()` bytes instead of the full `record_size()` from the header
  length, which dropped appended `ts_out` bytes and corrupted output when
  re-encoding a typed record decoded from a stream with `ts_out`

## 0.63.0 - 2026-07-14

### Enhancements
- Added an integer representation for `VersionUpgradePolicy`: the enum is now
  `repr(u8)` with discriminants starting at 1, derives `TryFromPrimitive` and
  `IntoPrimitive`, and in Python gained a `value` property, a `from_int`
  constructor, integer construction, and comparison against integers

## 0.62.0 - 2026-07-07

### Enhancements
- Added new publisher values for Cboe Titanium Cboe Global Indices Feed
- Added `StatType` variants `MwcbLevel1`, `MwcbLevel2`, and `MwcbLevel3`
- Added `StatType` variants `AuctionCollarReferencePrice`, `AuctionCollarUpperPrice`,
  and `AuctionCollarLowerPrice`
- Upgraded `time` to 0.3.53

### Breaking changes
- Renamed the following Venue, Dataset, and Publisher:
    - `CGIF` to `MAIN`
    - `CGIF.TITANIUM` to `MAIN.CGIF`
    - `CGIF.TITANIUM.CGIF` to `MAIN.CGIF.MAIN`
- Changed the default `size` field to 0 in `MboMsg`, `TradeMsg`, `Mbp1Msg`, `Mbp10Msg`,
  `BboMsg`, `Cmbp1Msg`, and `CbboMsg`

## 0.61.0 - 2026-06-16

### Enhancements
- Added `MatchAlgorithm` variant `Allocation`
- Upgraded `time` version to 0.3.49
- Upgraded `pyo3` to 0.29.0

## 0.60.0 - 2026-06-09

### Enhancements
- Added `RecordDecoder::seek_to` for absolute byte-offset seeking
- Added `is_compressed` helpers for dynamic DBN readers

## 0.59.0 - 2026-06-02

### Enhancements
- Added `encode_record_ref_with_ts_out` and `encode_record_refs_with_ts_out` methods to
  the `EncodeRecordRef` and `AsyncEncodeRecordRef` traits. The DBN encoder uses vectored
  I/O to append the `ts_out` timestamp without copying the record body, while
  CSV and JSON encoders serialize from a cloned struct as usual
- Added new venues, datasets, and publishers for US Equities Securities Information
  Processors

## 0.58.0 - 2026-05-12

### Enhancements
- Relaxed `TsSymbolMap::insert` to accept `impl Into<Arc<String>>` for the `symbol`
  parameter, allowing callers to pass a `String` directly
- Added flat per-level properties (`bid_px_00`, `pretty_ask_px_03`, etc.) to the
  Python `MBP1Msg`, `MBP10Msg`, `BBOMsg`, `CMBP1Msg`, and `CBBOMsg` record classes
  for parity with the DataFrame layout

## 0.57.0 - 2026-05-05

### Enhancements
- Added `INDEX` `InstrumentClass` variant
- Added `StatType` variants `INDICATIVE_CLOSE_PRICE` and `VENUE_SPECIFIC_PRICE_1`

## 0.56.0 - 2026-04-28

### Enhancements
- Added `DecodeRecordRef::decode_buf_iter()` for lazily iterating owned `RecordBuf`s
  via a standard `Iterator`
- Added `AsyncDecodeRecordRef::decode_stream()` for lazily decoding owned `RecordBuf`s
  via a `futures::Stream`
  - Added `async-stream` and `futures-core` dependencies (gated on `async` feature)
- Improved `DbnFsm` decode throughput by making `AlignedBuffer` shifts lazy,
  deferring the internal move to buffer refill boundaries (credit: @wtn)
- Added new publisher values for Cboe Titanium Cboe Global Indices Feed
- Added support for splitting files by year to `TimeSplitter`
- Improved Python `DBNDecoder.decode()` performance with pre-allocated output buffers
- Added `DBNDecoder.write_and_decode()` to combine write and decode in a single call
- Upgraded `pyo3` to 0.28.3
  - Declared free-threaded Python support on the `databento_dbn` extension module. Not
    yet building free-threaded wheels in CI

## 0.55.0 - 2026-04-21

### Enhancements
- Added new publisher values for OPRA MEMX MX2 Options and IEX Options
- Improved `DbnFsm` decode throughput on current-version data and `AsIs` workloads by
  caching whether the upgrade policy-version combination requires upgrading, skipping
  the per-record `upgrade_record` dispatch on the fast path (credit: @wtn)

### Bug fixes
- Removed unsound `Copy` and `Clone` implementations for `RecordRefMut`

## 0.54.0 - 2026-04-14

### Enhancements
- Added `RecordBuf`, an owned stack-allocated buffer for holding a DBN record of
  dynamic type. Complements `RecordRef` (borrowed, dynamic) and concrete types
  (owned, static). Supports `get()`, `try_get()`, `set()`, `upgrade()`, and
  cross-capacity `PartialEq`
- Added `RecordRefMut` for mutable non-owning references to DBN records
- Added `RecordRef::to_owned()` and `RecordRefMut::to_owned()` for converting
  borrowed records to an owned `RecordBuf`
- Added `Hash`, `PartialEq`, and `Eq` for `RecordRef`, including cross-type equality
  between `RecordBuf` and `RecordRef`
- Changed `RecordHeader` to be `Copy`

## 0.53.0 - 2026-04-07

### Enhancements
- Made `ts_out` a permanent field on all Python record types, replacing the
  dynamic `__dict__` attribute. `ts_out` returns an `int` (`UNDEF_TIMESTAMP` when
  not set)
- Removed `__dict__` from all Python record classes, eliminating a separate
  per-instance allocation
- `FlagSet` setter methods are now `const`, making it easier to define constants, e.g.
  `const FLAGS: FlagSet = FlagSet::empty().set_snapshot().set_last()`

### Breaking changes
- `record.ts_out` now returns `UNDEF_TIMESTAMP` instead of raising `AttributeError`
  when `ts_out` is not set. Code using `hasattr(record, "ts_out")` should check
  `record.ts_out != UNDEF_TIMESTAMP` instead
- `bytes(record)` now includes the 8-byte `ts_out` suffix when the record was
  created with `ts_out`. Code that separately appends `ts_out` bytes after
  `bytes(record)` should be updated to avoid double-writing
- Arbitrary attribute assignment on record instances is no longer supported

### Bug fixes
- Fixed memory leak around `ts_out` assignment

## 0.52.1 - 2026-03-31

### Enhancements
- Added `__index__` to all int-representable and char-backed Python enums, enabling
  use with `int()`, `hex()`, and as sequence indices

### Bug fixes
- Fixed memory leak in Python bindings where every record object leaked ~64 bytes
  due to a `pyo3` 0.28 regression in `#[pyclass(dict)]` deallocation. Downgraded
  `pyo3` to 0.27.2
- Removed unnecessary `dict` from `BidAskPair` and `ConsolidatedBidAskPair` Python
  classes
- Fixed Python type stubs to reflect that `record_size()` is a method, not a property
- Fixed Python type stubs for record fields to indicate which fields are writable
  (e.g. `publisher_id`, `instrument_id`, `price`, `size`) and added `@setter` stubs
  for enum fields (e.g. `action`, `side`)

## 0.52.0 - 2026-03-17

### Enhancements
- Added `SYMBOL_CSTR_LEN` constant and versioned variants (`SYMBOL_CSTR_LEN_V1`,
  `SYMBOL_CSTR_LEN_V2`, `SYMBOL_CSTR_LEN_V3`) to Python, including in each versioned
  module (`v1`, `v2`, `v3`) as `SYMBOL_CSTR_LEN`
- Added `v1`, `v2`, and `v3` submodule imports to `databento_dbn.__init__` so they are
  accessible as attributes (e.g. `databento_dbn.v1`)
- Upgraded `pyo3` version to 0.28.2

## 0.51.0 - 2026-03-03

### Enhancements
- Added logic to set `code` when upgrading version 1 `ErrorMsg` to newer versions
- Upgraded `async-compression` dependency version to 0.4.41
- Upgraded `time` version to 0.3.47

### Bug fixes
- Fixed miri issue with potential for unaligned data when decoding DBN through `DbnFsm`

## 0.50.0 - 2026-02-24

### Enhancements
- Added `SkippedRecordsAfterSlowReading` to the `ErrorCode` enum for gateway errors
  originating from slow client catch-up

## 0.49.0 - 2026-02-17

### Enhancements
- Added `encode_records` to `EncodeRecord` and `AsyncEncodeRecord` traits for more
  efficient batch encoding
- Added `encode_record_refs` to `EncodeRecordRef` and `AsyncEncodeRecordRef` traits with
  more efficient vectored I/O implementation for DBN
- Added support for decompressing Zstd in the Python `DBNDecoder` and new optional
  `compression` parameter

### Breaking changes
- Moved `encode_records` method from the `EncodeDbn` trait to `EncodeRecord`

## 0.48.0 - 2026-01-27

### Enhancements
- Added initial support for splitting DBN files:
  - Added new `SplitEncoder` that supports synchronous and asynchronous encoding
  - Added new `Splitter` trait that allows for extensible splitting of files while
    reusing the `SplitEncoder` boilerplate
  - Added `SchemaSplitter`, `SymbolSplitter`, and `TimeSplitter` which allow for
    different methods of splitting DBN files
  - Added split support to the CLI. For example:
    `dbn mbo.dbn --split-by week --output-pattern '{date}.json'` --json
- Added new publisher for Blue Ocean ATS (`OCEA_MEMOIR_OCEA`)

### Bug fixes
- Fixed issue where `AsyncDynReader` instances created from `with_buffer()` would only
  decode the first frame of multi-frame Zstandard files

## 0.47.0 - 2026-01-20

### Enhancements
- Changed the `__repr__` implementation of all records in Python to be more Pythonic
- Added new off-market publisher for Cboe Futures Exchange (`XCBF_PITCH_XOFF`)
- Added new `StatType` variants to be used by `XCBF.PITCH` dataset:
  - `UpperPriceLimit`
  - `LowerPriceLimit`
  - `BlockVolume`
  - `VenueSpecificVolume1`
- Upgraded `pyo3` version to 0.27.2
- Upgraded `time` version to 0.3.45

## 0.46.0 - 2026-01-06

### Breaking changes
- Added `DBNRecord` union type to Python which includes all record types
- Removed `Record` class from Python type stubs to match code: the record classes don't
  share a base class. Use `DBNRecord` instead.
- Removed `_DBNRecord` union type alias which only existed in typestub and wasn't
  importable. Use `DBNRecord | Metadata` instead

## 0.45.0 - 2025-12-09

### Enhancements
- Added new venue, dataset, and publisher for Cboe Futures Exchange (`XCBF.PITCH`)
- Added support for Python 3.14 to `databento_dbn`

## 0.44.0 - 2025-11-18

### Enhancements
- Added logic to set `code` when upgrading version 1 `SystemMsg` to newer versions
- Added `MergeRecordDecoder::with_hints` that allows hinting the minimum timestamp from
  each decoder
- Added `Dataset::publishers()` method to retrieve all `Publisher` values for a dataset

### Breaking changes
- Updated the minimum supported `tokio` version to 1.41, which was released one year ago

### Bug fixes
- Fixed bug in `DbnFsm::consume`, though it should have no impact

## 0.43.0 - 2025-10-22

### Enhancements
- Added export of `F_PUBLISHER_SPECIFIC` constant to Python
- Removed support for Python 3.9 in `databento-dbn` due to end of life
- Added explicit `Unset` variant for `SystemCode` and `ErrorCode`
- Changed Python getters for enum fields to return the underlying type when no known
  variant can be found. As a result, these getters no longer raise an exception
- Added `Default` implementation for `SystemCode` and `ErrorCode`

### Bug fixes
- Added missing Python type stubs for other flag constants

## 0.42.0 - 2025-09-23

### Enhancements
- Added `ts_index` and `pretty_ts_index` properties for records in Python which provides
  the timestamp that is most appropriate for indexing
- Upgraded `pyo3` version to 0.26.0

### Bug fixes
- Fixed type stub for `channel_id` in Python to allow `None`
- Fixed missing re-export for `record::TcbboMsg`

## 0.41.0 - 2025-08-26

### Enhancements
- Added `interval` method to `RType` and `Schema` to get the duration for subsampled
  schemas like `Ohlcv1H` and `Cbbo1S`

### Breaking changes
- Changed the default value for `channel_id` to be `u8::MAX` in `MboMsg` and `u16::MAX`
  elsewhere since 0 is a valid channel ID

### Bug fixes
- Changed default `inst_attrib_value` value from 0 to `i32::MAX` to match Rust

## 0.40.0 - 2025-08-19

### Enhancements
- Added `instrument_id` and `publisher_id` setters to all records in Python
- Added `DbnVersion` new type

### Breaking changes
- Removed `hd` property from records in Python. Header fields are accessible
  directly from the record
- Removed ability to directly instantiate most enums from an `int` in Python and coercion
  from `int` in `__eq__`. They can still be instantiated with the `from_int` class method.
  Write `Side.from_int(66)` instead of `Side(66)` and `Side.BID == Side.from_int(66)`
  instead of `Side.BID == 66`. Affected enums:
  - `Side`
  - `Action`
  - `InstrumentClass`
  - `MatchAlgorithm`
  - `UserDefinedInstrument`
  - `SecurityUpdateAction`
  - `SType`
  - `Schema`
  - `Encoding`
  - `Compression`
  - `TriState`
- Removed string coercion in `__init__` and `__eq__` for `RType`, `SystemCode`, and
  `ErrorCode` enums in Python. It can still be instantiated from a `str` with the
  `from_str` class method. Write `RType.from_str("mbo")`  instead of `RType("mbo")`
  and `RType.TRADES == RType.from_str("trades")` instead of `RType.TRADES == "trades"`

### Bug fixes
- Fixed `__init__` type signatures for `ErrorMsg` and `SystemMsg` in Python
- Added missing types to record `__init__` type signatures in Python
- Added `__init__` type stub for enums in Python
- Fixed `__hash__` implementation for Python enums to match that of their `char` or `int`
  representation

### Breaking changes
- Marked `ErrorCode` and `SystemCode` non-exhaustive to allow adding future variants
  without a breaking change
- Added `EndOfInterval` variant to `SystemCode` to notify when all OHLCV bars and
  subsampled BBO records have been published for a time interval

## 0.39.1 - 2025-08-12

### Enhancements
- Added `PUBLISHER_SPECIFIC` flag
- Improved JSON encoding performance
- Added a `Default` implementation for `SecurityUpdateAction`

## 0.39.0 - 2025-07-29

### Enhancements
- Added `side()` and `unpaired_side()` methods to `ImbalanceMsg` that convert the fields
  of the same name to the `Side` enum
- Added `pretty_auction_time` property in Python for `ImbalanceMsg`
- Added `Default` implementation for `StatUpdateAction`
- Added warnings to the floating-point getter methods' docstrings
- Added `action` and `ts_in_delta` getters to `BboMsg`
- Added `ts_recv` getter to `StatusMsg`
- Added missing floating-point price getters to `InstrumentDefMsg` record types from all
  DBN versions
- Added more floating-point price getters to `ImbalanceMsg`
- Added floating-point price getter to `StatMsg` and `v1::StatMsg`
- Standardize Python `__init__` type signatures
- Upgraded `async-compression` dependency version to 0.4.27

### Breaking changes
- Changed `SystemMsg::code()` and `ErrorMsg::code()` methods to return a `Result`
  instead of an `Option` to be consistent with other enum conversion methods
- Changed `auction_time` field in `ImbalanceMsg` to be formatted as a timestamp

### Bug fixes
- Fixed a regression where some enum constructors no longer raised a `DBNError` in
  Python
- Fixed typo in `RecordHeader`'s `rtype` docstring
- Removed error documentation from `ErrorMsg::new` because the function never returns an
  error

## 0.38.0 - 2025-07-22

### Breaking changes
- Renamed `Compression::ZStd` to `Zstd` for consistency
- Removed duplicated `flags` constants in `enums` module. Use the top-level `flags`
  constants instead
- Renamed to `SCHEMA_COUNT` to `Schema::COUNT`
- Changed `SystemMsg::code()` and `ErrorMsg::code()` methods to return a `Result`
  instead of an `Option` to be consistent with other enum conversion methods
- Changed `auction_time` field in `ImbalanceMsg` to be formatted as a timestamp

### Bug fixes
- Relaxed requirement of `input_version` parameter to the Python `Transcoder` to only
  be required when transcoding to CSV without `Metadata`, where previously it was always
  required when transcoding data without `Metadata`
- Added missing methods to Python for `StatUpdateAction` enum

## 0.37.1 - 2025-07-15

### Bug fixes
- Fixed issue where `RecordHeader` fields weren't accessible from Python

## 0.37.0 - 2025-07-15

### Breaking changes
- Renamed the following Venue, Dataset, and Publishers:
    - `XEER` to `XEEE`
    - `XEER.EOBI` to `XEEE.EOBI`
    - `XEER.EOBI.XEER` to `XEEE.EOBI.XEEE`
    - `XEER.EOBI.XOFF` to `XEEE.EOBI.XOFF`
- Renamed `CMBP1` constant to `CMBP_1` for consistency with `MBP_1` and `MBP_10`

### Bug fixes
- Fix buffer growth in `DbnFsm::write_all()`, which is used by Python
  `DBNDecoder.write()`

## 0.36.2 - 2025-07-08

### Enhancements
- Upgraded `async-compression` version to 0.4.25
- Upgraded `pyo3` version to 0.25.1

### Bug fixes
- Fixed change in behavior where Python `DBNDecoder.decode()` wouldn't always decode all
  available data on the first call

## 0.36.1 - 2025-06-17

### Bug fixes
- Updated conversion error messages in `TryFrom<RecordRef> for RecordRefEnum` for
  release of DBN version 3
- Updated `TryFrom<RecordRef> for RecordRefEnum` for versioning of `StatMsg`,
  `SystemMsg`, and  `ErrorMsg`
- Fixed conversion of `BboMsg` in `TryFrom<RecordRef> for RecordRefEnum`
- Implemented `AsyncDecodeRecordRef` and `AsyncDecodeRecord` for `AsyncDecoder` and
  `AsyncRecordDecoder`
- Fixed setting of `ts_out` property of `DbnFsm` based on decoded metadata. This
  was preventing `ts_out` from being correctly decoded in the Python `DBNDecoder`
- Fixed decoding of `ts_out` with first records in `DBNDecoder`

## 0.36.0 - 2025-06-10

### Enhancements
- Added support for width, fill, and padding when formatting `pretty::Ts`
- Added support for sign, precision, width, fill, and padding when formatting
  `pretty::Px`
- Optimized pretty formatting of prices and timestamps

### Breaking changes
- Moved core async decoding and encoding functionality to new traits to
  match the sync interface and present a standardized interface
  - Decoding: `AsyncDecodeRecordRef` and `AsyncDecodeRecord`
  - Encoding: `AsyncEncodeRecord`, `AsyncEncodeRecordRef`, and
    `AsyncEncodeRecordTextExt`

### Bug fixes
- Added missing Python type stubs for several leg properties of `InstrumentDefMsg`

## 0.35.1 - 2025-06-03

### Enhancements
- Documented `AsyncMetadataDecoder::decode`, `AsyncDecoder::new`, and
  `AsyncDecoder::with_upgrade_policy()` as now being cancellation safe
- Added `DbnFsm::reset()` method that resets state to facilitate reuse
- Added `DbnFsm::has_decoded_metadata()` method to check the internal
  state

### Bug fixes
- Fixed behavior where encoding metadata could lower the `version`
- Changed `DbnFsm::data()` to exclude all processed data
- Fixed `Metadata::upgrade()` behavior with `UpgradeToV2`

## 0.35.0 - 2025-05-28
This version marks the release of DBN version 3 (DBNv3), which is the new default.
Decoders support decoding all versions of DBN and the DBN encoders default to
upgrading the input to DBNv3.

### Enhancements
- Added a new `UpgradeToV3` `VersionUpgradePolicy` variant
- Consolidated DBN decoding logic in a new sans-I/O style state machine. All existing
  decoders now use `DbnFsm` internally
- Added an internal buffer to DBN decoders so wrapping the reader in a `BufReader` is no
  longer recommended
- Added `with_upgrade_policy()` construction methods to `MetadataDecoder` and
  `AsyncMetadataDecoder` to match other decoders
- Implemented conversion from `RecordRef` to `IoSlice` for use with
  `Write::write_vectored`
- Improved performance of the Python `DBNDecoder` by batching acquisition of the GIL for
  multiple records
- Added `version()` setter to `CsvEncoderBuilder` to configure the output version
- Upgraded `pyo3` version to 0.25.0

### Breaking changes
- Release of DBN version 3
  - Definition schema:
    - Updated `InstrumentDefMsg` with new `leg_` fields to support multi-leg strategy
      definitions.
    - Expanded `asset` to 11 bytes and `ASSET_CSTR_LEN` to match
    - Expanded `raw_instrument_id` to 64 bits to support more venues. Like other 64-bit
      integer fields, its value will now be quoted in JSON
    - Removed `trading_reference_date`, `trading_reference_price`, and
      `settl_price_type` fields which will be normalized in the statistics schema
    - Removed `md_security_trading_status` better served by the status schema
  - Statistics schema:
    - Updated `StatMsg` has an expanded 64-bit `quantity` field. Like other 64-bit
      integer fields, its value will now be quoted in JSON
    - The previous `StatMsg` has been moved to `v2::StatMsg` or `StatMsgV2`
  - Changed the default `VersionUpgradePolicy` to `UpgradeToV3`
  - Metadata will now always be encoded with a length divisible by 8 bytes for better
    alignment
  - Version 1 and 2 structs can be converted to version 3 structs with the `From` trait
- Added a `version` parameter to the `encode_header_for_schema()` method on `CsvEncoder`
  and `DynEncoder` to handle change in definition schema fields between versions
- Changed the return type of `DbnDecoder::from_file` and `AsyncDbnDecoder::from_file` to
  no longer include a `BufReader`
- The `set_upgrade_policy()` methods on `DbnDecoder`, `AsyncDbnDecoder`,
  `DbnRecordDecoder`, `AsyncDbnRecordDecoder` now return a `Result`
- Removed `compat::decode_record_ref`. It's recommended to use `DbnFsm` or the decoders
  directly
- Updated the minimum supported `tokio` version to 1.38, which was released one year ago

### Bug fixes
- Fixed conversion of `v1::StatMsg` to `v3::StatMsg`
- Changed default `upgrade_policy` of synchronous `DbnRecord`
- Fixed Python `Transcoder` not writing CSV header when `has_metadata=False`
- Removed incorrect `sequence` and `depth` Python type stubs for `CMBP1Msg` and `CBBOMsg`
- Fixed missing export of `Mbp1Msg` and `Mbp10Msg` from `v1`, `v2`, and `v3` modules

## 0.34.0 - 2025-05-13

### Enhancements
- Added a `v3::StatMsg` record with an expanded 64-bit `quantity` field
- Added `with_compression_level` methods to `DynWriter`, `AsyncDynWriter`, and
  `AsyncDynBufWriter`
- Added `DBN_VERSION` constants to each version module: `v1`, `v2`, and `v3`
- Added `UNDEF_STAT_QUANTITY` constants to each version module
- Added statistics compatibility trait `StatRec` for generalizing across different
  versions of the statistics record
- Added `AsRef<[u8]>` implementations for `RecordEnum` and `RecordRefEnum`
- Added new off-market publishers for Eurex and European Energy Exchange (EEX)

### Breaking changes
- Made `Record` a subtrait of `AsRef<[u8]>` as all records should be convertible to
  bytes

## 0.33.2 - 2025-05-06

### Enhancements
- Added `with_compression_level` methods to `DynWriter`, `AsyncDynWriter`, and
  `AsyncDynBufWriter`

### Bug fixes
- Fixed `AsyncDynBufWriter` interface

## 0.33.1 - 2025-04-29

### Enhancements
- Added `InstitutionalPrioritization` variant to `MatchAlgorithm`

## 0.33.0 - 2025-04-22

### Enhancements
- Added `SystemCode` and `ErrorCode` enums to indicate types of system and error
  messages
- Added `code()` methods to `SystemMsg` and `ErrorMsg` to retrieve the enum value if
  one exists and equivalent properties in Python
- Converting a `v1::SystemMsg` to a `v2::SystemMsg` now sets to `code` to the heartbeat
  value
- Added `ASSET_CSTR_LEN` constants for the size of `asset` field in `InstrumentDefMsg`
  in different DBN versions
- Added `encode_record_with_sym()`  method to `AsyncJsonEncoder` which encodes a record
  along with its text symbol to match the sync encoder

### Breaking changes
- Added `code` parameter to `SystemCode::new()` and `ErrorMsg::new()`
- Updated the `rtype_dispatch` and `schema_dispatch` macro invocations to look more like
  function invocation
- Increased the size of `asset` field in `v3::InstrumentDefMsg` from 7 to 11. The
  `InstrumentDefMsgV3` message size remains 520 bytes.

## 0.32.0 - 2025-04-14

### Enhancements
- Refactored the `rtype_dispatch` macro to be more flexible: it supports `ts_out`
  dispatching, async functions and methods, and now always verifies the record length
- Refactored the `schema_dispatch` macro to be more flexible: it supports `ts_out`
  dispatching and async functions and methods

### Deprecations
- Deprecated macros `rtype_async_dispatch`, `rtype_ts_out_dispatch`,
  `rtype_dispatch_with_ts_out`, `rtype_ts_out_async_dispatch`,
  `rtype_ts_out_method_dispatch`, and `rtype_ts_out_async_method_dispatch` in favor of
  an updated, more flexible `rtype_dispatch` macro

### Bug fixes
- Fixed `RType` variant names in Python to match `Schema`
- Added missing Python type declarations for `RType` variants
- Fixed issue with Python `_hidden_fields` definition that caused `KeyError: _reserved1_00`
  with `CMBP1Msg` and other records with `ConsolidatedBidAskPair`

## 0.31.0 - 2025-04-01

### Enhancements
- Added `Ord` and `PartialOrd` implementations for all enums and `FlagSet` to allow
  for use in ordered containers like `BTreeMap`
- Added `decode_records()` method to `AsyncDbnDecoder` and `AsyncDbnRecordDecoder`
  which is similar to the sync decoder methods of the same name
- Upgraded `pyo3` version to 0.24.1
- Upgraded `time` version to 0.3.41

### Breaking changes
- Removed deprecated `dataset` module. The top-level `Dataset` enum and its `const` `as_str()`
  method provide the same functionality for all datasets
- Removed deprecated `SymbolIndex::get_for_rec_ref()` method

### Bug fixes
- Fixed Python type annotation for `SystemMsg::is_heartbeat()` method that was previously
  annotated as a property

## 0.30.0 - 2025-03-25

### Enhancements
- Added support for mapping symbols from instrument definitions to `PitSymbolMap`
  with a new `on_instrument_def()` method
- Added instrument definition compatibility trait `InstrumentDefRec` for generalizing
  across different versions of the instrument definition record
- Upgraded `pyo3` version to 0.24.0

## 0.29.0 - 2025-03-17

### Enhancements
- Added new venues, datasets, and publishers for ICE Futures US, ICE Europe Financials
  products, Eurex, and European Energy Exchange (EEX)
- Added new `SkipBytes` and `AsyncSkipBytes` traits which are a subset of the `Seek`
  and `AsyncSeek` traits respectively, only supporting seeking forward from the current
  position

### Deprecations
- Deprecated `AsyncRecordDecoder::get_mut()` and `AsyncDecoder::get_mut()` as modifying
  the inner reader after decoding any records could lead to a corrupted stream and
  decoding errors

### Bug fixes
- Fixed typo in `-s`/`--map-symbols` help text (credit: @wtn)

## 0.28.0 - 2025-02-11

### Breaking changes
- Added `CommoditySpot` `InstrumentClass` variant and made `InstrumentClass`
  non-exhaustive to allow future additions without breaking changes

## 0.27.0 - 2025-01-21

### Breaking changes
- Updated enumerations for unreleased US equities datasets and publishers

### Enhancements
- Added new venue `EQUS` for consolidated US equities
- Added new dataset `EQUS.MINI` and new publishers `EQUS.MINI.EQUS` and
  `XNYS.TRADES.EQUS`
- Upgraded `pyo3` version to 0.23.4 with improved support for Python 3.13

### Bug fixes
- Fixed export of `InstrumentDefMsgV3` to Python

## 0.26.0 - 2025-01-07

### Enhancements
- Added `v3` namespace in preparation for future DBN version 3 release. DBN version 2
  remains the current and default version
- Added a `v3::InstrumentDefMsg` record with new fields to support normalizing multi-leg
  strategy definitions
  - Removal of statistics-schema related fields `trading_reference_price`,
    `trading_reference_date`, and `settl_price_type`
  - Removal of the status-schema related field `md_security_trading_status`
- Added `from_instrument_def_v1_to_v3` and `from_instrument_def_v2_to_v3` conversion
  functions to the C API
- Updated the value of the `MAX_RECORD_LEN` constant for the changes to
  `InstrumentDefMsg` in version 3
- Added initial support for merging DBN:
  - Decoding streams: `MergeDecoder` and `MergeRecordDecoder` structs
  - Metadata: `MergeDecoder` struct and `Metadata::merge()` method
  - In the CLI: specify more than one input file to initiate a merge
- Relaxed `DecodeRecord` trait constraint on `StreamIterDecoder`'s inner decoder
- Added `DbnMetadata` implementation for `StreamInnerDecoder` if the inner decoder
  implements `DbnMetadata`
- Eliminate `unsafe` in `From` implementations for record structs from different
  versions

## 0.25.0 - 2024-12-17

### Breaking changes
- Renamed `VersionUpgradePolicy::Upgrade` to `UpgradeToV2` in preparation for a future
  DBN version 3

### Enhancements
- Added `v1` and `v2` modules to allow unambiguously referring to the record types for
  a given DBN version regardless of whether the record type has changed. Previously
  versioned aliases only existed for record types that have changed between DBN versions
  - Added identical namespaces to `databento_dbn` Python package
- Changed `dataset()` method on `MetadataBuilder` to accept an `impl ToString` so now
  `Dataset` and `&str` can be passed directly
- Added type aliases for `TBBOMsg`, `BBO1SMsg`, `BBO1MMsg`, `TCBBOMsg`, `CBBO1SMsg`,
  `CBBO1MMsg` in Python

### Deprecations
- Deprecated `dataset` module. The top-level `Dataset` enum and its `const` `as_str()`
  method provide the same functionality for all datasets. This module will be removed in
  a future version

## 0.24.0 - 2024-12-10

### Enhancements
- Upgraded `async-compression` version to 0.4.18
- Upgraded `proc-macro2` version to 1.0.92

### Breaking changes
- Changed async DBN decoding to return `Ok(None)` when an incomplete record remains in
  the stream. This matches the existing behavior of sync DBN decoding

### Bug fixes
- Added handling for `UNDEF_TIMESTAMP` in `pretty_` timestamp getters for Python. They
  now return `None` in the case of `UNDEF_TIMESTAMP`

## 0.23.1 - 2024-11-12

### Enhancements
- Added floating-point getters for price fields
- Added new IntelligentCross venues `ASPN`, `ASMT`, and `ASPI`
- Upgraded `thiserror` version to 2.0
- Upgraded `pyo3` version to 0.22.6

### Bug fixes
- Fixed `pretty_activation` getter in `databento_dbn` returning `expiration` instead
  of `activation`
- Fixed some `pretty_` getters in `databento_dbn` didn't correctly handle `UNDEF_PRICE`

## 0.23.0 - 2024-10-22

### Enhancements
- Added new `None` `Action` variant that will be gradually rolled out
  to historical and live `GLBX.MDP3` data
- Added consistent escaping of non-printable and non-ASCII values when text encoding
  `c_char` fields
- Implemented `Default` for `Action` and `Side`
- Added support for Python 3.13 to `databento_dbn`
- Implemented missing `Serialize` for (with `serde` feature enabled) for `Venue`,
  `Dataset`, `Publisher`, `Compression`, `SType`, `Schema`, and `Encoding`

## 0.22.1 - 2024-10-08

### Enhancements
- Removed support for Python 3.8 in `databento-dbn` due to end of life

### Bug fixes
- Fixed buffer overrun in `c_chars_to_str` on non-null terminated input

## 0.22.0 - 2024-10-01

### Enhancements
- Added Python type stubs for Record `__init__` methods

### Breaking changes
- Combined `_reserved3` and `_reserved4` fields in `CbboMsg`
- Changed setters for `char` Record fields to accept a single-character strings
- Changed `rtype` and `length` to no longer be settable from Python. Users should
  use the Record type `__init__` methods to initialize records

### Bug fixes
- Added missing Python type stub for `CMBP_1` variant in `Schema`

## 0.21.0 - 2024-09-24

### Enhancements
- Added `--omit-header` option to `dbn` CLI to skip encoding the header row when
  encoding CSVs
- Added Python setter for `ts_event` on all records
- Upgraded `pyo3` version to 0.22.3
- Added new consolidated publishers for `XNAS.BASIC` and `DBEQ.MAX`

### Breaking changes
- Changed handling of `write_header` parameter for `CsvEncoder` and `DynEncoder`. It
  now determines whether a header is written automatically in general, not only during
  instantiation of the encoder. This makes it possible to use `encode_records` and
  `encode_decoded` without writing a header
- `CsvEncoder::new` creates an encoder that will always try to write a header. Use the builder with
  `write_header(false)` to create an encoder that won't write a header row
- `schema` is now always optional for the `CsvEncoder` builder and no longer returns a `Result`
- Changed the layout of `CbboMsg` to better match `BboMsg`
- Renamed `Schema::Cbbo` to `Schema::Cmbp1`

### Bug fixes
- Removed `debug_assert!` on `rtype` in `RecordRef::get_unchecked` that was too strict.
  The method is already marked unsafe and it's okay to interpret one record type as another type
  as long as latter type's size is not greater than the former's

## 0.20.1 - 2024-08-26

### Enhancements
- Added `DynAsyncBufWriter` for buffering compressed or uncompressed async output
- Added new publisher values for `XCIS.BBOTRADES` and `XNYS.BBOTRADES`

### Bug fixes
- Added missing Python type stub for `pretty_ts_ref` in `StatMsg`

## 0.20.0 - 2024-07-30

### Enhancements
- Added new `SType` variants for reference data: `Isin`, `UsCode`, `BbgCompId`, `BbgCompTicker`, `Figi`, `FigiTicker`
- Added new publisher value for `DBEQ.SUMMARY`

### Breaking changes
- Renamed `SType::Nasdaq` variant to `SType::NasdaqSymbol`
- Renamed `SType::Cms` variant to `SType::CmsSymbol`

## 0.19.2 - 2024-07-23

### Bug fixes
- Fixed issue where `AsyncDynReader` would only decode the first frame of multi-frame
  Zstandard files

## 0.19.1 - 2024-07-16

### Bug fixes
- Update `rtype_dispatch` and `schema_dispatch` macros for `BboMsg`
- Update `RecordEnum` and `RecordRefEnum` for `BboMsg`

## 0.19.0 - 2024-07-09

### Enhancements
- Added `BboMsg` record struct for future `bbo-1m` and `bbo-1s` schemas
- Upgraded `pyo3` version to 0.22.1
- Upgraded `json-writer` to 0.4

### Breaking changes
- Added `Default` trait implementation for `Mbp1Msg` due to it no longer needing
  to support multiple `rtype` values. The `default_for_schema` function has been removed
- Changed `Bbo1sMsg` and `Bbo1mMsg` to be aliases for `BboMsg`
- Changed the default value of the `side` fields to `Side::None`
- Reordered parameters and added defaults to Python `Metadata` initializer to match
  required arguments in Rust

## 0.18.3 - 2024-07-02

### Bug fixes
- Fixed issue where DBN encoders would permit symbols in the metadata that left no space
  for a null terminator
- Updated metadata length calculation to respect `symbol_cstr_len` field rather than
  inferring the length from `version`

## 0.18.2 - 2024-06-18

### Enhancements
- Added new `shutdown` method to async encoders to more easily ensure the end
  of output is written and I/O cleaned up. Previously this required a call to
  `.get_mut().shutdown().await`
- Changed `AsyncDynWriter` and `AsyncDbnEncoder::with_zstd` to use a zstd checksum like
  the sync equivalents
- Added new publisher values for `XNAS.BASIC` and `XNAS.NLS`

### Bug fixes
- Fixed bug where DBN metadata would still be upgraded after passing `AsIs` to
  `DbnDecoder::set_upgrade_policy` and `AsyncDbnDecoder::set_upgrade_policy`

## 0.18.1 - 2024-06-04

### Enhancements
- Added new `stat_type` for UncrossingPrice
- Added new publisher values for `XNAS.BASIC`
- Added new off-market publisher values for `IFEU.IMPACT` and `NDEX.IMPACT`

### Bug fixes
- Fixed descriptions for `FINN` and `FINY` publishers

## 0.18.0 - 2024-05-21

### Enhancements
- Added links to example usage in documentation
- Added new predicate methods `InstrumentClass::is_option`, `is_future`, and `is_spread`
  to make it easier to work with multiple instrument class variants
- Implemented `DecodeRecord` for `DbnRecordDecoder`
- Added `new_inferred`, `with_buffer`, `inferred_with_buffer`, `from_file`, `get_mut`,
  and `get_ref` methods to `AsyncDynReader` for parity with the sync `DynReader`
- Improved documentation enumerating errors returned by functions
- Added new `DBNError` Python exception that's now the primary exception raised by
  `databento_dbn`
- Improved async performance of decoding DBN files
- Added `StatMsg::ts_in_delta()` method that returns a `time::Duration` for consistency
  with other records with a `ts_in_delta` field

### Breaking changes
- Changed type of `flags` in `MboMsg`, `TradeMsg`, `Mbp1Msg`, `Mbp10Msg`, and `CbboMsg`
  from `u8` to a new `FlagSet` type with predicate methods   for the various bit flags
  as well as setters. The `u8` value can still be obtained by calling the `raw()` method.
  - Improved `Debug` formatting
  - Python and encodings are unaffected
- Removed `write_dbn_file` function deprecated in version 0.14.0 from Python interface.
  Please use `Transcoder` instead
- Switched `DecodeStream` from `streaming_iterator` crate to `fallible_streaming_iterator`
  to allow better notification of errors
- Switched `EncodeDbn::encode_stream` from accepting an `impl StreamingIterator` to
  accepting an `FallibleStreamingIterator` to allow bubbling up of decoding errors
- Changed default value for `stype_in` and `stype_out` in `SymbolMappingMsg` to
  `u8::MAX` to match C++ client and to reflect an unknown value. This also changes the
  value of these fields when upgrading a `SymbolMappingMsgV1` to DBNv2
- Renamed `CbboMsg` to `CBBOMsg` in Python for consistency with other schemas
- Changed text serialization of `display_factor` to be affected by `pretty_px`.
  While it's not a price, it uses the same fixed-price decimal format as other prices
- Changed text serialization  of `unit_of_measure_qty` in `InstrumentDefMsgV1` to be
  affected by `pretty_px` to match behavior of `InstrumentDefMsgV2`

## 0.17.1 - 2024-04-04
### Bug fixes
- Added missing Python type stub for `StatusMsg`

## 0.17.0 - 2024-04-01

### Enhancements
- Added new record type `CbboMsg`, new rtypes and schema types for `Cbbo`, `Cbbo1S`,
  `Cbbo1M`, `Tcbbo`, `Bbo1S`, and `Bbo1M`
- Added `Volatility` and `Delta` `StatType` variants
- Added `Undefined` and `TimeProRata` `MatchAlgorithm` variants
- Exported more enums to Python:
  - `Action`
  - `InstrumentClass`
  - `MatchAlgorithm`
  - `SecurityUpdateAction`
  - `Side`
  - `StatType`
  - `StatUpdateAction`
  - `StatusAction`
  - `StatusReason`
  - `TradingEvent`
  - `TriState`
  - `UserDefinedInstrument`

### Breaking changes
- Removed `Default` trait implementation for `Mbp1Msg` due to it now having multiple
  permissible `rtype` values. Users should use `default_for_schema` instead
- Changed the default `match_algorithm` for `InstrumentDefMsg` and `InstrumentDefMsgV1`
  from `Fifo` to `Undefined`
- Made `Dataset`, `Venue`, and `Publisher` non-exhaustive to allow future additions
  without breaking changes
- Renamed publishers from deprecated datasets to their respective sources (`XNAS.NLS`
  and `XNYS.TRADES` respectively)

### Deprecations
- Deprecated dataset values `FINN.NLS` and `FINY.TRADES`

### Bug fixes
- Fixed an issue where the Python `MappingIntervalDict` was not exported
- Fixed Python type stubs for `VersionUpgradePolicy` and `SType`

## 0.16.0 - 2024-03-01
### Enhancements
- Updated `StatusMsg` and made it public in preparation for releasing a status schema
- Added `StatusAction`, `StatusReason`, `TradingEvent`, and `TriState` enums for use in
  the status schema
- Added `-t` and `--tsv` flags to DBN CLI to encode tab-separated values (TSV)
- Added `delimiter` method to builders for `DynEncoder` and `CsvEncoder` to customize the
  field delimiter character, allowing DBN to be encoded as tab-separated values (TSV)
- Documented cancellation safety for `AsyncRecordDecoder::decode_ref` (credit: @yongqli)
- Added new publisher values for consolidated DBEQ.MAX
- Added C FFI conversion functions from `ErrorMsgV1` to `ErrorMsg` and `SystemMsgV1`
  to `SystemMsg`
- Improved documentation for `side` field and `Side` enum
- Upgraded `async-compression` to 0.4.6
- Upgraded `strum` to 0.26

### Breaking changes
- Changed default for `VersionUpgradePolicy` to `Upgrade`
- Changed default `upgrade_policy` for `DbnDecoder`, `AsyncDbnDecoder`, and Python
  `DBNDecoder` to `Upgrade` so by default the primary record types can always be used
- Changed fields of previously-hidden `StatusMsg` record type
- Updated text serialization order of status schema to match other schemas
- Changed text serialization of `unit_of_measure_qty` to be affected by `pretty_px`.
  While it's not a price, it uses the same fixed-price decimal format as other prices
- Made `StatType` and  `VersionUpgradePolicy` non-exhaustive to allow future additions
  without breaking changes
- Renamed `_dummy` field in `ImbalanceMsg` and `StatMsg` to `_reserved`
- Added `ts_out` parameter to `RecordDecoder` and `AsyncRecordDecoder`
  `with_upgrade_policy` methods

### Bug fixes
- Fixed handling of `ts_out` when upgrading DBNv1 records to version 2
- Added missing `StatType::Vwap` variant used in the ICE datasets
- Fixed an issue with Python stub file distribution
- Fixed missing handling of `ErrorMsgV1` and `SystemMsgV1` in `rtype` dispatch macros

## 0.15.1 - 2024-01-23

### Bug fixes
- Fixed an import error in the Python type stub file

## 0.15.0 - 2024-01-16
### Enhancements
- Improved `Debug` implementation for all record types
  - Prices are formatted as decimals
  - Fixed-length strings are formatted as strings
  - Bit flag fields are formatted as binary
  - Several fields are formatted as enums instead of their raw representations
- Improved `Debug` implementation for `RecordRef` to show `RecordHeader`
- Added `--schema` option to `dbn` CLI tool to filter a DBN to a particular schema. This
  allows outputting saved live data to CSV
- Allowed passing `--limit` option to `dbn` CLI tool with `--metadata` flag
- Improved performance of decoding uncompressed DBN fragments with the `dbn` CLI tool
- Added builders to `CsvEncoder`, `DynEncoder`, and `JsonEncoder` to assist with the
  growing number of customizations
  - Added option to write CSV header as part of creating `CsvEncoder` to make it harder
    to forget
- Added `-s`/`--map-symbols` flag to CLI to create a `symbol` field in the output with
  the text symbol mapped from the instrument ID
- Added `version` param to Python `Metadata` constructor choose between DBNv1 and DBNv2
- Implemented `EncodeRecordTextExt` for `DynEncoder`
- Implemented `Deserialize` and `Serialize` for all records and enums (with `serde`
  feature enabled). This allows serializing records with additional encodings not
  supported by the DBN crate
- Implemented `Hash` for all record types
- Added new publisher value for OPRA MIAX Sapphire
- Added Python type definition for `Metadata.__init__`
- Added `metadata_mut` method to decoders to get a mutable reference to the decoded
  metadata
- Improved panic message on `RecordRef::get` when length doesn't match expected to be
  actionable
- Added `encode::ZSTD_COMPRESSION_LEVEL` constant

### Breaking changes
- Increased size of `SystemMsg` and `ErrorMsg` to provide better messages from Live
  gateway
  - Increased length of `err` and `msg` fields for more detailed messages
  - Added `is_last` field to `ErrorMsg` to indicate the last error in a chain
  - Added `code` field to `SystemMsg` and `ErrorMsg`, although currently unused
  - Added new `is_last` parameter to `ErrorMsg::new`
  - Decoding these is backwards-compatible and records with longer messages won't be
    sent during the DBN version 2 migration period
  - Renamed previous records to `compat::ErrorMsgV1` and `compat::SystemMsgV1`
- Split `DecodeDbn` trait into `DecodeRecord` and `DbnMetadata` traits for more
  flexibility. `DecodeDbn` continues to exist as a trait alias
- Moved `decode_stream` out of `DecodeDbn` to its own separate trait `DecodeStream`
- Changed trait bounds of `EncodeDbn::encode_decoded` and `encode_decoded_with_limit` to
  `DecodeRecordRef + DbnMetadata`

### Bug fixes
- Fixed panic in `TsSymbolMap` when `start_date` == `end_date`
- Added missing Python `__eq__` and `__ne__` implementations for `BidAskPair`
- Fixed Python `size_hint` return value for `InstrumentDefMsgV1` and
  `SymbolMappingMsgV1`
- Fixed cases where `dbn` CLI tool would write a broken pipe error to standard error
  such as when piping to `head`
- Fixed bug in sync and async `MetadataEncoder`s where `version` was used to determine
  the encoded length of fixed-length symbols instead of the `symbol_cstr_len` field

## 0.14.2 - 2023-11-17
### Enhancements
- Added `set_upgrade_policy` setters to `DbnDecoder`, `DbnRecordDecoder`,
  `AsyncDbnDecoder`, and `AsyncDbnRecordDecoder`
- Added `from_schema` classmethod for Python `RType` enum

### Breaking changes
- Renamed parameter for Python Enum classmethod constructors to `value` from `data`.

## 0.14.1 - 2023-11-17
### Enhancements
- Added new trait `compat::SymbolMappingRec` for code reuse when working with
  both versions of `SymbolMappingMsg`
- Changed `PitSymbolMap::on_symbol_mapping` to accept either version of
  `SymbolMappingMsg`

### Bug fixes
- Fixed missing DBNv1 compatibility in `PitSymbolMap::on_record`
- Fixed missing Python export for `VersionUpgradePolicy`
- Fixed missing Python export and methods for `InstrumentDefMsgV1` and
  `SymbolMappingMsgV1`
- Fixed bug where Python `DbnDecoder` and `Transcoder` would throw exceptions
  when attempting to decode partial metadata

## 0.14.0 - 2023-11-15
### Enhancements
- This version begins the transition to DBN version 2 (DBNv2). In this version, the
  decoders support decoding both versions of DBN and the DBN encoders default to
  keeping version of the input. However, in a future version, decoders will by default
  convert DBNv1 to DBNv2 and support will be dropped for encoding DBNv1.
  - Affects `SymbolMappingMsg`, `InstrumentDefMsg`, and `Metadata`. All other record
    types and market data schemas are unchanged
  - Version 1 structs can be converted to version 2 structs with the `From` trait
- Added `symbol_cstr_len` field to `Metadata` to indicate the length of fixed symbol
  strings
- Added `stype_in` and `stype_out` fields to `SymbolMappingMsg` to provide more context
  with live symbology updates
- Added smart wrapping to `dbn` CLI help output
- Updated `rtype_dispatch` family of macros to check record length to handle both
  versions of records. This is temporary during the transition period
- Added `VersionUpgradePolicy` enum and associated methods to the decoders to
  allow specifying how to handle decoding records from prior DBN versions
- Added `Metadata::upgrade()` method to update `Metadata` from a prior DBN version to
  the latest version
- Added `-u`/`--upgrade` flags to `dbn` CLI that when passed upgrades DBN data from
  previous versions. By default data is decoded as-is
- Made `AsyncDbnDecoder::decode_record`, `AsyncDbnDecoder::decode_record_ref`,
  `dbn::AsyncRecordDecoder::decode`, and `dbn::AsyncRecordDecoder::decode_ref`
  cancellation safe. This makes them safe to use within a
  `tokio::select!`(https://docs.rs/tokio/latest/tokio/macro.select.html) statement
- Added documentation around cancellation safety for async APIs
- Improved error messages for conversion errors
- Added `TOB` flag to denote top-of-book messages
- Added new publisher values in preparation for IFEU.IMPACT and NDEX.IMPACT datasets
- Added new publisher values for consolidated DBEQ.BASIC and DBEQ.PLUS
- Added `MAX_RECORD_LEN` constant for the length of the largest record type
- Exposed record flag constants in `databento_dbn` with `F_` prefix
- Added export to Python for `RType`

### Breaking changes
- The old `InstrumentDefMsg` is now `compat::InstrumentDefMsgV1`
- `compat::InstrumentDefMsgV2` is now an alias for `InstrumentDefMsg`
- The old `SymbolMappingMsg` is now `compat::SymbolMappingMsgV1`
- `compat::SymbolMappingMsgV2` is now an alias for `SymbolMappingMsg`
- Changed `SYMBOL_CSTR_LEN` constant to 71. Previous value is now in
  `compat::SYMBOL_CSTR_V1`
- Changed `DBN_VERSION` constant to 2
- `security_update_action` was converted to a raw `c_char` to safely support adding
  variants in the future
- Renamed `_dummy` in `InstrumentDefMsg` to `_reserved`
- Removed `_reserved2`, `_reserved3`, and `_reserved5` from `InstrumentDefMsg`
- Removed `_dummy` from `SymbolMappingMsg`
- Moved position of `strike_price` within `InstrumentDefMsg` but left text serialization
  order unchanged
- Made `Error` non-exhaustive, meaning it can no longer be exhaustively matched against.
  This allows adding additional error variants in the future without a breaking change
- Added `upgrade_policy` parameter to `RecordDecoder::with_version` constructor to
  control whether records of previous versions will be upgraded
- Added `upgrade_policy` parameter to `DynDecoder` constructors to control whether
  records of previous versions will be upgraded
- Renamed `symbol_map` parameter for Python Transcoder to `symbol_interval_map` to
  better reflect the date intervals it contains

### Deprecations
- Deprecated unused `write_dbn_file` function from Python interface. Please use
  `Transcoder` instead

### Bug fixes
- Fixed typo in Python type definition for `InstrumentDefMsg.pretty_high_limit_price`
- Fixed type signature for `Metadata.stype_in` and `Metadata.stype_out` Python methods
- Fixed incorrect version in `pyproject.toml`

## 0.13.0 - 2023-10-20
### Enhancements
- Added `SymbolMappingMsgV2::new` method
- Added `Record` trait for all types beginning with a `RecordHeader`
  - Added new `index_ts` and `raw_index_ts` methods to `Record` trait, which returns the
    primary timestamp for a record
- Added `RecordMut` trait for accessing a mutable reference to a `RecordHeader`
- Implemented `PartialOrd` for all record types, based on `raw_index_ts`
- Loosened `DbnEncodable` from requiring `HasRType` to only requiring `Record`. This means
  `RecordRef`s and concrete records can be encoded with the same methods

### Breaking changes
- Split part of `HasRType` into new `Record` and `RecordMut` traits, which are object-
  safe: they can be used in `Box<dyn>`. `RecordRef` also implements `Record`, so it's
  easier to write code that works for both concrete records as well as `RecordRef`
- Removed `RecordRef` methods made redundant by it implementing `Record`
- Removed `input_compression` parameter from Python `Transcoder`

### Deprecations
- Deprecated `SymbolIndex::get_for_rec_ref`, which was made redundant by loosening the
  trait bound on `SymbolIndex::get_for_rec` to accept `RecordRef`s

### Bug fixes
- Fixed `TsSymbolMap` not always using the correct timestamp for getting the mapped
  symbol

## 0.12.0 - 2023-10-16
### Enhancements
- Added `map_symbols` support to Python `Transcoder`
- Added new publisher variants in preparation for DBEQ.PLUS dataset
- Added `from_dataset_venue` function to `Publisher` to facilitate destructuring
- Implemented `Default` for most records to make testing easier
- Added `from_zstd` function to `AsyncDbnEncoder` to match synchronous encoder
- Added re-exports for `enums::flags`, `enums::rtype`, `record::BidAskPair`,
  `record::RecordHeader`, and `record::WithTsOut` to simplify imports
- Added `--fragment` CLI flag for writing DBN without the metadata header
- Added `--input-dbn-version` CLI option for specifying the DBN version of a DBN
  fragment
- Added `serde::Deserialize` implementations for `Dataset`, `Venue`, and `Publisher`
- Added support for Python 3.12 to `databento_dbn`
- Added `RecordDecoder::with_version` for future use when dealing with compatibility
  between different DBN versions
- Added new dispatch macros: `rtype_ts_out_method_dispatch`,
  `rtype_ts_out_async_method_dispatch`, `rtype_method_dispatch`, and
  `schema_ts_out_method_dispatch`
- Added `InstrumentDefMsgV2` and `SymbolMappingMsgV2` for forward compatibility with a
  version of DBN
- Added `TsSymbolMap` and `PitSymbolMap` to aid with both historical and live symbology
  - Added support for inverse symbology, i.e. with `stype_in=InstrumentId`

### Breaking changes
- Changed `Metadata::symbol_map` to return `TsSymbolMap`
- Changed `Metadata::symbol_map_for_date` to return `PitSymbolMap`
- Changed `Default` implementation for `BidAskPair` by setting prices to `UNDEF_PRICE`
- Added new publisher values in preparation for DBEQ.PLUS
- Added `ts_out` parameter to `encode_header_for_schema` in `CsvEncoder` and
  `DynEncoder` to allow controlling whether "ts_out" is in the header

## 0.11.1 - 2023-10-05
### Enhancements
- Upgraded `async-compression` to 0.4.3
- Upgraded `csv` to 1.3
- Upgraded `num_enum` to 0.7

### Bug fixes
- Changed DBN stream detection to ignore the DBN version

## 0.11.0 - 2023-09-21
### Enhancements
- Added new `EncodeRecordTextExt` trait which is implemented for the CSV and JSON
  encoders. It adds two methods for encoding a `symbol` field along side the rest of the
  record fields, matching the behavior of `map_symbols` in the historical API
- Added `encode_header` and `encode_header_for_schema` methods to `CsvEncoder` and
  `DynEncoder` to give more flexibility for encoding CSV headers
- Added `from_file` and `from_zstd_file` functions to `AsyncDbnDecoder` to match
  synchronous decoder
- Implemented `Copy` for `RecordRef` to make it behave more like a reference
- Added `AsyncDbnEncoder` for simpler DBN encoding and to match sync API
- Added `RecordEnum` and `RecordRefEnum` to more easily be able to pattern match on
  records of different types
- Added `ARCX.PILLAR.ARCX` publisher
- Added `From` DBN records for `RecordRef`
- Added re-exports to the top level of the crate for all enums and records for simpler
  imports
- Added `ClosePrice` and `NetChange` `StatType`s used in the `OPRA.PILLAR` dataset

### Breaking changes
- Split `encode_record_ref` into a safe method with no arguments and an unsafe method
  with a `ts_out` parameter to reduce `unsafe` usage when not working with live data
  that may contain `ts_out`

### Bug fixes
- Fixed `dbn` CLI not writing CSV header when using `--fragment` and `--zstd-fragment`
  flags
- Fixed lifetime on return value from `RecordRef::get_unchecked`
- Fixed missing check for `stype_out` before building `Metadata` symbology maps

## 0.10.2 - 2023-09-12
### Bug fixes
- Fixed query range checking in `Metadata::symbol_map_for_date`
- Added `debug_assert_eq!` check for alignment in `RecordRef::new`

## 0.10.1 - 2023-09-07
### Bug fixes
- Changed `Metadata::symbol_map` and `symbol_map_for_date` to return `String` values
  instead of `&str`, which made it difficult to use

## 0.10.0 - 2023-09-07
### Enhancements
- Added `start` and `end` getters to `Metadata` that return `time::OffsetDateTime`
- Added `symbol_map` and `symbol_map_for_date` methods to `Metadata` to aid historical
  symbology mapping from the instrument IDs in records
- Added `DynReader` struct for being agnostic about whether an input stream is
  zstd-compressed
- Improved safety of `RecordRef::get` by adding length check
- Added Python DBN `Transcoder` class for converting DBN to JSON and CSV with optional
  zstd compression
- Added optional `has_metadata` parameter to Python `DBNDecoder` to allow
  decoding plain records by passing `False`. By default `DBNDecoder` expects a complete
  DBN stream, which begins with metadata
- Added `get_ref` methods to `dbn::Decoder` and `dbn::RecordDecoder` which return a
  reference to the inner reader
- Added `UNDEF_PRICE`, `UNDEF_ORDER_SIZE`, `UNDEF_STAT_QUANTITY`, and `UNDEF_TIMESTAMP`
  constants to `databento_dbn` Python package to make it easier to filter null values
- Added `Metadata::builder()` function to create a new builder instance

### Breaking changes
- Split out `EncodeRecordRef` trait from `EncodeDbn` to have a boxable trait (i.e.
  `Box<dyn EncodeRecordRef>`) for dynamic encoding
- Split out `EncodeRecord` trait from `EncodeDbn`
- Split out `DecodeRecordRef` trait from `DecodeDbn` to have a boxable trait (i.e.
  `Box<dyn DecodeRecordRef>`) for dynamic decoding
- Changed `DynWriter` from an enum to a struct with only private fields

### Bug fixes
- Fixed typo in `BATY.PITCH.BATY` publisher
- Fixed typo in `README.md` (credit: @thomas-k-cameron)

## 0.9.0 - 2023-08-24
### Enhancements
- Added `publisher` method to `RecordHeader` and all record types for converting
  the `publisher_id` to an enum
- Added getters that return `time::OffsetDateTime` for the following fields:
  `ts_event`, `ts_recv`, `ts_ref`, `activation`, `expiration`, `start_ts`, `end_ts`,
  `ts_out`
- Added getters for `ts_in_delta` that return `time::Duration`

## 0.8.3 - 2023-08-15
### Bug fixes
- Fixed missing `raw_instrument_id` field in Python `InstrumentDefMsg`
- Fixed missing `OHLCV_EOD` variant in Python `Schema` type hint

## 0.8.2 - 2023-08-10
### Enhancements
- Added new `OhlcvEod` schema variant for future use with OHLCV bars based around the
  end of the trading session
- Implemented `std::fmt::Display` for publisher enums (`Publisher`, `Dataset`, and
  `Venue`)

### Bug fixes
- Fixed Python type hint for `Encoding.variants()`

## 0.8.1 - 2023-08-02
### Enhancements
- Added `raw_instrument_id` field to `InstrumentDefMsg` (definition schema) for use in
  future datasets consolidated from multiple publishers
- Added new `OHLCV_EOD` rtype for future daily OHLCV schema based on the trading
  session
- Added new `SType::Nasdaq` and `SType::Cms` to support querying US equities datasets
  using either convention, regardless of the original convention of the dataset
- Relaxed `pyo3`, `tokio`, and `zstd` dependency version requirements
- Added `FIXED_PRICE_SCALE` constant to `databento_dbn` Python package
- Added generated field metadata for each record type to aid in pandas DataFrame
  creation

### Breaking changes
- Changed `size_hint` class method to class attribute for Python records

### Bug fixes
- Fixed multi-frame Zstd decoding for async decoders

## 0.8.0 - 2023-07-19
### Enhancements
- Switched from `anyhow::Error` to custom `dbn::Error` for all public fallible functions
  and methods. This should make it easier to disambiguate between error types
- `EncodeDbn::encode_record` and `EncodeDbn::record_record_ref` no longer treat a
  `BrokenPipe` error differently
- Added `AsyncDbnDecoder`
- Added `pretty::Px` and `pretty::Ts` newtypes to expose price and timestamp formatting
  logic outside of CSV and JSON encoding
- Added interning for Python strings
- Added `rtype` to encoded JSON and CSV to aid differeniating between different record types.
  This is particularly important when working with live data
- Added `pretty_` Python attributes for DBN price fields
- Added `pretty_` Python attributes for DBN UTC timestamp fields

### Breaking changes
- All fallible operations now return a `dbn::Error` instead of an `anyhow::Error`
- Updated serialization order to serialize `ts_recv` and `ts_event` first
- Moved header fields (`rtype`, `publisher_id`, `instrument_id`, and `ts_event`) to
  nested object under the key `hd` in JSON encoding to match structure definitions
- Changed JSON encoding of all 64-bit integers to strings to avoid loss of precision
- Updated `MboMsg` serialization order to serialize `action`, `side`, and `channel_id`
  earlier given their importance
- Updated `Mbp1Msg`, `Mbp10Msg`, and `TradeMsg` serialization order to serialize
  `action`, `side`, and `depth` earlier given their importance
- Updated `InstrumentDefMsg` serialization order to serialize `raw_symbol`,
  `security_update_action`, and `instrument_class` earlier given their importance
- Removed `bool` return value from `EncodeDbn::encode_record` and
  `EncodeDbn::record_record_ref`. These now return `dbn::Result<()>`

### Bug fixes
- Fixed handling of NUL byte when encoding DBN to CSV and JSON
- Fixed handling of broken pipe in `dbn` CLI tool

## 0.7.1 - 2023-06-26
- Added Python `variants` method to return an iterator over the enum variants for
  `Compression`, `Encoding`, `Schema`, and `SType`
- Improved Python enum conversions for `Compression`, `Encoding`, `Schema`, and `SType`

## 0.7.0 - 2023-06-20
### Enhancements
- Added publishers enums
- Added export to Python for `Compression`, `Encoding`, `SType`, and `Schema`
  enums
- Improved Python string representation of `ErrorMsg` and `SystemMsg`
- Added async JSON encoder

### Breaking changes
- Dropped support for Python 3.7

### Bug fixes
- Fixed pretty timestamp formatting to match API

## 0.6.1 - 2023-06-02
- Added `--fragment` and `--zstd-fragment` CLI arguments to read DBN streams
  without metadata
- Added `csv::Decoder::get_ref` that returns reference to the underlying writer
- Added missing Python getter for `InstrumentDefMsg::group`
- Added dataset constants
- Changed `c_char` fields to be exposed to Python as `str`

## 0.6.0 - 2023-05-26
### Enhancements
- Added `--limit NUM` CLI argument to output only the first `NUM` records
- Added `AsRef<[u8]>` implementation for `RecordRef`
- Added Python `size_hint` classmethod for DBN records
- Improved DBN encoding performance of `RecordRef`s
- Added `use_pretty_px` for price formatting and `use_pretty_ts` for datetime formatting
  to CSV and JSON encoders
- Added `UNDEF_TIMESTAMP` constant for when timestamp fields are unset

### Breaking changes
- Renamed `booklevel` MBP field to `levels` for brevity and consistent naming
- Renamed `--pretty-json` CLI flag to `--pretty` and added support for CSV. Passing this
  flag now also enables `use_pretty_px` and `use_pretty_ts`
- Removed `open_interest_qty` and `cleared_volume` fields that were always unset from
  definition schema
- Changed Python `DBNDecoder.decode` to return records with a `ts_out` attribute, instead
  of a tuple
- Rename Python `DbnDecoder` to `DBNDecoder`

### Bug fixes
- Fixed `Action` conversion methods (credit: @thomas-k-cameron)

## 0.5.1 - 2023-05-05
- Added `F`ill action type for MBO messages
- Added Python type stub for `StatMsg`

## 0.5.0 - 2023-04-25
### Enhancements
- Added support for Statistics schema
- Added `RType` enum for exhaustive pattern matching
- Added `&str` getters for more `c_char` array record fields
- Changed `DbnDecoder.decode` to always return a list of tuples

### Breaking changes
- Changed `schema` and `stype_in` to optional in `Metadata` to support live data
- Renamed `SType::ProductId` to `SType::InstrumentId` and `SType::Native` to `SType::RawSymbol`
- Renamed `RecordHeader::product_id` to `instrument_id`
- Renamed `InstrumentDefMsg::symbol` to `raw_symbol`
- Renamed `SymbolMapping::native_symbol` to `raw_symbol`
- Deprecated `SType::Smart` to split into `SType::Parent` and `SType::Continuous`

### Bug fixes
- Fixed value associated with `Side::None`
- Fixed issue with decoding partial records in Python `DbnDecoder`
- Fixed missing type hint for Metadata bytes support
- Added support for equality comparisons in Python classes

## 0.4.3 - 2023-04-07
- Fixed typo in Python type stubs

## 0.4.2 - 2023-04-06
- Fixed support for `ErrorMsg`, `SystemMsg`, and `SymbolMappingMsg` in Python

## 0.4.1 - 2023-04-05
### Enhancements
- Added enums `MatchAlgorithm`, `UserDefinedInstrument`
- Added constants `UNDEF_PRICE` and `UNDEF_ORDER_SIZE`
- Added Python type stubs for `databento_dbn` package

### Bug fixes
- Fixed `Metadata.__bytes__` method to return valid DBN
- Fixed panics when decoding invalid records
- Fixed issue with attempting to decode partial records in Python `DbnDecoder`
- Fixed support for `ImbalanceMsg` in Python `DbnDecoder`

## 0.4.0 - 2023-03-24
### Enhancements
- Added support for Imbalance schema
- Updated `InstrumentDefMsg` to include options-related fields and `instrument_class`
- Added support for encoding and decoding `ts_out`
- Added `ts_out` to `Metadata`
- Improved enum API
- Relaxed requirement for slice passed to `RecordRef::new` to be mutable
- Added error forwarding from `DecodeDbn` methods
- Added `SystemMsg` record
- Exposed constructor and additional methods for DBN records and `Metadata` to Python
- Made `RecordRef` implement `Sync` and `Send`

### Breaking changes
- Introduced separate rtypes for each OHLCV schema
- Removed `record_count` from `Metadata`
- Changed serialization of `c_char` fields to strings instead of ints
- Renamed `dbn::RecordDecoder::decode_record` to `decode`
- Renamed `dbn::RecordDecoder::decode_record_ref` to `decode_ref`
- Renamed `HasRType::size` to `record_size` to avoid confusion with order size fields
- Stopped serializing `related` and `related_security_id` fields in `InstrumentDefMsg`

## 0.3.2 - 2023-03-01
### Enhancements
- Added records and `Metadata` as exports of `databento_dbn` Python package
- Improved how `Metadata` appears in Python and added `__repr__`

### Bug fixes
- Fixed bug where `dbn` CLI tool didn't truncate existing files

## 0.3.1 - 2023-02-27
### Enhancements
- Added improved Python bindings for decoding DBN
- Standardized documentation for `start`, `end`, and `limit`

### Bug fixes
- Fixed bug with `encode_metadata` Python function

## 0.3.0 - 2023-02-22
### Enhancements
- Added ability to migrate legacy DBZ to DBN through CLI
- Relaxed requirement that DBN be Zstandard-compressed
- Folded in `databento-defs`
- Added support for async encoding and decoding
- Added billable size calculation to `dbn` CLI
- Added `MetadataBuilder` to assist with defaults
- Refactored into encoder and decoder types

### Breaking changes
- Renamed DBZ to DBN
- Renamed python package to `databento-dbn`
- Moved metadata out of skippable frame

## 0.2.1 - 2022-12-02
- Added Python DBZ writing example
- Changed [databento-defs](https://crates.io/crates/databento-defs) dependency to
  crates.io version

## 0.2.0 - 2022-11-28
### Enhancements
- Added interface for writing DBZ files
- Enabled Zstd checksums
- Changed DBZ decoding to use [streaming-iterator](https://crates.io/crates/streaming-iterator)

### Breaking changes
- Changed JSON output to NDJSON

### Bug fixes
- Change nanosecond timestamps to strings in JSON to avoid loss of precision when parsing

## 0.1.5 - 2022-09-14
- Initial release
