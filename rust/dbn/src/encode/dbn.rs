//! Encoding DBN records into DBN, Zstandard-compressed or not.

use std::{
    io::{IoSlice, Write},
    mem::{transmute, MaybeUninit},
};

use crate::metadata::MetadataLengths;

/// Maximum number of `IoSlice`s to use in a single vectored write call.
const MAX_SLICES: usize = 128;

/// Bytes of symbology to buffer before writing, since OPRA symbology can run to
/// gigabytes.
const SYMBOLOGY_CHUNK_LEN: usize = 1 << 16;

/// Increment added to a record's header `length` field (in `LENGTH_MULTIPLIER` units)
/// when appending a `ts_out` timestamp.
const TS_OUT_LEN: u8 = (std::mem::size_of::<u64>() / crate::RecordHeader::LENGTH_MULTIPLIER) as u8;

fn record_slices<'s, 'a, H: crate::record::RecordHeaderKind>(
    records: &[crate::RecordRef<'a, H>],
    slices: &'s mut [MaybeUninit<IoSlice<'a>>; MAX_SLICES],
) -> &'s mut [IoSlice<'a>] {
    assert!(records.len() <= MAX_SLICES);
    for (elem, rec) in slices.iter_mut().zip(records) {
        elem.write(IoSlice::from(*rec));
    }
    // SAFETY: every element up to `records.len()` was just initialized
    unsafe {
        transmute::<&mut [MaybeUninit<IoSlice<'a>>], &mut [IoSlice<'a>]>(
            &mut slices[..records.len()],
        )
    }
}

fn write_records<W, H>(writer: &mut W, records: &[crate::RecordRef<'_, H>]) -> std::io::Result<()>
where
    W: Write,
    H: crate::record::RecordHeaderKind,
{
    let mut slices = [const { MaybeUninit::uninit() }; MAX_SLICES];
    for chunk in records.chunks(MAX_SLICES) {
        crate::encode::io_utils::write_all_vectored(writer, record_slices(chunk, &mut slices))?;
    }
    Ok(())
}

#[cfg(feature = "async")]
async fn write_records_async<W, H>(
    writer: &mut W,
    records: &[crate::RecordRef<'_, H>],
) -> std::io::Result<()>
where
    W: tokio::io::AsyncWriteExt + Unpin,
    H: crate::record::RecordHeaderKind,
{
    let mut slices = [const { MaybeUninit::uninit() }; MAX_SLICES];
    for chunk in records.chunks(MAX_SLICES) {
        crate::encode::io_utils::write_all_vectored_async(
            writer,
            record_slices(chunk, &mut slices),
        )
        .await?;
    }
    Ok(())
}

const TS_OUT_SLICES_PER_RECORD: usize = 3;
const TS_OUT_BATCH_LEN: usize = MAX_SLICES / TS_OUT_SLICES_PER_RECORD;

fn length_with_ts_out(record: crate::RecordRef) -> crate::Result<u8> {
    record.as_ref()[0]
        .checked_add(TS_OUT_LEN)
        .ok_or_else(|| crate::Error::encode("record length overflow adding ts_out"))
}

fn ts_out_slices<'s, 'a>(
    records: &'a [crate::RecordRef<'a>],
    lengths: &'a mut [u8; TS_OUT_BATCH_LEN],
    ts_out: &'a [u8; 8],
    slices: &'s mut [MaybeUninit<IoSlice<'a>>; MAX_SLICES],
) -> crate::Result<&'s mut [IoSlice<'a>]> {
    assert!(records.len() <= TS_OUT_BATCH_LEN);
    for ((rec, len), [len_slice, body_slice, ts_out_slice]) in records
        .iter()
        .zip(lengths.iter_mut())
        .zip(slices.as_chunks_mut::<TS_OUT_SLICES_PER_RECORD>().0)
    {
        *len = length_with_ts_out(*rec)?;
        let len: &'a u8 = len;
        len_slice.write(IoSlice::new(std::slice::from_ref(len)));
        body_slice.write(IoSlice::new(&rec.as_ref()[1..]));
        ts_out_slice.write(IoSlice::new(ts_out));
    }
    let slice_count = records.len() * TS_OUT_SLICES_PER_RECORD;
    // SAFETY: every element up to `slice_count` was just initialized
    Ok(unsafe {
        transmute::<&mut [MaybeUninit<IoSlice<'a>>], &mut [IoSlice<'a>]>(&mut slices[..slice_count])
    })
}

