use std::{ffi::c_char, fmt::Display};

use pyo3::{exceptions::PyTypeError, prelude::*, types::PyDate, IntoPyObjectExt, PyTypeInfo};

use crate::{
    layout::{window, DynField, FieldDef},
    pretty::px_to_f64,
    python::conversions::new_py_timestamp_or_datetime,
    record::days_to_date,
    v4::{
        fields::{DecodeField, Field, ScalarValue, ENUM_CHAR_ID},
        types::{BitSet32, CStr, Char, Date, Decimal, EnumChar, EnumField, OpenEnum, TimestampNs},
    },
    FlagSet,
};

use super::{record::PyRecordV4, records::FIELD_INFOS};

/// Decodes a field from a record's bytes at the definition its stream resolved.
type ReadFn = for<'py> fn(&[u8], &FieldDef, Python<'py>) -> ReadResult<'py>;
type ReadResult<'py> = PyResult<Option<Bound<'py, PyAny>>>;

/// A registry field Python reads by name, with its type and how to read it.
pub(super) struct FieldInfo {
    pub id: u16,
    pub name: &'static str,
    type_id: u8,
    array_wire_size: Option<u16>,
    label_name: Option<&'static str>,
    read: ReadFn,
    /// Reads the field converted for display, for decimals, timestamps, and dates.
    read_pretty: Option<ReadFn>,
}

impl FieldInfo {
    pub(super) const fn new<T: PyFieldValue>(name: &'static str, field: Field<T>) -> Self {
        Self {
            id: field.id(),
            name,
            type_id: T::TYPE_ID,
            array_wire_size: T::ARRAY_WIRE_SIZE,
            label_name: match T::LABELS {
                Some(labels) => Some(labels.name),
                None => None,
            },
            read: read_field::<T>,
            read_pretty: None,
        }
    }

    pub(super) const fn decimal(name: &'static str, field: Field<Decimal>) -> Self {
        Self {
            read_pretty: Some(read_pretty_px),
            ..Self::new(name, field)
        }
    }

    pub(super) const fn timestamp(name: &'static str, field: Field<TimestampNs>) -> Self {
        Self {
            read_pretty: Some(read_pretty_ts),
            ..Self::new(name, field)
        }
    }

    pub(super) const fn date(name: &'static str, field: Field<Date>) -> Self {
        Self {
            read_pretty: Some(read_pretty_date),
            ..Self::new(name, field)
        }
    }

    /// Whether `field` has this registry field's type.
    pub(super) fn has_type_of(&self, field: &DynField<'_>) -> bool {
        field.has_type(self.type_id, self.array_wire_size, self.label_name)
    }

    pub(super) fn read<'py>(
        &self,
        bytes: &[u8],
        def: &FieldDef,
        is_pretty: bool,
        py: Python<'py>,
    ) -> ReadResult<'py> {
        let read = match (is_pretty, self.read_pretty) {
            (true, Some(read_pretty)) => read_pretty,
            _ => self.read,
        };
        read(bytes, def, py)
    }
}

fn decode<'a, T: DecodeField>(bytes: &'a [u8], def: &FieldDef) -> Option<T::Value<'a>> {
    T::decode(window(bytes, def.offset, def.size)?, def.scale)
}

fn read_field<'py, T: PyFieldValue>(
    bytes: &[u8],
    def: &FieldDef,
    py: Python<'py>,
) -> ReadResult<'py> {
    decode::<T>(bytes, def)
        .map(|value| T::value_to_py(value, py))
        .transpose()
}

fn read_pretty_px<'py>(bytes: &[u8], def: &FieldDef, py: Python<'py>) -> ReadResult<'py> {
    decode::<Decimal>(bytes, def)
        .map(|px| px_to_f64(px.raw).into_bound_py_any(py))
        .transpose()
}

fn read_pretty_ts<'py>(bytes: &[u8], def: &FieldDef, py: Python<'py>) -> ReadResult<'py> {
    Ok(match decode::<TimestampNs>(bytes, def) {
        Some(ts) => new_py_timestamp_or_datetime(py, ts)?,
        None => None,
    })
}

fn read_pretty_date<'py>(bytes: &[u8], def: &FieldDef, py: Python<'py>) -> ReadResult<'py> {
    Ok(match decode::<Date>(bytes, def) {
        Some(days) => new_py_date(py, days)?,
        None => None,
    })
}

/// Reads a registry field as an attribute of `RecordV4`: the value, or `None` if the
/// record's layout doesn't declare it.
#[pyclass(module = "databento_dbn", frozen)]
pub(super) struct FieldDescriptor {
    /// The index in [`FIELD_INFOS`].
    pub index: usize,
    is_pretty: bool,
}

#[pymethods]
impl FieldDescriptor {
    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        let Some(obj) = obj else {
            return Ok(slf.clone().into_any());
        };
        let desc = slf.get();
        Ok(PyRecordV4::view(obj.cast::<PyRecordV4>()?)
            .read_registry(py, desc.index, desc.is_pretty)?
            .unwrap_or_else(|| py.None().into_bound(py)))
    }
}

