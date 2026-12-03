use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    mem::size_of,
    ptr,
    sync::Arc,
};

use pyo3::{
    exceptions::{PyMemoryError, PyTypeError},
    ffi,
    prelude::*,
    types::{PyBytes, PyDict, PyType},
    IntoPyObjectExt, PyTypeInfo,
};

use crate::{
    encode::resolved_layout::ResolvedStreamLayout,
    layout::{upgrade_layout, FieldDef, LayoutIndex, RecordLayout, Verdict},
    python::{conversions::new_py_timestamp_or_datetime, to_py_err},
    v4::{self, layouts::default_layout},
    Error, HasRType, Metadata, Record, SType,
};

use super::{
    field::{scalar_to_py, FieldDescriptor, FieldInfo},
    records::{rtype_class, FIELD_INFOS},
};

/// What every record of a stream shares: its layout, resolved once.
pub struct StreamCtx {
    metadata: Metadata,
    resolved: ResolvedStreamLayout,
    /// One entry per rtype the layout declares.
    rtypes: Box<[RtypeFields]>,
}

impl StreamCtx {
    /// Resolves the stream layout of version 4 `metadata`.
    ///
    /// # Errors
    /// This function returns an error if `metadata` has no stream layout or the layout
    /// has a field type or decimal scale that isn't supported.
    pub fn new(py: Python<'_>, metadata: Metadata) -> crate::Result<Self> {
        let layout = metadata
            .layout
            .as_ref()
            .ok_or_else(|| Error::decode("version 4 metadata has no stream layout"))?;
        let resolved = ResolvedStreamLayout::new(layout).ok_or_else(|| {
            Error::decode("stream layout has a field type or decimal scale that isn't supported")
        })?;
        let index = LayoutIndex::new(layout, default_layout())?;
        let rtypes = layout
            .record_layouts
            .iter()
            .map(|rec| {
                // Only records that cast to their compiled struct get its subclass
                let subclass = rtype_class(py, rec.rtype)
                    .filter(|_| index.verdict(rec.rtype) == Some(Verdict::Compiled));
                let compiled = subclass
                    .as_ref()
                    .and_then(|_| default_layout().record_layout(rec.rtype));
                RtypeFields {
                    rtype: rec.rtype,
                    record_size: usize::from(rec.record_size()),
                    fields: resolve_fields(&index, rec.rtype, compiled),
                    py_class: subclass
                        .unwrap_or_else(|| PyRecordV4::type_object(py))
                        .unbind(),
                }
            })
            .collect();
        Ok(Self {
            resolved,
            rtypes,
            metadata,
        })
    }

    /// The layout of version 1 to 3 records upgraded to version 4 without metadata.
    ///
    /// # Errors
    /// This function returns an error if resolving the upgraded layout fails.
    pub fn upgraded(py: Python<'_>, ts_out: bool) -> crate::Result<Self> {
        Self::new(
            py,
            Metadata::builder()
                .version(v4::DBN_VERSION)
                .dataset(String::new())
                .schema(None)
                .start(0)
                .stype_in(None)
                .stype_out(SType::InstrumentId)
                .ts_out(ts_out)
                .layout(upgrade_layout(ts_out, None))
                .build(),
        )
    }

    fn rtype_fields(&self, rtype: u16) -> Option<&RtypeFields> {
        self.rtypes.iter().find(|fields| fields.rtype == rtype)
    }
}

/// How a registry field reads in records of one rtype.
#[derive(Debug, Clone, Copy)]
enum Resolved {
    /// Declared with the registry's type, at this definition's offset in the record.
    Field(FieldDef),
    Absent,
    /// Declared with a different type than the registry's.
    WrongType,
}

/// Resolves every registry field for records of `rtype`, indexed like [`FIELD_INFOS`].
/// `compiled` is the layout of the struct the records' subclass reads, which names some
/// registry fields differently.
fn resolve_fields(
    index: &LayoutIndex,
    rtype: u16,
    compiled: Option<&RecordLayout>,
) -> Box<[Resolved]> {
    FIELD_INFOS
        .iter()
        .map(|info| match index.field_by_id(rtype, info.id) {
            _ if compiled.is_some_and(|compiled| is_renamed(compiled, info)) => Resolved::Absent,
            Some(field) if info.has_type_of(&field) => Resolved::Field(*field.def()),
            Some(_) => Resolved::WrongType,
            None => Resolved::Absent,
        })
        .collect()
}

