//! A push-based DBN version 4 decoder, and the symbology carried in version 4 metadata
//! and record groups.

use std::{
    ffi::{c_char, CString},
    mem::MaybeUninit,
    ptr::{null, null_mut},
    slice,
};

use dbn::{
    decode::dbn::fsm::{DbnFsm, ProcessResult},
    v4::{framing::RecordGroupHeader, RecordHeader},
    Metadata, SymbolInterval, VersionUpgradePolicy,
};

use super::V4RecordHeader;
use crate::{
    decode::{DecoderError, ProcessManyOutcome, ProcessStatus},
    metadata::StrRef,
};

/// A push-based DBN decoder that decodes DBN versions 1 to 4 into version 4 records.
/// Create with `DbnV4Decoder_create`, feed bytes with `DbnV4Decoder_space` and
/// `DbnV4Decoder_fill` (or `DbnV4Decoder_write_all`), and drain with
/// `DbnV4Decoder_process_many`.
pub struct V4Decoder {
    fsm: DbnFsm<RecordHeader>,
    last_error: Option<CString>,
    decoded_metadata: Option<Box<Metadata>>,
}

/// Options for creating a [`V4Decoder`].
#[repr(C)]
pub struct V4DecoderOptions {
    /// The `VersionUpgradePolicy` discriminant. Must be `AsIs`, `UpgradeToV4`, or
    /// `ExpectV4`.
    pub upgrade_policy: u8,
    /// The expected input DBN version, or 0 to detect it. Only applicable with
    /// `skip_metadata`, otherwise it's overwritten by the version in the metadata.
    pub input_version: u8,
    /// Whether the stream has no metadata header (skip parsing one).
    pub skip_metadata: bool,
    /// Whether records are expected to have `ts_out` appended. Only applicable with
    /// `skip_metadata` and an input version below 4.
    pub ts_out: bool,
    /// The initial buffer size in bytes, or 0 to use the default. Both
    /// `DbnV4Decoder_space` and `DbnV4Decoder_write_all` grow the buffer as needed.
    pub buffer_size: usize,
}

/// One symbol interval: the symbols an instrument ID maps to from `start_ts` until
/// `end_ts`.
#[repr(C)]
pub struct SymbolIntervalRef {
    /// The start of the interval (inclusive) as nanoseconds since the UNIX epoch.
    pub start_ts: u64,
    /// The end of the interval (exclusive) as nanoseconds since the UNIX epoch, or
    /// `UNDEF_TIMESTAMP` if open-ended.
    pub end_ts: u64,
    pub instrument_id: u64,
    /// The symbol in `stype_in`.
    pub stype_in_symbol: StrRef,
    /// The symbol in `stype_out`.
    pub stype_out_symbol: StrRef,
}

impl SymbolIntervalRef {
    fn from_interval(interval: &SymbolInterval) -> Self {
        Self {
            start_ts: interval.start_ts,
            end_ts: interval.end_ts,
            instrument_id: interval.instrument_id,
            stype_in_symbol: StrRef::from_str(&interval.stype_in_symbol),
            stype_out_symbol: StrRef::from_str(&interval.stype_out_symbol),
        }
    }
}

/// A parsed record group header: the symbol intervals that apply from its `start_ts`.
pub struct RecordGroup {
    start_ts: u64,
    intervals: Vec<SymbolInterval>,
}

unsafe fn write_decoder_error(error: *mut DecoderError, err: DecoderError) -> *mut V4Decoder {
    if let Some(error) = error.as_mut() {
        *error = err;
    }
    null_mut()
}

/// Creates a push decoder from `options`. Returns null on error, writing the reason to
/// `error` when it is non-null.
///
/// # Safety
/// `options` must be a valid pointer to a `DbnV4DecoderOptions`. `error`, if not null,
/// must be a valid pointer. The returned pointer must be freed with
/// `DbnV4Decoder_free`.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_create(
    options: *const V4DecoderOptions,
    error: *mut DecoderError,
) -> *mut V4Decoder {
    let Some(options) = options.as_ref() else {
        return write_decoder_error(error, DecoderError::NullOptions);
    };
    let Ok(upgrade_policy) = VersionUpgradePolicy::try_from(options.upgrade_policy) else {
        return write_decoder_error(error, DecoderError::InvalidUpgradePolicy);
    };
    let mut builder = DbnFsm::builder()
        .header::<RecordHeader>()
        .upgrade_policy(upgrade_policy)
        .ts_out(options.ts_out)
        .skip_metadata(options.skip_metadata);
    if options.buffer_size != 0 {
        builder = builder.buffer_size(options.buffer_size);
    }
    let Ok(builder) =
        builder.input_dbn_version((options.input_version != 0).then_some(options.input_version))
    else {
        return write_decoder_error(error, DecoderError::InvalidInputVersion);
    };
    match builder.build() {
        Ok(fsm) => Box::into_raw(Box::new(V4Decoder {
            fsm,
            last_error: None,
            decoded_metadata: None,
        })),
        Err(_) => write_decoder_error(error, DecoderError::IncompatiblePolicyAndVersion),
    }
}