/// Adds an attribute to `RecordV4` for every registry field, plus a `pretty_` one for
/// decimals, timestamps, and dates.
///
/// # Errors
/// This function returns an error if `RecordV4` already defines one of the names, or
/// setting an attribute fails.
pub(super) fn install_field_descriptors(py: Python<'_>) -> PyResult<()> {
    let class = PyRecordV4::type_object(py);
    let own = class.getattr("__dict__")?;
    for (index, info) in FIELD_INFOS.iter().enumerate() {
        let names = [
            Some((info.name.to_owned(), false)),
            info.read_pretty
                .map(|_| (format!("pretty_{}", info.name), true)),
        ];
        for (name, is_pretty) in names.into_iter().flatten() {
            if own.contains(&name)? {
                return Err(PyTypeError::new_err(format!(
                    "registry field `{name}` collides with a `RecordV4` attribute"
                )));
            }
            class.setattr(&name, Bound::new(py, FieldDescriptor { index, is_pretty })?)?;
        }
    }
    Ok(())
}

/// A registry field type and how its decoded value converts to Python.
pub(super) trait PyFieldValue: DecodeField {
    fn value_to_py<'py>(value: Self::Value<'_>, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

macro_rules! impl_py_field_value_as_is {
    ($($t:ty),*) => {$(
        impl PyFieldValue for $t {
            fn value_to_py<'py>(value: $t, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                value.into_bound_py_any(py)
            }
        }
    )*};
}
impl_py_field_value_as_is!(u8, u16, u32, u64, i8, i16, i32, i64, f64);

impl PyFieldValue for Decimal {
    fn value_to_py<'py>(value: Decimal, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value.raw.into_bound_py_any(py)
    }
}

impl PyFieldValue for TimestampNs {
    fn value_to_py<'py>(value: u64, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value.into_bound_py_any(py)
    }
}

impl PyFieldValue for Date {
    fn value_to_py<'py>(value: u32, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value.into_bound_py_any(py)
    }
}

impl PyFieldValue for Char {
    fn value_to_py<'py>(value: c_char, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        char::from(value as u8).into_bound_py_any(py)
    }
}

impl PyFieldValue for EnumChar {
    fn value_to_py<'py>(value: c_char, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Char::value_to_py(value, py)
    }
}

impl PyFieldValue for BitSet32 {
    fn value_to_py<'py>(value: u32, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value.into_bound_py_any(py)
    }
}

impl PyFieldValue for CStr {
    fn value_to_py<'py>(value: &str, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value.into_bound_py_any(py)
    }
}

impl PyFieldValue for FlagSet {
    fn value_to_py<'py>(value: FlagSet, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value.raw().into_bound_py_any(py)
    }
}

impl<E> PyFieldValue for OpenEnum<E>
where
    E: EnumField + TryFrom<E::Repr> + for<'py> IntoPyObject<'py>,
    E::Repr:
        Display + Into<u16> + for<'py> IntoPyObject<'py> + for<'a> DecodeField<Value<'a> = E::Repr>,
{
    // Like the compiled getters: a value with no variant returns its raw value
    fn value_to_py<'py>(value: OpenEnum<E>, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match value.get() {
            Ok(variant) => variant.into_bound_py_any(py),
            Err(_) if E::TYPE_ID == ENUM_CHAR_ID => {
                char::from(value.raw().into() as u8).into_bound_py_any(py)
            }
            Err(_) => value.raw().into_bound_py_any(py),
        }
    }
}

/// Converts a scalar read through the stream layout, as the text encoders do: enums and
/// bit sets as their raw value.
pub(super) fn scalar_to_py<'py>(
    value: ScalarValue<'_>,
    is_pretty: bool,
    py: Python<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    match value {
        ScalarValue::U8(v) => v.into_bound_py_any(py),
        ScalarValue::U16(v) => v.into_bound_py_any(py),
        ScalarValue::U32(v) => v.into_bound_py_any(py),
        ScalarValue::U64(v) => v.into_bound_py_any(py),
        ScalarValue::I8(v) => v.into_bound_py_any(py),
        ScalarValue::I16(v) => v.into_bound_py_any(py),
        ScalarValue::I32(v) => v.into_bound_py_any(py),
        ScalarValue::I64(v) => v.into_bound_py_any(py),
        ScalarValue::F32(v) => v.into_bound_py_any(py),
        ScalarValue::F64(v) => v.into_bound_py_any(py),
        ScalarValue::Decimal(v) if is_pretty => px_to_f64(v.raw).into_bound_py_any(py),
        ScalarValue::Decimal(v) => Decimal::value_to_py(v, py),
        ScalarValue::Timestamp(v) if is_pretty => {
            new_py_timestamp_or_datetime(py, v)?.into_bound_py_any(py)
        }
        ScalarValue::Timestamp(v) => v.into_bound_py_any(py),
        ScalarValue::Date(v) if is_pretty => new_py_date(py, v)?.into_bound_py_any(py),
        ScalarValue::Date(v) => v.into_bound_py_any(py),
        ScalarValue::Char(v) => Char::value_to_py(v, py),
        ScalarValue::Str(v) => v.into_bound_py_any(py),
    }
}

fn new_py_date(py: Python<'_>, days: u32) -> PyResult<Option<Bound<'_, PyAny>>> {
    days_to_date(days)
        .map(|date| {
            PyDate::new(py, date.year(), date.month() as u8, date.day()).map(Bound::into_any)
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn field_infos_are_unique_by_id_and_name() {
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for info in FIELD_INFOS {
            assert!(ids.insert(info.id), "duplicate field ID {:#06X}", info.id);
            assert!(
                names.insert(info.name),
                "duplicate field name {}",
                info.name
            );
        }
    }
}