/// How records of one rtype read registry fields.
struct RtypeFields {
    rtype: u16,
    record_size: usize,
    /// Indexed like [`FIELD_INFOS`].
    fields: Box<[Resolved]>,
    py_class: Py<PyType>,
}

/// The offset of [`PyRecordV4`] in its Python object: right after the object header.
const CONTENTS_OFFSET: usize = size_of::<ffi::PyObject>();
/// The offset of the record bytes in a record object.
// Equal to the class's `tp_basicsize`, which `check_object_layout` verifies
const RECORD_OFFSET: usize = CONTENTS_OFFSET + size_of::<PyRecordV4>();
const _: () = assert!(
    RECORD_OFFSET.is_multiple_of(8),
    "records must be 8-byte aligned"
);

/// A DBN version 4 record.
// The record's bytes follow this struct in the same allocation, at the class's
// `tp_basicsize`. Only `PyRecordV4::alloc` creates one.
#[pyclass(module = "databento_dbn", name = "RecordV4", frozen, subclass)]
#[repr(C, align(8))]
pub struct PyRecordV4 {
    stream: Arc<StreamCtx>,
}

/// A record's bytes and stream, borrowed from the object pointer so the record's
/// provenance covers the whole allocation.
pub(super) struct RecordView<'a> {
    rec: v4::RecordRef<'a>,
    stream: &'a StreamCtx,
}

/// Converts the version 4 record `rec` from a stream described by `stream` to Python,
/// copying it.
///
/// # Errors
/// This function returns an error if the record's size differs from the size its
/// layout declares.
pub fn record_to_py<'py>(
    py: Python<'py>,
    rec: v4::RecordRef<'_>,
    stream: &Arc<StreamCtx>,
) -> PyResult<Bound<'py, PyAny>> {
    let hd = rec.header();
    // An rtype the layout doesn't declare has no size to check, and no fields to read
    let Some(declared) = stream.rtype_fields(hd.rtype) else {
        return PyRecordV4::alloc(&PyRecordV4::type_object(py), rec, stream);
    };
    if hd.record_size() != declared.record_size {
        return Err(to_py_err(format!(
            "record of rtype {:#06X} has {} bytes, but its layout declares {}",
            hd.rtype,
            hd.record_size(),
            declared.record_size
        )));
    }
    PyRecordV4::alloc(declared.py_class.bind(py), rec, stream)
}

/// Fails the import if pyo3 lays out record objects differently than
/// [`PyRecordV4::alloc`] writes them.
///
/// # Errors
/// This function returns an error if `class`'s size, item size, flags, or constructor
/// differ from what `alloc` requires.
pub(super) fn check_object_layout(class: &Bound<'_, PyType>) -> PyResult<()> {
    let tp = class.as_type_ptr();
    // SAFETY: `tp` is a live type object, and only read
    let (basicsize, itemsize, flags, has_new) = unsafe {
        (
            (*tp).tp_basicsize,
            (*tp).tp_itemsize,
            // `tp_flags` is atomic on free-threaded builds
            ffi::PyType_GetFlags(tp),
            (*tp).tp_new.is_some(),
        )
    };
    let is_gc = flags & ffi::Py_TPFLAGS_HAVE_GC != 0;
    if usize::try_from(basicsize).ok() != Some(RECORD_OFFSET) || itemsize != 0 || is_gc || has_new {
        return Err(to_py_err(format!(
            "`{class}` has an object layout record allocation doesn't support: basic size \
             {basicsize} (expected {RECORD_OFFSET}), item size {itemsize}, GC {is_gc}, \
             constructor {has_new}"
        )));
    }
    Ok(())
}