/// Sets whether `DbnV4Decoder_process_many` skips framing records, such as record group
/// headers, instead of returning them. Defaults to `true`. Takes effect from the next
/// call to `DbnV4Decoder_process_many`.
///
/// # Safety
/// Verifies `decoder` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_set_skip_framing_records(
    decoder: *mut V4Decoder,
    skip_framing_records: bool,
) {
    if let Some(decoder) = decoder.as_mut() {
        decoder.fsm.set_skip_framing_records(skip_framing_records);
    }
}

/// Returns a pointer to the decoder's writable buffer and writes its length to `len`.
/// Read up to `*len` bytes into it, then call `DbnV4Decoder_fill` with the number of
/// bytes actually written.
///
/// # Safety
/// `decoder` and `len` must be valid pointers.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_space(decoder: *mut V4Decoder, len: *mut usize) -> *mut u8 {
    let Some(decoder) = decoder.as_mut() else {
        return null_mut();
    };
    let space = decoder.fsm.space();
    if let Some(len) = len.as_mut() {
        *len = space.len();
    }
    space.as_mut_ptr()
}

/// Indicates that `nbytes` were written into the buffer returned by
/// `DbnV4Decoder_space`.
///
/// # Safety
/// Verifies `decoder` is not null. `nbytes` must not exceed the length returned by the
/// preceding `DbnV4Decoder_space` call.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_fill(decoder: *mut V4Decoder, nbytes: usize) {
    if let Some(decoder) = decoder.as_mut() {
        decoder.fsm.fill(nbytes);
    }
}

/// Copies `length` bytes from `data` into the decoder's buffer. A copying alternative
/// to `DbnV4Decoder_space` and `DbnV4Decoder_fill`.
///
/// # Safety
/// Verifies `decoder` is not null. `data` must point to at least `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_write_all(
    decoder: *mut V4Decoder,
    data: *const u8,
    length: usize,
) {
    let Some(decoder) = decoder.as_mut() else {
        return;
    };
    if data.is_null() {
        return;
    }
    decoder.fsm.write_all(slice::from_raw_parts(data, length));
}

/// Processes buffered data, writing up to `capacity` record header pointers into
/// `records`. Should be called repeatedly until `ReadMore` is returned, at which point
/// more data should be read in.
///
/// - On `Record`, `count` pointers were written to `records`. They stay valid until the
///   next call to `DbnV4Decoder_process_many`, `DbnV4Decoder_space`,
///   `DbnV4Decoder_fill`, or `DbnV4Decoder_write_all`. `count` is 0 only when
///   `capacity` is 0
/// - On `Metadata`, use `DbnV4Decoder_take_metadata`
/// - On `Error`, use `DbnV4Decoder_last_error`
///
/// # Safety
/// Verifies `decoder` and `records` are not null. `records` must point to space for
/// `capacity` pointers, which need not be initialized.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_process_many(
    decoder: *mut V4Decoder,
    records: *mut *const V4RecordHeader,
    capacity: u32,
) -> ProcessManyOutcome {
    let Some(decoder) = decoder.as_mut() else {
        return ProcessManyOutcome::new(ProcessStatus::Error);
    };
    if records.is_null() {
        return ProcessManyOutcome::new(ProcessStatus::Error);
    }
    let records = slice::from_raw_parts_mut(
        records.cast::<MaybeUninit<*const RecordHeader>>(),
        capacity as usize,
    );
    match decoder.fsm.process_many_raw(records) {
        ProcessResult::ReadMore(_) => ProcessManyOutcome::new(ProcessStatus::ReadMore),
        ProcessResult::Metadata(metadata) => {
            decoder.decoded_metadata = Some(Box::new(metadata));
            ProcessManyOutcome::new(ProcessStatus::Metadata)
        }
        ProcessResult::Record(count) => ProcessManyOutcome {
            status: ProcessStatus::Record,
            count: count as u32,
        },
        ProcessResult::Err(err) => {
            decoder.last_error = CString::new(err.to_string()).ok();
            ProcessManyOutcome::new(ProcessStatus::Error)
        }
    }
}

/// Transfers ownership of the metadata from the most recent `Metadata` result, or
/// returns null if there is none. The caller must free it with `DbnMetadata_free`.
///
/// # Safety
/// Verifies `decoder` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_take_metadata(decoder: *mut V4Decoder) -> *mut Metadata {
    decoder
        .as_mut()
        .and_then(|d| d.decoded_metadata.take())
        .map_or(null_mut(), Box::into_raw)
}

