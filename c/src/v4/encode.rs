//! Encoding DBN version 4 metadata and record group headers.

use std::{ptr::null_mut, slice};

use dbn::{encode::dbn::v4::RecordEncoder, layout::wire, Metadata, SymbolInterval};

use super::decode::SymbolIntervalRef;
use crate::encode::{
    as_slice, build_metadata_of_versions, str_ref_to_owned, write_error, EncodeError, MetadataRef,
};

/// DBN version 4 `Metadata` described with borrowed C data, for encoding. Every pointer
/// is borrowed for the duration of the call only. `base.version` must be 4 and
/// `base.mappings` empty.
#[repr(C)]
pub struct V4MetadataRef {
    pub base: MetadataRef,
    /// The length in bytes of fixed-length symbol strings, including the null
    /// terminator, as `DbnMetadata_symbol_cstr_len` returns it.
    pub symbol_cstr_len: u16,
    pub intervals: *const SymbolIntervalRef,
    pub intervals_len: usize,
    /// The stream layout in its DBN wire format, as `DbnStreamLayoutInfo_encode`
    /// writes it.
    pub layout: *const u8,
    pub layout_len: usize,
}

unsafe fn intervals_to_owned(
    ptr: *const SymbolIntervalRef,
    len: usize,
) -> Result<Vec<SymbolInterval>, EncodeError> {
    as_slice(ptr, len)?
        .iter()
        .map(|interval| {
            Ok(SymbolInterval {
                start_ts: interval.start_ts,
                end_ts: interval.end_ts,
                instrument_id: interval.instrument_id,
                stype_in_symbol: str_ref_to_owned(interval.stype_in_symbol)?,
                stype_out_symbol: str_ref_to_owned(interval.stype_out_symbol)?,
            })
        })
        .collect()
}

unsafe fn build_v4_metadata(metadata: *const V4MetadataRef) -> Result<Metadata, EncodeError> {
    let Some(metadata) = metadata.as_ref() else {
        return Err(EncodeError::NullMetadata);
    };
    let mut built =
        build_metadata_of_versions(&metadata.base, dbn::v4::DBN_VERSION..=dbn::v4::DBN_VERSION)?;
    if metadata.layout.is_null() || metadata.layout_len == 0 {
        return Err(EncodeError::InvalidLayout);
    }
    built.symbol_cstr_len = usize::from(metadata.symbol_cstr_len);
    let layout_bytes = slice::from_raw_parts(metadata.layout, metadata.layout_len);
    built.layout = Some(
        wire::decode(layout_bytes, metadata.symbol_cstr_len)
            .map_err(|_| EncodeError::InvalidLayout)?,
    );
    built.intervals = intervals_to_owned(metadata.intervals, metadata.intervals_len)?;
    Ok(built)
}

/// Converts a `DbnV4MetadataRef` into a handle for the `DbnMetadata_*` getters and
/// `DbnMetadata_encode`, or null on error, writing the reason to `error` when it is
/// non-null.
///
/// # Safety
/// `metadata` must be a valid pointer to a `DbnV4MetadataRef` whose own pointers are
/// valid for the duration of the call. `error`, if not null, must be a valid pointer.
/// The returned handle must be freed with `DbnMetadata_free`.
#[no_mangle]
pub unsafe extern "C" fn DbnV4Metadata_from_ref(
    metadata: *const V4MetadataRef,
    error: *mut EncodeError,
) -> *mut Metadata {
    match build_v4_metadata(metadata) {
        Ok(metadata) => Box::into_raw(Box::new(metadata)),
        Err(err) => {
            write_error(error, err);
            null_mut()
        }
    }
}

unsafe fn encode_record_group(
    start_ts: u64,
    intervals: *const SymbolIntervalRef,
    intervals_len: usize,
) -> Result<Vec<u8>, EncodeError> {
    let intervals = intervals_to_owned(intervals, intervals_len)?;
    let mut encoded = Vec::new();
    RecordEncoder::new(&mut encoded)
        .encode_record_group_header(start_ts, &intervals)
        .map_err(|_| EncodeError::Encode)?;
    Ok(encoded)
}

/// Returns the number of bytes `DbnRecordGroup_encode` will write for `intervals`, or
/// -1 on error, writing the reason to `error` when it is non-null.
///
/// # Safety
/// `intervals` must point to `intervals_len` intervals whose strings are valid for the
/// duration of the call. `error`, if not null, must be a valid pointer.
#[no_mangle]
pub unsafe extern "C" fn DbnRecordGroup_encoded_size(
    intervals: *const SymbolIntervalRef,
    intervals_len: usize,
    error: *mut EncodeError,
) -> isize {
    // The size doesn't depend on `start_ts`, so any defined one does
    match encode_record_group(0, intervals, intervals_len) {
        Ok(encoded) => encoded.len() as isize,
        Err(err) => write_error(error, err),
    }
}

/// Encodes a record group header whose symbol intervals apply from `start_ts` into
/// `buffer`, returning the number of bytes written, or -1 on error, writing the reason
/// to `error` when it is non-null. Fails with `Encode` if `start_ts` is
/// `UNDEF_TIMESTAMP` or a symbol exceeds 255 bytes.
///
/// # Safety
/// `intervals` must point to `intervals_len` intervals whose strings are valid for the
/// duration of the call. `buffer` must be valid for `capacity` bytes. `error`, if not
/// null, must be a valid pointer.
#[no_mangle]
pub unsafe extern "C" fn DbnRecordGroup_encode(
    start_ts: u64,
    intervals: *const SymbolIntervalRef,
    intervals_len: usize,
    buffer: *mut u8,
    capacity: usize,
    error: *mut EncodeError,
) -> isize {
    let encoded = match encode_record_group(start_ts, intervals, intervals_len) {
        Ok(encoded) => encoded,
        Err(err) => return write_error(error, err),
    };
    if buffer.is_null() || capacity < encoded.len() {
        return write_error(error, EncodeError::BufferTooSmall);
    }
    buffer.copy_from_nonoverlapping(encoded.as_ptr(), encoded.len());
    encoded.len() as isize
}