impl PyRecordV4 {
    fn alloc<'py>(
        class: &Bound<'py, PyType>,
        rec: v4::RecordRef<'_>,
        stream: &Arc<StreamCtx>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = class.py();
        let bytes = rec.as_ref();
        let tp = class.as_type_ptr();
        // SAFETY: `check_object_layout` proved `class` is non-GC with no item size, and
        // holds `PyRecordV4` at `CONTENTS_OFFSET` and nothing after it.
        // `tp_dealloc` drops the contents and frees the block with `PyObject_Free`
        unsafe {
            let obj = ffi::PyObject_Malloc(RECORD_OFFSET + bytes.len()).cast::<u8>();
            if obj.is_null() {
                return Err(PyMemoryError::new_err(()));
            }
            ptr::write_bytes(obj, 0, RECORD_OFFSET);
            ffi::PyObject_Init(obj.cast(), tp);
            ptr::write(
                obj.add(CONTENTS_OFFSET).cast(),
                Self {
                    stream: Arc::clone(stream),
                },
            );
            ptr::copy_nonoverlapping(bytes.as_ptr(), obj.add(RECORD_OFFSET), bytes.len());
            Ok(Bound::from_owned_ptr(py, obj.cast()))
        }
    }

    /// The record as `T`, the compiled struct of its subclass.
    pub(super) fn compiled<'a, T: HasRType<Header = v4::RecordHeader>>(
        slf: &'a Bound<'_, Self>,
    ) -> PyResult<&'a T> {
        Self::view(slf).rec.get::<T>().ok_or_else(|| {
            PyTypeError::new_err(format!("record isn't a `{}`", std::any::type_name::<T>()))
        })
    }

    pub(super) fn view<'a>(slf: &'a Bound<'_, Self>) -> RecordView<'a> {
        // SAFETY: only `alloc` creates instances, as the classes can't be instantiated from
        // Python, and it places a whole record at `RECORD_OFFSET` of the object's
        // allocation
        let rec = unsafe {
            v4::RecordRef::unchecked_from_header(
                slf.as_ptr()
                    .cast::<u8>()
                    .add(RECORD_OFFSET)
                    .cast::<v4::RecordHeader>(),
            )
        };
        RecordView {
            rec,
            stream: &slf.get().stream,
        }
    }
}

impl<'a> RecordView<'a> {
    fn header(&self) -> &'a v4::RecordHeader {
        self.rec.header()
    }

    fn bytes(&self) -> &[u8] {
        self.rec.as_ref()
    }

    fn rtype_to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let hd = self.header();
        match hd.rtype() {
            Ok(rtype) => rtype.into_bound_py_any(py),
            Err(_) => hd.rtype.into_bound_py_any(py),
        }
    }

    /// How the registry field at `index` reads for this record's rtype.
    fn resolved(&self, index: usize) -> &'a Resolved {
        self.stream
            .rtype_fields(self.header().rtype)
            .map_or(&Resolved::Absent, |rtype| &rtype.fields[index])
    }

    /// The definition of the registry field at `index`. `None` if the stream doesn't
    /// declare it for this record's rtype.
    fn field_def(&self, index: usize) -> PyResult<Option<&'a FieldDef>> {
        match self.resolved(index) {
            Resolved::Field(def) => Ok(Some(def)),
            Resolved::Absent => Ok(None),
            Resolved::WrongType => Err(PyTypeError::new_err(format!(
                "field `{}` is declared for rtype {:#06X} with a different type than the \
                 registry's",
                FIELD_INFOS[index].name,
                self.header().rtype
            ))),
        }
    }

    /// Reads the registry field at `index`. `None` if it's absent from this record.
    pub(super) fn read_registry<'py>(
        &self,
        py: Python<'py>,
        index: usize,
        is_pretty: bool,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        match self.field_def(index)? {
            Some(def) => FIELD_INFOS[index].read(self.bytes(), def, is_pretty, py),
            None => Ok(None),
        }
    }
}