fn records_bytes<R: crate::encode::DbnEncodable>(records: &[R]) -> crate::Result<&[u8]> {
    for record in records {
        crate::encode::record_bytes(record)?;
    }
    // SAFETY: DBN records have no implicit padding and are POD structs
    Ok(unsafe { std::slice::from_raw_parts::<u8>(records.as_ptr().cast(), size_of_val(records)) })
}

fn check_pre_v4(metadata: &crate::Metadata) -> crate::Result<()> {
    if metadata.version >= crate::v4::DBN_VERSION {
        return Err(crate::Error::encode(format!(
            "this encoder writes DBN versions 1 to 3, not {}; use `encode::dbn::v4::Encoder`",
            metadata.version
        )));
    }
    Ok(())
}

fn metadata_lengths(version: u8) -> crate::Result<&'static MetadataLengths> {
    MetadataLengths::for_version(version).ok_or_else(|| {
        crate::Error::encode(format!(
            "can't encode Metadata with version {version} which is greater than the maximum \
             supported version {}",
            crate::v4::DBN_VERSION
        ))
    })
}

fn layout_of<'a>(
    lengths: &MetadataLengths,
    metadata: &'a crate::Metadata,
) -> crate::Result<Option<&'a crate::layout::StreamLayout>> {
    match (lengths.has_layout, metadata.layout.as_ref()) {
        (true, Some(layout)) => Ok(Some(layout)),
        (true, None) => Err(crate::Error::encode(
            "a DBN version 4 stream must carry a stream layout",
        )),
        (false, Some(_)) => Err(crate::Error::encode(format!(
            "DBN version {} has nowhere to put a stream layout",
            metadata.version
        ))),
        (false, None) => Ok(None),
    }
}

fn check_symbol_cstr_len(metadata: &crate::Metadata) -> crate::Result<u16> {
    let symbol_cstr_len = metadata.symbol_cstr_len;
    if metadata.version < crate::v4::DBN_VERSION {
        let expected = crate::compat::version_symbol_cstr_len(metadata.version);
        if symbol_cstr_len != expected {
            return Err(crate::Error::encode(format!(
                "DBN version {} symbols are {expected} bytes, not {symbol_cstr_len}",
                metadata.version
            )));
        }
    }
    u16::try_from(symbol_cstr_len)
        .ok()
        .filter(|&len| len > 0)
        .ok_or_else(|| {
            crate::Error::encode(format!(
                "symbol_cstr_len {symbol_cstr_len} is outside 1 to {}",
                u16::MAX
            ))
        })
}

fn encode_layout(
    lengths: &MetadataLengths,
    metadata: &crate::Metadata,
    symbol_cstr_len: u16,
) -> crate::Result<Vec<u8>> {
    let mut buf = Vec::new();
    if let Some(layout) = layout_of(lengths, metadata)? {
        crate::layout::validate_for_metadata(layout, symbol_cstr_len, metadata.ts_out)?;
        crate::layout::wire::encode(&mut buf, layout)?;
    }
    Ok(buf)
}

fn check_symbology(lengths: &MetadataLengths, metadata: &crate::Metadata) -> crate::Result<()> {
    if lengths.has_symbol_intervals && !metadata.mappings.is_empty() {
        return Err(crate::Error::encode(format!(
            "DBN version {} carries symbology in `intervals`, not `mappings`",
            metadata.version
        )));
    }
    if !lengths.has_symbol_intervals && !metadata.intervals.is_empty() {
        return Err(crate::Error::encode(format!(
            "DBN version {} carries symbology in `mappings`, not `intervals`",
            metadata.version
        )));
    }
    Ok(())
}

