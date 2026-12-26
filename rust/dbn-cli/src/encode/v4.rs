use std::{
    io::{self, Write},
    path::Path,
};

use anyhow::anyhow;
use dbn::{
    decode::{
        dbn::{fsm::DbnFsm, v4::Decoder, RecordDecoder},
        DbnMetadata, DecodeRecordRef,
    },
    encode::{
        arrow, csv, dbn as dbn_encode, json, parquet, DynWriter, NoSchemaBehavior, OutputEncoding,
        SchemaSplitter, Splitter, TimeSplitter,
    },
    v4::{
        self,
        framing::{is_framing_rtype, RecordGroupHeader, RecordGroupHeaderMsg},
    },
    Metadata, Schema, SymbolIndex, TsSymbolMap, VersionUpgradePolicy, UNDEF_TIMESTAMP,
};

use crate::{infer_encoding, output_from_args, Args, InferredEncoding, SplitBy};

type RawWriter = Box<dyn io::Write + Send>;
type Writer = DynWriter<'static, RawWriter>;

#[allow(
    clippy::large_enum_variant,
    reason = "a run builds few encoders, one per output file"
)]
enum Encoder {
    Dbn {
        encoder: dbn_encode::v4::Encoder<Writer>,
        end_ts: u64,
    },
    Csv(csv::v4::Encoder<Writer>),
    Json(json::v4::Encoder<Writer>),
    Parquet(parquet::v4::Encoder<RawWriter>),
    Arrow(arrow::v4::Encoder<RawWriter>),
}

pub struct FragDecoder<D> {
    decoder: D,
    metadata: Metadata,
}

pub fn decoder<R: io::Read>(
    reader: R,
    upgrade_policy: VersionUpgradePolicy,
) -> anyhow::Result<Decoder<R>> {
    let fsm = DbnFsm::builder()
        .header::<v4::RecordHeader>()
        .upgrade_policy(upgrade_policy)
        .skip_framing_records(false)
        .build()?;
    Ok(Decoder::with_fsm(reader, fsm)?)
}

pub fn frag_decoder<R: io::Read>(
    reader: R,
    args: &Args,
    ts_out: bool,
) -> anyhow::Result<RecordDecoder<R, v4::RecordHeader>> {
    let fsm = DbnFsm::builder()
        .header::<v4::RecordHeader>()
        .skip_metadata(true)
        .input_dbn_version(Some(args.input_version()))?
        .upgrade_policy(VersionUpgradePolicy::UpgradeToV4)
        .ts_out(ts_out)
        .build()?;
    Ok(RecordDecoder::with_fsm(reader, fsm))
}

pub fn encode_from_dbn<D>(args: &Args, mut decoder: D) -> anyhow::Result<()>
where
    D: DecodeRecordRef<v4::RecordHeader> + DbnMetadata,
{
    let writer = output_from_args(args)?;
    let inferred = infer_encoding(args)?;
    if args.should_output_metadata {
        return super::encode_metadata(args, inferred.encoding, writer, decoder.metadata());
    }
    let metadata = decoder.metadata().clone();
    let mut symbol_map = symbol_map(args, &metadata)?;
    let mut encoder = Encoder::new(writer, inferred, args, &metadata)?;
    while let Some(record) = decoder.decode_record_ref()? {
        if is_framing_rtype(record.header().rtype) {
            let group = record_group(&record)?;
            if let (Some(symbol_map), Some(group)) = (symbol_map.as_mut(), &group) {
                symbol_map.apply_record_group(&metadata, group)?;
            }
            encoder.encode_framing(record, group.as_ref())?;
        } else {
            encoder.encode(record, symbol_map.as_ref())?;
        }
    }
    encoder.finish()?;
    Ok(())
}

