//! The stream layout of DBN version 4 metadata, resolved against the compiled record
//! structs.

use std::{ptr::null_mut, slice};

use dbn::{
    layout::{wire, FieldDef, LayoutIndex, StreamLayout, Verdict},
    v4::layouts::default_layout,
    Metadata,
};

use crate::{
    encode::{write_error, EncodeError},
    metadata::StrRef,
};

/// A stream layout with each record type and field resolved against the compiled
/// record structs.
pub struct StreamLayoutInfo {
    layout: StreamLayout,
    index: LayoutIndex,
    encoded: Vec<u8>,
}

/// One record type of a stream layout.
#[repr(C)]
pub struct RecordLayoutInfo {
    pub rtype: u16,
    /// The `Schema` discriminant.
    pub schema: u16,
    /// The size in bytes of the record without extension fields.
    pub base_record_size: u16,
    /// The size in bytes of every record of this type in the stream.
    pub record_size: u16,
    /// The `Verdict` discriminant.
    pub verdict: u8,
    /// Whether the layout is the compiled struct's, with no extension fields, so a
    /// compiled struct can be encoded into the stream.
    pub has_compiled_hash: bool,
    pub layout_hash: u64,
    /// The number of field definitions, including padding.
    pub fields_count: usize,
}

/// Resolves the stream layout of version 4 `metadata`. Returns null for DBN versions 1
/// to 3, which carry no layout. The result must be freed with
/// `DbnStreamLayoutInfo_free`.
///
/// # Safety
/// Verifies `metadata` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnMetadata_layout(metadata: *const Metadata) -> *mut StreamLayoutInfo {
    let Some(layout) = metadata.as_ref().and_then(|m| m.layout.as_ref()) else {
        return null_mut();
    };
    let mut encoded = Vec::new();
    if wire::encode(&mut encoded, layout).is_err() {
        return null_mut();
    }
    let Ok(index) = LayoutIndex::new(layout, default_layout()) else {
        return null_mut();
    };
    Box::into_raw(Box::new(StreamLayoutInfo {
        layout: layout.clone(),
        index,
        encoded,
    }))
}

/// The number of record types in the layout.
///
/// # Safety
/// Verifies `layout` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnStreamLayoutInfo_record_layouts_count(
    layout: *const StreamLayoutInfo,
) -> usize {
    layout.as_ref().map_or(0, |l| l.layout.record_layouts.len())
}

/// The record type at `index`. Returns `true` and sets `out` on success; returns
/// `false` if out of bounds.
///
/// # Safety
/// Verifies `layout` and `out` are not null.
#[no_mangle]
pub unsafe extern "C" fn DbnStreamLayoutInfo_record_layout(
    layout: *const StreamLayoutInfo,
    index: usize,
    out: *mut RecordLayoutInfo,
) -> bool {
    let (Some(layout), Some(out)) = (layout.as_ref(), out.as_mut()) else {
        return false;
    };
    let Some(rec) = layout.layout.record_layouts.get(index) else {
        return false;
    };
    let verdict = layout.index.verdict(rec.rtype).unwrap_or(Verdict::Dynamic);
    *out = RecordLayoutInfo {
        rtype: rec.rtype,
        schema: rec.schema,
        base_record_size: rec.base_record_size,
        record_size: rec.record_size(),
        verdict: verdict as u8,
        has_compiled_hash: default_layout()
            .record_layout(rec.rtype)
            .is_some_and(|compiled| compiled.layout_hash == rec.layout_hash),
        layout_hash: rec.layout_hash,
        fields_count: rec.field_defs.len(),
    };
    true
}

/// Writes the field at `field_index` of the record type at `record_index` to `out` and
/// returns its name, which borrows from `layout`. Returns a null `StrRef` and leaves
/// `out` unchanged if either index is out of bounds.
///
/// # Safety
/// Verifies `layout` and `out` are not null.
#[no_mangle]
pub unsafe extern "C" fn DbnStreamLayoutInfo_field(
    layout: *const StreamLayoutInfo,
    record_index: usize,
    field_index: usize,
    out: *mut FieldDef,
) -> StrRef {
    let (Some(layout), Some(out)) = (layout.as_ref(), out.as_mut()) else {
        return StrRef::null();
    };
    let Some(rec) = layout.layout.record_layouts.get(record_index) else {
        return StrRef::null();
    };
    let (Some(def), Some(name)) = (
        rec.field_defs.get(field_index),
        rec.field_names.get(field_index),
    ) else {
        return StrRef::null();
    };
    *out = *def;
    StrRef::from_str(name)
}

/// Returns the byte offset of the field with ID `field_id` in `rtype`'s records if the
/// stream declares it with the given type, or -1 if it's absent or has another type.
/// `array_wire_size` is the array's size in bytes, or 0 for a scalar. `label_name` is
/// the name of an enum's or bit set's labels, or empty to skip that check.
///
/// # Safety
/// Verifies `layout` is not null. `label_name` must point to `label_name.len` bytes.
#[no_mangle]
pub unsafe extern "C" fn DbnStreamLayoutInfo_offset_of(
    layout: *const StreamLayoutInfo,
    rtype: u16,
    field_id: u16,
    type_id: u8,
    array_wire_size: u16,
    label_name: StrRef,
) -> i32 {
    let Some(layout) = layout.as_ref() else {
        return -1;
    };
    let Some(field) = layout.index.field_by_id(rtype, field_id) else {
        return -1;
    };
    let label_name = if label_name.len == 0 || label_name.data.is_null() {
        None
    } else {
        match std::str::from_utf8(slice::from_raw_parts(
            label_name.data.cast::<u8>(),
            label_name.len,
        )) {
            Ok(name) => Some(name),
            Err(_) => return -1,
        }
    };
    if field.has_type(
        type_id,
        (array_wire_size != 0).then_some(array_wire_size),
        label_name,
    ) {
        i32::from(field.def().offset)
    } else {
        -1
    }
}

/// The number of bytes `DbnStreamLayoutInfo_encode` writes.
///
/// # Safety
/// Verifies `layout` is not null.
#[no_mangle]
pub unsafe extern "C" fn DbnStreamLayoutInfo_encoded_size(
    layout: *const StreamLayoutInfo,
) -> usize {
    layout.as_ref().map_or(0, |l| l.encoded.len())
}

/// Writes the layout in its DBN wire format into `buffer`, as `V4MetadataRef::layout`
/// takes it. Returns the number of bytes written, or -1 on error, writing the reason to
/// `error` when it is non-null.
///
/// # Safety
/// `buffer` must be valid for `capacity` bytes. `error`, if not null, must be a valid
/// pointer.
#[no_mangle]
pub unsafe extern "C" fn DbnStreamLayoutInfo_encode(
    layout: *const StreamLayoutInfo,
    buffer: *mut u8,
    capacity: usize,
    error: *mut EncodeError,
) -> isize {
    let Some(layout) = layout.as_ref() else {
        return write_error(error, EncodeError::InvalidLayout);
    };
    if buffer.is_null() || capacity < layout.encoded.len() {
        return write_error(error, EncodeError::BufferTooSmall);
    }
    buffer.copy_from_nonoverlapping(layout.encoded.as_ptr(), layout.encoded.len());
    layout.encoded.len() as isize
}

/// Frees a stream layout.
///
/// # Safety
/// `layout` must have come from `DbnMetadata_layout` and not been freed already. It
/// must not be used after this call.
#[no_mangle]
pub unsafe extern "C" fn DbnStreamLayoutInfo_free(layout: *mut StreamLayoutInfo) {
    if !layout.is_null() {
        drop(Box::from_raw(layout));
    }
}