fn symbology_length(lengths: &MetadataLengths, metadata: &crate::Metadata) -> usize {
    const COUNT_LEN: usize = std::mem::size_of::<u32>();
    if lengths.has_symbol_intervals {
        let strs_len = |strs: &[String]| COUNT_LEN + crate::layout::wire::strs_len(strs);
        let intervals_len = COUNT_LEN
            + metadata
                .intervals
                .iter()
                .map(symbol_interval_len)
                .sum::<usize>();
        return strs_len(&metadata.symbols)
            + strs_len(&metadata.partial)
            + strs_len(&metadata.not_found)
            + intervals_len;
    }
    let symbol_len = metadata.symbol_cstr_len;
    let cstrs_len = |cstrs: &[String]| COUNT_LEN + cstrs.len() * symbol_len;
    let interval_len = std::mem::size_of::<u32>() * 2 + symbol_len;
    let mappings_len = COUNT_LEN
        + metadata
            .mappings
            .iter()
            .map(|m| symbol_len + COUNT_LEN + m.intervals.len() * interval_len)
            .sum::<usize>();
    cstrs_len(&metadata.symbols)
        + cstrs_len(&metadata.partial)
        + cstrs_len(&metadata.not_found)
        + mappings_len
}

fn symbol_interval_len(interval: &crate::SymbolInterval) -> usize {
    std::mem::size_of::<u64>() * 3
        + crate::layout::wire::str_len(&interval.stype_in_symbol)
        + crate::layout::wire::str_len(&interval.stype_out_symbol)
}

fn encode_symbol_intervals(
    writer: &mut impl Write,
    intervals: &[crate::SymbolInterval],
) -> crate::Result<()> {
    let write = |writer: &mut _, buf: &[u8]| {
        Write::write_all(writer, buf).map_err(|e| crate::Error::io(e, "writing symbol intervals"))
    };
    let mut buf = Vec::with_capacity(SYMBOLOGY_CHUNK_LEN);
    for interval in intervals {
        buf.extend_from_slice(&interval.start_ts.to_le_bytes());
        buf.extend_from_slice(&interval.end_ts.to_le_bytes());
        buf.extend_from_slice(&interval.instrument_id.to_le_bytes());
        crate::layout::wire::encode_str(&mut buf, "stype_in_symbol", &interval.stype_in_symbol)?;
        crate::layout::wire::encode_str(&mut buf, "stype_out_symbol", &interval.stype_out_symbol)?;
        if buf.len() >= SYMBOLOGY_CHUNK_LEN {
            write(writer, &buf)?;
            buf.clear();
        }
    }
    write(writer, &buf)
}

fn calc_length(
    lengths: &MetadataLengths,
    metadata: &crate::Metadata,
    layout_len: usize,
) -> (usize, usize) {
    let length_prefixes =
        std::mem::size_of::<u32>() * if lengths.has_symbol_intervals { 2 } else { 1 };
    let needed_len = crate::METADATA_FIXED_LEN
        + length_prefixes
        + layout_len
        + symbology_length(lengths, metadata);
    let rem = needed_len % 8;
    if !lengths.should_pad_to_8 || rem == 0 {
        (needed_len, 0)
    } else {
        let end_padding = 8 - rem;
        (needed_len + end_padding, end_padding)
    }
}

fn checked_length(
    lengths: &MetadataLengths,
    metadata: &crate::Metadata,
    layout_len: usize,
) -> crate::Result<(u32, usize)> {
    let (length, end_padding) = calc_length(lengths, metadata, layout_len);
    let length = u32::try_from(length).map_err(|_| {
        crate::Error::encode(format!(
            "DBN metadata of {length} bytes exceeds the maximum of {} bytes",
            u32::MAX
        ))
    })?;
    Ok((length, end_padding))
}

struct MetadataPlan {
    lengths: &'static MetadataLengths,
    symbol_cstr_len: u16,
    layout: Vec<u8>,
    length_after_prelude: u32,
    end_padding: usize,
}

impl MetadataPlan {
    fn new(metadata: &crate::Metadata) -> crate::Result<Self> {
        let lengths = metadata_lengths(metadata.version)?;
        check_symbology(lengths, metadata)?;
        let symbol_cstr_len = check_symbol_cstr_len(metadata)?;
        let layout = encode_layout(lengths, metadata, symbol_cstr_len)?;
        let (length, end_padding) = checked_length(lengths, metadata, layout.len())?;
        Ok(Self {
            lengths,
            symbol_cstr_len,
            layout,
            length_after_prelude: length,
            end_padding,
        })
    }
}

mod sync;
pub mod v4;
pub use sync::{Encoder, MetadataEncoder, RecordEncoder};

#[cfg(feature = "async")]
mod r#async;
#[cfg(feature = "async")]
pub use r#async::{
    Encoder as AsyncEncoder, MetadataEncoder as AsyncMetadataEncoder,
    RecordEncoder as AsyncRecordEncoder,
};