pub fn split_encode_from_dbn<D>(
    args: &Args,
    split_by: SplitBy,
    output_pattern: &str,
    decoder: D,
) -> anyhow::Result<()>
where
    D: DecodeRecordRef<v4::RecordHeader> + DbnMetadata,
{
    let inferred = infer_encoding(args)?;
    let build_encoder = |path: &str, metadata: Option<Metadata>| -> dbn::Result<_> {
        let writer = crate::output(Some(Path::new(path)), args.force).map_err(|e| {
            dbn::Error::io(io::Error::other(e), format!("opening output file {path}"))
        })?;
        Encoder::new(writer, inferred, args, &metadata.unwrap())
    };
    match split_by {
        SplitBy::Symbol => Err(anyhow!(
            "Splitting DBN version 4 by symbol isn't supported yet"
        )),
        SplitBy::Schema => split_encode_impl(
            args,
            decoder,
            SchemaSplitter::new(
                |schema: Schema, metadata| {
                    build_encoder(
                        &output_pattern.replace("{schema}", schema.as_str()),
                        metadata,
                    )
                },
                NoSchemaBehavior::Skip,
            ),
        ),
        SplitBy::Day | SplitBy::Week | SplitBy::Month | SplitBy::Year => split_encode_impl(
            args,
            decoder,
            TimeSplitter::new(
                |date: time::Date, metadata| {
                    build_encoder(
                        &output_pattern.replace("{date}", &date.to_string()),
                        metadata,
                    )
                },
                split_by.duration().unwrap(),
            ),
        ),
    }
}

impl Encoder {
    fn new(
        writer: RawWriter,
        inferred: InferredEncoding,
        args: &Args,
        metadata: &Metadata,
    ) -> dbn::Result<Self> {
        if inferred.is_fragment {
            return Err(dbn::Error::encode(
                "DBN version 4 fragment output isn't supported yet",
            ));
        }
        let compression = inferred.compression;
        match inferred.encoding {
            OutputEncoding::Dbn => Ok(Self::Dbn {
                encoder: dbn_encode::v4::Encoder::new(
                    DynWriter::new(writer, compression)?,
                    metadata,
                )?,
                end_ts: metadata.end.map_or(UNDEF_TIMESTAMP, |end| end.get()),
            }),
            OutputEncoding::Csv => {
                csv::v4::Encoder::builder(DynWriter::new(writer, compression)?, metadata)
                    .delimiter(inferred.delimiter)
                    .write_header(args.write_header)
                    .use_pretty_px(args.pretty_px())
                    .use_pretty_ts(args.pretty_ts())
                    .with_symbol(args.map_symbols)
                    .build()
                    .map(Self::Csv)
            }
            OutputEncoding::Json => json::v4::Encoder::new(
                DynWriter::new(writer, compression)?,
                metadata,
                args.should_pretty_print,
                args.pretty_px(),
                args.pretty_ts(),
            )
            .map(Self::Json),
            OutputEncoding::Parquet => parquet::v4::Encoder::builder(writer, metadata)
                .pretty_px(args.pretty_px())
                .with_symbol(args.map_symbols)
                .compression(compression)
                .build()
                .map(Self::Parquet),
            OutputEncoding::Arrow => arrow::v4::Encoder::builder(writer, metadata)
                .pretty_px(args.pretty_px())
                .with_symbol(args.map_symbols)
                .compression(compression)
                .build()
                .map(Self::Arrow),
            encoding => Err(dbn::Error::encode(format!(
                "{encoding:?} output doesn't support DBN version 4"
            ))),
        }
    }

    fn encode(
        &mut self,
        record: v4::RecordRef,
        symbol_map: Option<&TsSymbolMap>,
    ) -> dbn::Result<()> {
        match (self, symbol_map) {
            (Self::Dbn { encoder, .. }, _) => encoder.encode_ref(record),
            (Self::Csv(encoder), Some(symbol_map)) => encoder
                .encode_ref_with_sym(record, symbol_map.get_for_rec(&record).map(String::as_str)),
            (Self::Csv(encoder), None) => encoder.encode_record_ref(record),
            (Self::Json(encoder), Some(symbol_map)) => encoder
                .encode_ref_with_sym(record, symbol_map.get_for_rec(&record).map(String::as_str)),
            (Self::Json(encoder), None) => encoder.encode_record_ref(record),
            (Self::Parquet(encoder), Some(symbol_map)) => encoder
                .encode_ref_with_sym(record, symbol_map.get_for_rec(&record).map(String::as_str)),
            (Self::Parquet(encoder), None) => encoder.encode_record_ref(record),
            (Self::Arrow(encoder), Some(symbol_map)) => encoder
                .encode_ref_with_sym(record, symbol_map.get_for_rec(&record).map(String::as_str)),
            (Self::Arrow(encoder), None) => encoder.encode_record_ref(record),
        }
    }

