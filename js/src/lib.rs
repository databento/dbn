//! Node.js bindings for decoding Databento Binary Encoding (DBN).
//!
//! The binding returns records as raw bytes, the same as the C bindings. Reading
//! fields is left to the caller, which avoids a native call per record or field.

mod dbn_decoder;
mod error;
mod metadata;

pub use dbn_decoder::{DbnDecoder, DbnDecoderOptions, WriteResult};
pub use metadata::{MappingInterval, Metadata, SymbolMapping};
