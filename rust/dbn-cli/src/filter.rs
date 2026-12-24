use std::num::NonZeroU64;

use dbn::{
    decode::{DbnMetadata, DecodeRecordRef},
    v4::framing::is_framing_rtype,
    RType, RecordHeaderKind, RecordRef, Schema,
};

#[derive(Debug)]
pub struct SchemaFilter<D> {
    decoder: D,
    rtype: Option<RType>,
}

impl<D> SchemaFilter<D>
where
    D: DbnMetadata,
{
    pub fn new(mut decoder: D, schema: Option<Schema>) -> Self {
        let rtype = schema.map(|schema| match schema {
            // TBBO records have the MBP-1 rtype before DBN version 4
            Schema::Tbbo if decoder.metadata().version >= dbn::v4::DBN_VERSION => RType::Tbbo,
            _ => RType::from(schema),
        });
        if let Some(schema) = schema {
            decoder.metadata_mut().schema = Some(schema);
        }
        Self { decoder, rtype }
    }
}

impl<D> SchemaFilter<D> {
    pub fn new_no_metadata(decoder: D, schema: Option<Schema>) -> Self {
        Self {
            decoder,
            rtype: schema.map(RType::from),
        }
    }
}

impl<D: DbnMetadata> DbnMetadata for SchemaFilter<D> {
    fn metadata(&self) -> &dbn::Metadata {
        self.decoder.metadata()
    }

    fn metadata_mut(&mut self) -> &mut dbn::Metadata {
        self.decoder.metadata_mut()
    }
}

impl<D, H> DecodeRecordRef<H> for SchemaFilter<D>
where
    D: DecodeRecordRef<H>,
    H: RecordHeaderKind,
{
    fn decode_record_ref(&mut self) -> dbn::Result<Option<RecordRef<'_, H>>> {
        while let Some(record) = self.decoder.decode_record_ref()? {
            let header = record.header();
            if is_framing_rtype(header.raw_rtype())
                || self
                    .rtype
                    .is_none_or(|rtype| rtype as u16 == header.raw_rtype())
            {
                // Safe: casting reference to pointer so the pointer will always be valid.
                // Getting around borrow checker limitation.
                return Ok(Some(unsafe {
                    RecordRef::unchecked_from_header(record.header())
                }));
            }
        }
        Ok(None)
    }
}

#[derive(Debug)]
pub struct LimitFilter<D> {
    decoder: D,
    limit: Option<NonZeroU64>,
    record_count: u64,
}

impl<D> LimitFilter<D>
where
    D: DbnMetadata,
{
    pub fn new(mut decoder: D, limit: Option<NonZeroU64>) -> Self {
        if let Some(limit) = limit {
            let metadata_limit = &mut decoder.metadata_mut().limit;
            if let Some(metadata_limit) = metadata_limit {
                *metadata_limit = (*metadata_limit).min(limit);
            } else {
                *metadata_limit = Some(limit);
            }
        }
        Self::new_no_metadata(decoder, limit)
    }
}

impl<D> LimitFilter<D> {
    pub fn new_no_metadata(decoder: D, limit: Option<NonZeroU64>) -> Self {
        Self {
            decoder,
            limit,
            record_count: 0,
        }
    }
}

impl<D: DbnMetadata> DbnMetadata for LimitFilter<D> {
    fn metadata(&self) -> &dbn::Metadata {
        self.decoder.metadata()
    }

    fn metadata_mut(&mut self) -> &mut dbn::Metadata {
        self.decoder.metadata_mut()
    }
}

impl<D, H> DecodeRecordRef<H> for LimitFilter<D>
where
    D: DecodeRecordRef<H>,
    H: RecordHeaderKind,
{
    fn decode_record_ref(&mut self) -> dbn::Result<Option<RecordRef<'_, H>>> {
        if self
            .limit
            .is_some_and(|limit| self.record_count >= limit.get())
        {
            return Ok(None);
        }
        Ok(self.decoder.decode_record_ref()?.inspect(|record| {
            if !is_framing_rtype(record.header().raw_rtype()) {
                self.record_count += 1;
            }
        }))
    }
}
