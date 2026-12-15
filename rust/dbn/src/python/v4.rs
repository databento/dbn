mod field;
mod group;
mod record;
mod records;

use pyo3::{prelude::*, types::PyModule, PyTypeInfo};

use group::PyRecordGroupHeader;
use record::PyRecordV4;

pub use group::group_to_py;
pub use record::{record_to_py, StreamCtx};

/// Adds the version 4 record classes to `module`.
///
/// # Errors
/// This function returns an error if adding a class fails, or pyo3 lays out
/// `RecordV4` or one of its subclasses differently than record allocation expects.
pub fn add_classes(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    module.add_class::<PyRecordGroupHeader>()?;
    module.add_class::<PyRecordV4>()?;
    field::install_field_descriptors(py)?;
    record::check_object_layout(&PyRecordV4::type_object(py))?;
    for (name, class) in records::record_classes(py) {
        record::check_object_layout(&class)?;
        module.add(name, class)?;
    }
    Ok(())
}