    /// Passes `record` through to DBN output, skipping record groups that start after
    /// the output ends.
    fn encode_framing(
        &mut self,
        record: v4::RecordRef,
        group: Option<&RecordGroupHeader>,
    ) -> dbn::Result<()> {
        let Self::Dbn { encoder, end_ts } = self else {
            return Ok(());
        };
        if group.is_some_and(|group| group.msg.start_ts >= *end_ts) {
            return Ok(());
        }
        encoder
            .get_mut()
            .write_all(record.as_ref())
            .map_err(|e| dbn::Error::io(e, "passing through framing record"))
    }

    fn finish(self) -> dbn::Result<()> {
        match self {
            Self::Dbn { mut encoder, .. } => encoder.get_mut().finish(),
            Self::Csv(encoder) => encoder.into_inner()?.finish(),
            Self::Json(mut encoder) => {
                encoder.flush()?;
                encoder.get_mut().finish()
            }
            Self::Parquet(mut encoder) => encoder.close(),
            Self::Arrow(mut encoder) => encoder.close(),
        }
    }
}

impl<D> FragDecoder<D> {
    pub fn new(decoder: D, ts_out: bool) -> Self {
        let mut metadata = super::dummy_metadata();
        metadata.ts_out = ts_out;
        metadata.upgrade(VersionUpgradePolicy::UpgradeToV4);
        Self { decoder, metadata }
    }
}

impl<D> DbnMetadata for FragDecoder<D> {
    fn metadata(&self) -> &Metadata {
        &self.metadata
    }

    fn metadata_mut(&mut self) -> &mut Metadata {
        &mut self.metadata
    }
}

impl<D> DecodeRecordRef<v4::RecordHeader> for FragDecoder<D>
where
    D: DecodeRecordRef<v4::RecordHeader>,
{
    fn decode_record_ref(&mut self) -> dbn::Result<Option<v4::RecordRef<'_>>> {
        self.decoder.decode_record_ref()
    }
}

fn split_encode_impl<D, S>(args: &Args, mut decoder: D, mut splitter: S) -> anyhow::Result<()>
where
    D: DecodeRecordRef<v4::RecordHeader> + DbnMetadata,
    S: Splitter<Encoder>,
{
    let mut metadata = decoder.metadata().clone();
    let mut symbol_map = symbol_map(args, &metadata)?;
    while let Some(record) = decoder.decode_record_ref()? {
        if !is_framing_rtype(record.header().rtype) {
            if let Some(encoder) = splitter.sub_encoder(Some(&metadata), &record)? {
                encoder.encode(record, symbol_map.as_ref())?;
            }
            continue;
        }
        let group = record_group(&record)?;
        for encoder in splitter.sub_encoders() {
            encoder.encode_framing(record, group.as_ref())?;
        }
        let Some(group) = group else {
            continue;
        };
        if let Some(symbol_map) = symbol_map.as_mut() {
            symbol_map.apply_record_group(&metadata, &group)?;
        }
        // Outputs created later start with the symbology as of this group
        metadata
            .intervals
            .retain(|interval| interval.end_ts > group.msg.start_ts);
        metadata.intervals.extend(group.intervals()?);
    }
    splitter.into_sub_encoders().try_for_each(Encoder::finish)?;
    Ok(())
}

fn symbol_map(args: &Args, metadata: &Metadata) -> dbn::Result<Option<TsSymbolMap>> {
    args.map_symbols
        .then(|| TsSymbolMap::from_metadata(metadata))
        .transpose()
}

fn record_group<'a>(record: &'a v4::RecordRef) -> dbn::Result<Option<RecordGroupHeader<'a>>> {
    (record.header().rtype == RecordGroupHeaderMsg::RTYPE)
        .then(|| RecordGroupHeader::parse(record.as_ref()))
        .transpose()
}
