use pyo3::{prelude::*, types::PyBytes};

use crate::{
    v4::{self, framing::RecordGroupHeader},
    SymbolInterval,
};

/// The header of a record group: the symbol intervals that apply from `start_ts`.
#[pyclass(module = "databento_dbn", name = "RecordGroupHeader", frozen)]
pub struct PyRecordGroupHeader {
    frame: Box<[u8]>,
    #[pyo3(get)]
    start_ts: u64,
    intervals: Vec<SymbolInterval>,
}

#[pymethods]
impl PyRecordGroupHeader {
    #[getter]
    fn intervals<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        self.intervals
            .iter()
            .map(|interval| Ok(interval.into_pyobject(py)?.into_any()))
            .collect()
    }

    fn __bytes__<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.frame)
    }

    fn __repr__(&self) -> String {
        format!(
            "RecordGroupHeader(start_ts={}, intervals={:?})",
            self.start_ts, self.intervals
        )
    }
}

/// Converts the framing record `rec`, a record group header, to Python.
///
/// # Errors
/// This function returns an error if `rec` isn't a valid record group header.
pub fn group_to_py<'py>(py: Python<'py>, rec: v4::RecordRef<'_>) -> PyResult<Bound<'py, PyAny>> {
    let group = RecordGroupHeader::parse(rec.as_ref())?;
    let header = PyRecordGroupHeader {
        frame: rec.as_ref().into(),
        start_ts: group.msg.start_ts,
        intervals: group.intervals()?,
    };
    Ok(Bound::new(py, header)?.into_any())
}
