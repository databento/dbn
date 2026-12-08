use std::num::NonZeroU64;

use napi_derive::napi;

/// The symbol a raw symbol resolved to over a range of dates.
#[napi(object, object_from_js = false)]
pub struct MappingInterval {
    /// The first date of the interval, as `YYYY-MM-DD`.
    pub start_date: String,
    /// The date after the last date of the interval, as `YYYY-MM-DD`.
    pub end_date: String,
    /// The symbol `rawSymbol` resolved to, or `""` when it didn't resolve.
    pub symbol: String,
}

/// How one requested symbol resolved over time.
#[napi(object, object_from_js = false)]
pub struct SymbolMapping {
    /// The symbol as requested.
    pub raw_symbol: String,
    /// The symbols it resolved to over time.
    pub intervals: Vec<MappingInterval>,
}

/// The header of a DBN stream, describing the query that produced it. Enums are
/// returned as their integer values.
#[napi(object, object_from_js = false)]
pub struct Metadata {
    /// The DBN version. When upgrading, this is the version upgraded to.
    pub version: u8,
    /// The dataset code.
    pub dataset: String,
    /// The schema, or `undefined` when the stream mixes schemas.
    pub schema: Option<u16>,
    /// The start of the query range, in nanoseconds since the UNIX epoch.
    pub start: u64,
    /// The end of the query range, or `undefined` when it has none.
    pub end: Option<u64>,
    /// The record limit of the query, or `undefined` when it has none.
    pub limit: Option<u64>,
    /// The input symbology type, or `undefined` when the stream mixes them.
    pub stype_in: Option<u8>,
    /// The output symbology type.
    pub stype_out: u8,
    /// Whether each record ends with the gateway send timestamp.
    pub ts_out: bool,
    /// The length in bytes of fixed-length symbol strings, including the NUL.
    pub symbol_cstr_len: u32,
    /// The requested symbols.
    pub symbols: Vec<String>,
    /// Symbols that resolved for only part of the query range.
    pub partial: Vec<String>,
    /// Symbols that didn't resolve.
    pub not_found: Vec<String>,
    /// How each requested symbol resolved.
    pub mappings: Vec<SymbolMapping>,
}

impl From<dbn::Metadata> for Metadata {
    fn from(metadata: dbn::Metadata) -> Self {
        let dbn::Metadata {
            version,
            dataset,
            schema,
            start,
            end,
            limit,
            stype_in,
            stype_out,
            ts_out,
            symbol_cstr_len,
            layout: _,
            symbols,
            partial,
            not_found,
            mappings,
            intervals: _,
        } = metadata;
        Self {
            version,
            dataset,
            schema: schema.map(|schema| schema as u16),
            start,
            end: end.map(NonZeroU64::get),
            limit: limit.map(NonZeroU64::get),
            stype_in: stype_in.map(|stype| stype as u8),
            stype_out: stype_out as u8,
            ts_out,
            symbol_cstr_len: symbol_cstr_len as u32,
            symbols,
            partial,
            not_found,
            mappings: mappings
                .into_iter()
                .map(|mapping| SymbolMapping {
                    raw_symbol: mapping.raw_symbol,
                    intervals: mapping
                        .intervals
                        .into_iter()
                        .map(|interval| MappingInterval {
                            start_date: interval.start_date.to_string(),
                            end_date: interval.end_date.to_string(),
                            symbol: interval.symbol,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}