#[pymethods]
impl PyRecordV4 {
    #[getter]
    fn rtype<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        Self::view(slf).rtype_to_py(slf.py())
    }

    #[getter]
    fn publisher_id(slf: &Bound<'_, Self>) -> u16 {
        Self::view(slf).header().publisher_id
    }

    #[getter]
    fn instrument_id(slf: &Bound<'_, Self>) -> u64 {
        Self::view(slf).header().instrument_id
    }

    #[getter]
    fn ts_event(slf: &Bound<'_, Self>) -> u64 {
        Self::view(slf).header().ts_event
    }

    #[getter]
    fn pretty_ts_event<'py>(slf: &Bound<'py, Self>) -> PyResult<Option<Bound<'py, PyAny>>> {
        new_py_timestamp_or_datetime(slf.py(), Self::view(slf).header().ts_event)
    }

    #[getter]
    fn ts_index(slf: &Bound<'_, Self>) -> u64 {
        Self::view(slf).rec.raw_index_ts()
    }

    #[getter]
    fn pretty_ts_index<'py>(slf: &Bound<'py, Self>) -> PyResult<Option<Bound<'py, PyAny>>> {
        new_py_timestamp_or_datetime(slf.py(), Self::view(slf).rec.raw_index_ts())
    }

    fn record_size(slf: &Bound<'_, Self>) -> usize {
        Self::view(slf).bytes().len()
    }

    /// Returns the record's fields by the names the CSV encoder gives its columns.
    #[pyo3(signature = (pretty = false))]
    fn to_dict<'py>(slf: &Bound<'py, Self>, pretty: bool) -> PyResult<Bound<'py, PyDict>> {
        let py = slf.py();
        let view = Self::view(slf);
        let dict = PyDict::new(py);
        let hd = view.header();
        if let Ok(layout) = view.stream.resolved.get(hd.rtype) {
            for column in &layout.columns {
                let value = column
                    .scalar
                    .read(view.bytes())
                    .map(|value| scalar_to_py(value, pretty, py))
                    .transpose()?;
                dict.set_item(&column.name, value)?;
            }
        } else {
            let ts_event = if pretty {
                new_py_timestamp_or_datetime(py, hd.ts_event)?.into_bound_py_any(py)?
            } else {
                hd.ts_event.into_bound_py_any(py)?
            };
            dict.set_item("ts_event", ts_event)?;
            dict.set_item("rtype", hd.rtype)?;
            dict.set_item("publisher_id", hd.publisher_id)?;
            dict.set_item("instrument_id", hd.instrument_id)?;
        }
        Ok(dict)
    }

    fn __bytes__<'py>(slf: &Bound<'py, Self>) -> Bound<'py, PyBytes> {
        PyBytes::new(slf.py(), Self::view(slf).bytes())
    }

    fn __eq__(slf: &Bound<'_, Self>, other: &Bound<'_, Self>) -> bool {
        let (lhs, rhs) = (Self::view(slf), Self::view(other));
        lhs.bytes() == rhs.bytes()
            && (ptr::eq(lhs.stream, rhs.stream)
                || lhs.stream.metadata.layout == rhs.stream.metadata.layout)
    }

    fn __hash__(slf: &Bound<'_, Self>) -> u64 {
        let mut hasher = DefaultHasher::new();
        Self::view(slf).bytes().hash(&mut hasher);
        hasher.finish()
    }

    fn __sizeof__(slf: &Bound<'_, Self>) -> usize {
        RECORD_OFFSET + Self::view(slf).bytes().len()
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let fields = Self::to_dict(slf, false)?
            .iter()
            .map(|(name, value)| Ok(format!("{name}={}", value.repr()?)))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(format!("{}({})", slf.get_type().name()?, fields.join(", ")))
    }

    fn __dir__(slf: &Bound<'_, Self>) -> PyResult<Vec<String>> {
        let names: Vec<String> = slf
            .py()
            .import("builtins")?
            .getattr("object")?
            .getattr("__dir__")?
            .call1((slf,))?
            .extract()?;
        let class = slf.get_type();
        let view = Self::view(slf);
        let mut listed = Vec::with_capacity(names.len());
        for name in names {
            // Leaves out the registry fields this record's layout doesn't declare
            let is_absent = class.getattr(&name).is_ok_and(|attr| {
                attr.cast::<FieldDescriptor>()
                    .is_ok_and(|desc| matches!(view.resolved(desc.get().index), Resolved::Absent))
            });
            if !is_absent {
                listed.push(name);
            }
        }
        Ok(listed)
    }
}

fn is_renamed(compiled: &RecordLayout, info: &FieldInfo) -> bool {
    compiled
        .field_defs
        .iter()
        .zip(&compiled.field_names)
        .any(|(def, name)| def.field_id == info.id && name != info.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::python::v4::records::record_classes;

    #[test]
    fn contents_offset_matches_pyo3() {
        Python::initialize();
        Python::attach(|py| {
            let metadata = Metadata::builder()
                .version(v4::DBN_VERSION)
                .dataset(String::new())
                .schema(None)
                .start(0)
                .stype_in(None)
                .stype_out(SType::InstrumentId)
                .layout(default_layout().clone())
                .build();
            let stream = Arc::new(StreamCtx::new(py, metadata).unwrap());
            // Without a record, so only its contents' address is read
            let obj = Bound::new(py, PyRecordV4 { stream }).unwrap();
            let offset = ptr::from_ref(obj.get()) as usize - obj.as_ptr() as usize;
            assert_eq!(offset, CONTENTS_OFFSET);
            check_object_layout(&PyRecordV4::type_object(py)).unwrap();
            for (_, class) in record_classes(py) {
                check_object_layout(&class).unwrap();
            }
        });
    }
}