/// Returns a pointer to the decoder's unprocessed buffered bytes and writes the length
/// to `len`. The pointer is valid until the next buffer mutation.
///
/// # Safety
/// `decoder` and `len` must be valid pointers.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_data(
    decoder: *const V4Decoder,
    len: *mut usize,
) -> *const u8 {
    let Some(decoder) = decoder.as_ref() else {
        return null();
    };
    let data = decoder.fsm.data();
    if let Some(len) = len.as_mut() {
        *len = data.len();
    }
    data.as_ptr()
}

/// Returns the message from the most recent `Error` result as a null-terminated string,
/// or null if there has never been one. The message remains until overwritten by a
/// later error.
///
/// # Safety
/// Verifies `decoder` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_last_error(decoder: *const V4Decoder) -> *const c_char {
    decoder
        .as_ref()
        .and_then(|d| d.last_error.as_ref())
        .map_or(null(), |err| err.as_ptr())
}

/// Resets the decoder to expect DBN metadata so the same decoder can be used for
/// another stream. Any buffered data and other state are discarded.
///
/// # Safety
/// Verifies `decoder` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_reset(decoder: *mut V4Decoder) {
    if let Some(decoder) = decoder.as_mut() {
        decoder.fsm.reset();
        decoder.last_error = None;
        decoder.decoded_metadata = None;
    }
}

/// Frees memory associated with the push decoder.
///
/// # Safety
/// Verifies `decoder` is not null. `decoder` must not be used after this call.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Decoder_free(decoder: *mut V4Decoder) {
    if !decoder.is_null() {
        drop(Box::from_raw(decoder));
    }
}

/// The number of symbol intervals in version 4 metadata. 0 for versions 1 to 3, which
/// carry mappings instead.
///
/// # Safety
/// Verifies `metadata` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnMetadata_intervals_count(metadata: *const Metadata) -> usize {
    metadata.as_ref().map_or(0, |m| m.intervals.len())
}

/// The symbol interval at `index`. Returns `true` and sets `out` on success; returns
/// `false` if out of bounds. The strings borrow from `metadata`.
///
/// # Safety
/// Verifies `metadata` and `out` are not null.
#[no_mangle]
pub unsafe extern "C" fn DbnMetadata_interval(
    metadata: *const Metadata,
    index: usize,
    out: *mut SymbolIntervalRef,
) -> bool {
    match (
        metadata.as_ref().and_then(|m| m.intervals.get(index)),
        out.as_mut(),
    ) {
        (Some(interval), Some(out)) => {
            *out = SymbolIntervalRef::from_interval(interval);
            true
        }
        _ => false,
    }
}

/// Parses the record group header framing record of `len` bytes at `data`, as
/// `DbnV4Decoder_process_many` returns it when not skipping framing records. Returns
/// null if it isn't a valid record group header. The result must be freed with
/// `DbnRecordGroup_free`.
///
/// # Safety
/// `data` must point to at least `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn DbnRecordGroup_parse(data: *const u8, len: usize) -> *mut RecordGroup {
    if data.is_null() {
        return null_mut();
    }
    let Ok(header) = RecordGroupHeader::parse(slice::from_raw_parts(data, len)) else {
        return null_mut();
    };
    match header.intervals() {
        Ok(intervals) => Box::into_raw(Box::new(RecordGroup {
            start_ts: header.msg.start_ts,
            intervals,
        })),
        Err(_) => null_mut(),
    }
}

/// The UNIX nanosecond timestamp from which the group's symbol intervals apply.
///
/// # Safety
/// Verifies `group` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnRecordGroup_start_ts(group: *const RecordGroup) -> u64 {
    group.as_ref().map_or(0, |g| g.start_ts)
}

/// The number of symbol intervals in the group.
///
/// # Safety
/// Verifies `group` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnRecordGroup_intervals_count(group: *const RecordGroup) -> usize {
    group.as_ref().map_or(0, |g| g.intervals.len())
}

/// The symbol interval at `index`. Returns `true` and sets `out` on success; returns
/// `false` if out of bounds. The strings borrow from `group`.
///
/// # Safety
/// Verifies `group` and `out` are not null.
#[no_mangle]
pub unsafe extern "C" fn DbnRecordGroup_interval(
    group: *const RecordGroup,
    index: usize,
    out: *mut SymbolIntervalRef,
) -> bool {
    match (
        group.as_ref().and_then(|g| g.intervals.get(index)),
        out.as_mut(),
    ) {
        (Some(interval), Some(out)) => {
            *out = SymbolIntervalRef::from_interval(interval);
            true
        }
        _ => false,
    }
}

/// Frees a parsed record group.
///
/// # Safety
/// `group` must have come from `DbnRecordGroup_parse` and not been freed already. It
/// must not be used after this call.
#[no_mangle]
pub unsafe extern "C" fn DbnRecordGroup_free(group: *mut RecordGroup) {
    if !group.is_null() {
        drop(Box::from_raw(group));
    }
}
