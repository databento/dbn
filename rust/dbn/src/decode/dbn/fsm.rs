//! State machine for sans-I/O decoding of DBN for use in higher-level
//! sync and async decoders.

use std::{
    marker::PhantomData,
    mem::{size_of, size_of_val, transmute, MaybeUninit},
    num::NonZeroU64,
    ops::RangeInclusive,
    str::Utf8Error,
    sync::Arc,
};

use super::aligned_buffer::AlignedBuffer;

use crate::{
    decode::{
        dbn::{decode_iso8601, DBN_PREFIX, DBN_PREFIX_LEN},
        FromLittleEndianSlice,
    },
    layout::{
        wire::{str_len, ByteReader},
        LayoutIndex, Upgrader,
    },
    metadata::MetadataLengths,
    record::RecordHeaderKind,
    v1, v2, v3, v4, DbnVersion, Error, MappingInterval, Metadata, Record, RecordMut, RecordRef,
    Result, SType, Schema, SymbolInterval, SymbolMapping, VersionUpgradePolicy, WithTsOut,
    DBN_VERSION, MAX_RECORD_LEN, METADATA_FIXED_LEN, NULL_SCHEMA, NULL_STYPE, UNDEF_TIMESTAMP,
};

/// State machine for decoding DBN with bring your own I/O.
///
/// `H` is the record header the state machine decodes, and it determines which DBN
/// versions the state machine accepts. The default, [`v3::RecordHeader`], decodes data
/// from versions 1 to 3, and [`v4::RecordHeader`] decodes version 4 data only.
pub struct DbnFsm<H: DecodeHeader = v3::RecordHeader> {
    input_dbn_version: Option<DbnVersion>,
    upgrade_policy: VersionUpgradePolicy,
    needs_upgrade: bool,
    schema: Option<Schema>,
    ts_out: bool,
    skip_framing_records: bool,
    state: State,
    buffer: AlignedBuffer,
    compat_buffer: AlignedBuffer,
    upgrader: Option<Upgrader>,
    layout_index: Option<Arc<LayoutIndex>>,
    batch: RecordBatch,
    _header: PhantomData<H>,
}

impl<H: DecodeHeader> std::fmt::Debug for DbnFsm<H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let dbg_data_len = self.buffer.available_data().min(MAX_RECORD_LEN);
        f.debug_struct("DbnFsm")
            .field("input_dbn_version", &self.input_dbn_version)
            .field("upgrade_policy", &self.upgrade_policy)
            .field("needs_upgrade", &self.needs_upgrade)
            .field("schema", &self.schema)
            .field("ts_out", &self.ts_out)
            .field("skip_framing_records", &self.skip_framing_records)
            .field("state", &self.state)
            .field("buffer_data", &&self.buffer.data()[..dbg_data_len])
            .field("buffer_available_data", &self.buffer.available_data())
            .field("buffer_available_space", &self.buffer.available_space())
            .field("buffer_capacity", &self.buffer.capacity())
            .field("compat_buffer_capacity", &self.compat_buffer.capacity())
            .field("batch", &self.batch)
            .field("layout_index", &self.layout_index().is_some())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Prelude,
    Metadata {
        length: u32,
    },
    Record,
    /// Advance internal buffer state after `process()` decoded one record.
    /// Gets around mutability requirements.
    ConsumeOne {
        /// Bytes read from `buffer`.
        read: usize,
        /// Bytes read from `compat_buffer`.
        compat: usize,
    },
    /// Advance internal buffer state after a batch call decoded its records.
    ConsumeBatch {
        /// Bytes read from `buffer`.
        read: usize,
        /// Bytes read from and written to `compat_buffer`.
        compat: usize,
        /// `compat_buffer` capacity should be expanded
        expand_compat: bool,
    },
}
/// The decoding result from a call to [`DbnFsm::process()`], [`DbnFsm::process_all()`],
/// and [`DbnFsm::process_many()`].
#[derive(Debug)]
#[must_use = "this `ProcessResult` may be an `Err` variant, which should be handled"]
// `Metadata` is large (it carries the optional `SchemaDef`), but it's produced at most
// once per stream, so the size difference isn't worth boxing on the decode path.
#[allow(clippy::large_enum_variant)]
pub enum ProcessResult<R> {
    /// More data should be read into `space()`.
    ReadMore(usize),
    /// Decoded the metadata header.
    Metadata(Metadata),
    /// Decoded a record in the case of [`DbnFsm::process()`], which can be accessed
    /// through [`DbnFsm::last_record()`]. Decoded one or more records in the case of
    /// [`DbnFsm::process_all()`] or [`DbnFsm::process_many()`].
    Record(R),
    /// Failed to decode.
    Err(Error),
}

impl<R> ProcessResult<R> {
    /// Maps a [`Record`](Self::Record) payload, passing the other variants through.
    fn map<U>(self, f: impl FnOnce(R) -> U) -> ProcessResult<U> {
        match self {
            Self::Record(rec) => ProcessResult::Record(f(rec)),
            Self::ReadMore(nbytes) => ProcessResult::ReadMore(nbytes),
            Self::Metadata(metadata) => ProcessResult::Metadata(metadata),
            Self::Err(err) => ProcessResult::Err(err),
        }
    }
}

/// Helper for configuring the state machine.
pub struct DbnFsmBuilder<H: DecodeHeader = v3::RecordHeader> {
    input_dbn_version: Option<DbnVersion>,
    upgrade_policy: Option<VersionUpgradePolicy>,
    ts_out: bool,
    skip_metadata: bool,
    skip_framing_records: bool,
    buffer_size: usize,
    compat_size: Option<usize>,
    layout_index: Option<Arc<LayoutIndex>>,
    _header: PhantomData<H>,
}

/// A record header that can be decoded.
pub trait DecodeHeader: RecordHeaderKind {
    /// The default upgrade policy.
    const DEFAULT_UPGRADE_POLICY: VersionUpgradePolicy;

    /// The DBN versions that can be decoded into records with this header.
    const INPUT_DBN_VERSIONS: RangeInclusive<u8>;

    /// Whether an upgrade is required.
    fn needs_upgrade(
        upgrade_policy: VersionUpgradePolicy,
        input_dbn_version: Option<DbnVersion>,
    ) -> bool;

    /// Upgrades the record in `read_buffer` using `compat_buffer`.
    ///
    /// # Safety
    /// `read_buffer` must start with a complete, valid DBN record.
    #[doc(hidden)]
    unsafe fn upgrade<'a>(
        input_dbn_version: &mut Option<DbnVersion>,
        upgrade_policy: VersionUpgradePolicy,
        upgrader: Option<&Upgrader>,
        ts_out: bool,
        read_buffer: &'a [u8],
        compat_buffer: &'a mut [u8],
    ) -> Result<(&'a mut [u8], Option<RecordRef<'a, Self>>)>;
}

/// The most records `process_batch()` decodes at once.
const BATCH_LEN: usize = 16;

impl DbnFsm {
    /// The default internal buffer size: 64 KiB.
    pub const DEFAULT_BUF_SIZE: usize = 64 * (1 << 10);

    /// Creates a new decoder with the specified buffer sizes. Assumes the
    /// data being decoded is packed.
    pub fn new(buffer_size: usize, compat_size: usize) -> Self {
        let upgrade_policy = VersionUpgradePolicy::default();
        Self {
            input_dbn_version: None,
            upgrade_policy,
            needs_upgrade: Self::compute_needs_upgrade(upgrade_policy, None),
            schema: None,
            ts_out: false,
            skip_framing_records: true,
            state: State::default(),
            buffer: AlignedBuffer::with_capacity(buffer_size),
            compat_buffer: AlignedBuffer::with_capacity(compat_size),
            upgrader: None,
            layout_index: None,
            batch: RecordBatch::default(),
            _header: PhantomData,
        }
    }

    fn compute_needs_upgrade(
        upgrade_policy: VersionUpgradePolicy,
        input_dbn_version: Option<DbnVersion>,
    ) -> bool {
        match (upgrade_policy, input_dbn_version) {
            (VersionUpgradePolicy::AsIs, _) => false,
            (_, Some(DbnVersion(v))) => upgrade_policy.is_upgrade_situation(v),
            (_, None) => true,
        }
    }

    /// Returns a new builder for configuring a state machine.
    pub fn builder() -> DbnFsmBuilder {
        DbnFsmBuilder::default()
    }
}

impl<H: DecodeHeader> DbnFsm<H> {
    const U32_SIZE: usize = size_of::<u32>();

    /// Reads available records into `rec_ptrs` as record header pointers until the
    /// internal buffer is exhausted or the slice is filled. Returns the number of records
    /// decoded.
    ///
    /// The decoded records carry no lifetime, which makes this method suitable for FFI
    /// The pointers are valid until the next call that modifies the internal buffers.
    ///
    /// # Errors
    /// This function returns an error if it encounters invalid metadata or an invalid
    /// record. Records decoded before an invalid record are returned first, and the
    /// error is returned by the following call.
    pub fn process_many_raw(
        &mut self,
        rec_ptrs: &mut [MaybeUninit<*const H>],
    ) -> ProcessResult<usize> {
        self.process_multiple(rec_ptrs)
    }

    /// Returns the input DBN version.
    pub fn input_dbn_version(&self) -> Option<u8> {
        self.input_dbn_version.map(|v| v.0)
    }

    /// Sets the DBN version to expect when decoding.
    ///
    /// # Errors
    /// This function will return an error if the `version` isn't one `H` can decode
    /// or the `version` and `upgrade_policy` are incompatible.
    pub fn set_input_dbn_version(&mut self, version: u8) -> Result<()> {
        let version = DbnVersion::for_header::<H>(version, self.upgrade_policy)?;
        self.input_dbn_version = Some(version);
        self.needs_upgrade = H::needs_upgrade(self.upgrade_policy, Some(version));
        self.update_upgrader();
        Ok(())
    }

    /// Returns `true` if input has the send timestamp `ts_out` appended to each record.
    pub fn ts_out(&self) -> bool {
        self.ts_out
    }

    /// Sets whether each record is expected to have `ts_out` appended.
    pub fn set_ts_out(&mut self, ts_out: bool) {
        self.ts_out = ts_out;
        self.update_upgrader();
    }

    /// Returns the current DBN version upgrade policy.
    pub fn upgrade_policy(&self) -> VersionUpgradePolicy {
        self.upgrade_policy
    }

    /// Sets the DBN version upgrade policy.
    ///
    /// # Errors
    /// This function will return an error if the `version` and `upgrade_policy` are
    /// incompatible.
    pub fn set_upgrade_policy(&mut self, upgrade_policy: VersionUpgradePolicy) -> Result<()> {
        if let Some(DbnVersion(version)) = self.input_dbn_version {
            DbnVersion::for_header::<H>(version, upgrade_policy)?;
        } else {
            DbnVersion::validate_policy::<H>(upgrade_policy)?;
        }
        self.upgrade_policy = upgrade_policy;
        self.needs_upgrade = H::needs_upgrade(upgrade_policy, self.input_dbn_version);
        self.update_upgrader();
        Ok(())
    }

    /// Returns the index for resolving DBN version 4 records.
    ///
    /// While the state machine upgrades records to version 4, this is the index over
    /// the upgrade layout. Otherwise it's the index from whichever came last of the
    /// decoded metadata and [`set_layout_index()`](Self::set_layout_index). `None`
    /// before either and for DBN versions 1-3.
    #[inline]
    pub fn layout_index(&self) -> Option<&Arc<LayoutIndex>> {
        self.upgrader
            .as_ref()
            .map(Upgrader::layout_index)
            .or(self.layout_index.as_ref())
    }

    /// Sets the index for resolving DBN version 4 records, for streams without
    /// metadata. Decoding version 4 metadata replaces it and [`reset()`](Self::reset)
    /// clears it. See [`layout_index()`](Self::layout_index) for when it applies.
    pub fn set_layout_index(&mut self, layout_index: Arc<LayoutIndex>) {
        self.layout_index = Some(layout_index);
    }

    fn update_upgrader(&mut self) {
        self.upgrader = v4_upgrader_for(
            self.upgrade_policy,
            self.input_dbn_version,
            self.schema,
            self.ts_out,
        );
    }

    /// Sets whether to skip DBN version 4 framing records, such as record group headers,
    /// instead of returning them as records. Defaults to `true`.
    pub fn set_skip_framing_records(&mut self, skip_framing_records: bool) {
        self.skip_framing_records = skip_framing_records;
    }

    pub(crate) fn last_framing_record(&self) -> Option<RecordRef<'_, H>> {
        self.last_record()
            .filter(|rec| is_framing::<H>(self.input_dbn_version, rec.as_ref()))
    }

    /// Returns an immutable reference to the most recently decoded record, or `None`.
    #[inline(always)]
    pub fn last_record(&self) -> Option<RecordRef<'_, H>> {
        match self.state {
            State::Prelude | State::Metadata { .. } | State::Record => None,
            // A batch leaves its compat fill to `consume`, so the upgraded records
            // aren't readable yet
            State::ConsumeBatch { compat, .. } if compat > 0 => None,
            State::ConsumeOne { compat, .. } if compat > 0 => {
                // SAFETY: previously validated as record
                Some(unsafe { RecordRef::new(self.compat_buffer.data()) })
            }
            // SAFETY: previously validated as record
            State::ConsumeOne { .. } => Some(unsafe { RecordRef::new(self.buffer.data()) }),
            // SAFETY: previously validated as record
            State::ConsumeBatch { .. } => {
                Some(unsafe { RecordRef::new(&self.buffer.data()[self.batch.current..]) })
            }
        }
    }

    /// Returns a mutable reference to the most recently decoded record, or `None`.
    pub fn last_record_mut(&mut self) -> Option<crate::RecordRefMut<'_, H>> {
        match self.state {
            State::Prelude | State::Metadata { .. } | State::Record => None,
            State::ConsumeBatch { compat, .. } if compat > 0 => None,
            State::ConsumeOne { compat, .. } if compat > 0 => {
                // SAFETY: previously validated as record
                Some(unsafe { crate::RecordRefMut::new(self.compat_buffer.data_mut()) })
            }
            // SAFETY: previously validated as record
            State::ConsumeOne { .. } => {
                Some(unsafe { crate::RecordRefMut::new(self.buffer.data_mut()) })
            }
            State::ConsumeBatch { .. } => {
                let offset = self.batch.current;
                // SAFETY: previously validated as record
                Some(unsafe { crate::RecordRefMut::new(&mut self.buffer.data_mut()[offset..]) })
            }
        }
    }

    /// Returns the unprocessed data in the buffer.
    pub fn data(&self) -> &[u8] {
        match self.state {
            State::ConsumeOne { read, .. } | State::ConsumeBatch { read, .. } => {
                &self.buffer.data()[read..]
            }
            _ => self.buffer.data(),
        }
    }

    /// Returns the mutable slice to all writable space in the buffer.
    ///
    /// Ends access to the most recently decoded record or batch:
    /// [`last_record()`](Self::last_record) and
    /// [`next_buffered_record()`](Self::next_buffered_record) return `None` until the
    /// next process call. Records the caller hasn't taken from a batch stay buffered.
    ///
    /// May move the unconsumed tail to offset 0 to guarantee that the
    /// returned slice is at least [`MAX_RECORD_LEN`] bytes long (when the
    /// buffer is that large). Grows the buffer when the pending record doesn't fit
    /// or the buffer is full of undecoded records. The returned slice is never empty.
    #[inline]
    pub fn space(&mut self) -> &mut [u8] {
        self.consume();
        // A framing record's trailer can exceed the buffer's capacity
        let shortfall = if matches!(self.state, State::Record) {
            Self::record_shortfall(&self.buffer, self.input_dbn_version)
        } else {
            0
        };
        self.buffer.shift_for_space(MAX_RECORD_LEN);
        self.reserve(shortfall.max(1));
        self.buffer.space()
    }

    /// Should be called after writing to [`space()`](Self::space) to
    /// indicate how many bytes were written.
    pub fn fill(&mut self, nbytes: usize) {
        self.buffer.fill(nbytes);
    }

    /// Copies the given `bytes` to the internal buffer.
    ///
    /// Ends access to the most recently decoded record or batch, like
    /// [`space()`](Self::space).
    pub fn write_all(&mut self, bytes: &[u8]) {
        self.consume();
        self.reserve(bytes.len());
        self.buffer.space()[..bytes.len()].copy_from_slice(bytes);
        self.fill(bytes.len());
    }

    fn reserve(&mut self, needed: usize) {
        self.buffer.shift_for_space(needed);
        if self.buffer.available_space() < needed {
            let new_size = (self.buffer.capacity() * 2).max(self.buffer.available_data() + needed);
            self.buffer.grow(new_size);
        }
    }

    /// Ensure the compatibility buffer has at least `size` bytes.
    pub fn grow_compat(&mut self, size: usize) {
        self.compat_buffer.grow(size);
    }

    /// Returns `true` if DBN metadata has been decoded or it was skipped.
    pub fn has_decoded_metadata(&self) -> bool {
        matches!(
            self.state,
            State::Record | State::ConsumeOne { .. } | State::ConsumeBatch { .. }
        )
    }

    /// Resets the state machine to expect DBN metadata.
    ///
    /// If decoding streams with no metadata, it's not necessary to reset the state.
    pub fn reset(&mut self) {
        self.batch.clear();
        self.state = State::Prelude;
        self.buffer.reset();
        self.compat_buffer.reset();
        self.upgrader = None;
        self.layout_index = None;
        self.input_dbn_version = None;
        self.schema = None;
        self.needs_upgrade = H::needs_upgrade(self.upgrade_policy, None);
    }

    /// Resets buffered record state after seeking while preserving decoder
    /// configuration.
    pub(crate) fn reset_for_seek(&mut self) {
        self.batch.clear();
        self.state = State::Record;
        self.buffer.reset();
        self.compat_buffer.reset();
    }

    /// Skips ahead `nbytes`. Returns the actual number of bytes skipped.
    ///
    /// Writable space is not reclaimed until the next call to
    /// [`space()`](Self::space).
    pub fn skip(&mut self, nbytes: usize) -> usize {
        self.consume();
        self.buffer.consume(nbytes)
    }

    /// Process some data if available. This method should be called repeatedly until
    /// [`ProcessResult::ReadMore`] is returned.
    ///
    /// # Errors
    /// This function returns an error if it encounters invalid metadata or an invalid
    /// record.
    pub fn process(&mut self) -> ProcessResult<()> {
        loop {
            if let Some(res) = self.advance_to_record() {
                return res;
            }
            self.consume_framing_records();
            let available_data = self.buffer.available_data();
            if available_data < input_header_len::<H>(self.input_dbn_version) {
                return ProcessResult::ReadMore(Self::record_shortfall(
                    &self.buffer,
                    self.input_dbn_version,
                ));
            }
            let length = match input_frame_len::<H>(self.input_dbn_version, self.buffer.data()) {
                Ok(length) => length,
                Err(err) => return ProcessResult::Err(err),
            };
            if length > available_data {
                return ProcessResult::ReadMore(Self::record_shortfall(
                    &self.buffer,
                    self.input_dbn_version,
                ));
            }
            if !self.needs_upgrade {
                self.state = State::ConsumeOne {
                    read: length,
                    compat: 0,
                };
                return ProcessResult::Record(());
            }
            let prev_compat_cap = self.compat_buffer.available_space();
            let upgraded = unsafe {
                H::upgrade(
                    &mut self.input_dbn_version,
                    self.upgrade_policy,
                    self.upgrader.as_ref(),
                    self.ts_out,
                    self.buffer.data(),
                    self.compat_buffer.space(),
                )
            };
            let (rem_compat_buffer, rec) = match upgraded {
                Ok(upgraded) => upgraded,
                Err(err) => return ProcessResult::Err(err),
            };
            if rec.is_none() {
                self.double_compat_buffer();
                continue;
            };
            let compat_bytes = prev_compat_cap - rem_compat_buffer.len();
            self.compat_buffer.fill(compat_bytes);
            self.state = State::ConsumeOne {
                read: length,
                compat: compat_bytes,
            };
            return ProcessResult::Record(());
        }
    }

    /// Advances through the states preceding a record. Returns `Some` with the result
    /// the caller should return, or `None` once in [`State::Record`].
    fn advance_to_record<R>(&mut self) -> Option<ProcessResult<R>> {
        loop {
            let available_data = self.buffer.available_data();
            match self.state {
                State::Record => return None,
                State::Prelude if available_data < crate::METADATA_PRELUDE_LEN => {
                    return Some(ProcessResult::ReadMore(
                        crate::METADATA_PRELUDE_LEN - available_data,
                    ));
                }
                State::Prelude => {
                    if let Err(err) = self.decode_prelude() {
                        return Some(ProcessResult::Err(err));
                    }
                }
                State::Metadata { length } if available_data < length as usize => {
                    return Some(ProcessResult::ReadMore(length as usize - available_data));
                }
                State::Metadata { length } => {
                    return Some(match self.decode_metadata(length) {
                        Ok(metadata) => ProcessResult::Metadata(metadata),
                        Err(err) => ProcessResult::Err(err),
                    });
                }
                State::ConsumeOne { .. } | State::ConsumeBatch { .. } => self.consume(),
            }
        }
    }

    /// Bytes still needed to buffer the next complete record.
    fn record_shortfall(buffer: &AlignedBuffer, input_dbn_version: Option<DbnVersion>) -> usize {
        let header_len = input_header_len::<H>(input_dbn_version);
        let available_data = buffer.available_data();
        if available_data < header_len {
            header_len - available_data
        } else {
            input_frame_len::<H>(input_dbn_version, buffer.data())
                .map_or(header_len, |length| length.saturating_sub(available_data))
        }
    }

    /// Consumes the complete framing records at the front of the buffer when skipping
    /// them.
    fn consume_framing_records(&mut self) {
        if !self.skip_framing_records {
            return;
        }
        let header_len = input_header_len::<H>(self.input_dbn_version);
        while self.buffer.available_data() >= header_len
            && is_framing::<H>(self.input_dbn_version, self.buffer.data())
        {
            match input_frame_len::<H>(self.input_dbn_version, self.buffer.data()) {
                Ok(length) if length <= self.buffer.available_data() => {
                    self.buffer.consume(length);
                }
                // Incomplete or invalid, which the caller reports
                _ => return,
            }
        }
    }

    fn double_compat_buffer(&mut self) {
        self.compat_buffer
            .grow(MAX_RECORD_LEN.max(self.compat_buffer.capacity() * 2));
    }

    /// Reads all available records into the given `rec_refs` vec or until the optional
    /// `limit` is reached, returning the number of records read.
    ///
    /// This method can be used for batch processing of records that's not possible
    /// with repeated calls to `process` due to mutable lifetimes.
    ///
    /// # Errors
    /// This function returns an error if it encounters invalid metadata or an invalid
    /// record. Records decoded before an invalid record are returned first, and the
    /// error is returned by the following call.
    pub fn process_all<'a>(
        &'a mut self,
        rec_refs: &mut Vec<RecordRef<'a, H>>,
        limit: Option<NonZeroU64>,
    ) -> ProcessResult<u64> {
        self.process_multiple(VecRecRefBuf {
            recs: rec_refs,
            limit,
        })
    }

    /// Reads available records into the given `rec_refs` slice until the internal
    /// buffer is exhausted or the slice is filled. Returns a mutable slice to the records that
    /// have been decoded, or `ReadMore` when no complete record is buffered.
    ///
    /// This method can be used for batch processing of records that's not possible
    /// with repeated calls to `process` due to mutable lifetimes. Unlike `process_all()`
    /// it can populate `rec_refs` on the stack.
    ///
    /// # Errors
    /// This function returns an error if it encounters invalid metadata or an invalid
    /// record. Records decoded before an invalid record are returned first, and the
    /// error is returned by the following call.
    pub fn process_many<'a>(
        &'a mut self,
        rec_refs: &'a mut [Option<RecordRef<'a, H>>],
    ) -> ProcessResult<&'a mut [RecordRef<'a, H>]> {
        self.process_multiple(rec_refs)
    }

    /// Decodes a batch of records, returning how many became
    /// available through [`next_buffered_record()`](Self::next_buffered_record).
    ///
    /// This amortizes the per-record state transitions over the batch. Unlike
    /// [`process_many()`](Self::process_many) the records are held by the state machine
    /// so a caller can own the loop without naming their lifetimes.
    ///
    /// # Errors
    /// This function returns an error if it encounters invalid metadata or an invalid
    /// record. Records decoded before an invalid record are returned first, and the
    /// error is returned by the following call.
    pub fn process_batch(&mut self) -> ProcessResult<usize> {
        if self.needs_upgrade {
            // An upgraded record lives in `compat_buffer`, which a `buffer` offset
            // can't name, so fall back to decoding it one at a time
            return self.process().map(|()| {
                self.batch = RecordBatch::new([0; BATCH_LEN], 1);
                1
            });
        }
        self.process_multiple(BatchRecRefBuf::default())
            .map(|batch| {
                let count = batch.len;
                self.batch = batch;
                count
            })
    }

    /// Returns `true` if [`next_buffered_record()`](Self::next_buffered_record) will
    /// return a record.
    ///
    /// Checking this instead of matching on the record itself keeps the borrow of
    /// `self` out of the condition, so a caller can refill the buffer the same loop.
    #[inline]
    pub fn has_buffered_record(&self) -> bool {
        self.batch.has_next()
    }

    /// Returns the next record decoded by
    /// [`process_batch()`](Self::process_batch), or `None` once the batch is drained.
    #[inline]
    pub fn next_buffered_record(&mut self) -> Option<RecordRef<'_, H>> {
        if !self.batch.advance() {
            return None;
        }
        self.last_record()
    }

    fn process_multiple<'a, B>(&'a mut self, mut rec_ref_buf: B) -> ProcessResult<B::Return>
    where
        B: RecRefBuf<'a, H>,
    {
        if let Some(res) = self.advance_to_record() {
            return res;
        }
        self.consume_framing_records();
        // Guarantee room for the first record, so the batch never comes up empty for
        // lack of compat space. `expand_compat` covers the later ones
        debug_assert!(self.compat_buffer.is_empty());
        if self.needs_upgrade && self.compat_buffer.available_space() < MAX_RECORD_LEN {
            // `consume` leaves the compat buffer empty, so one doubling is always
            // sufficient
            self.double_compat_buffer();
        }
        let available_data = self.buffer.available_data();
        let mut record_count = 0;
        let mut read_bytes = 0;
        let mut compat_bytes = 0;
        let mut remaining_compat = self.compat_buffer.space();
        let mut expand_compat = false;
        let header_len = input_header_len::<H>(self.input_dbn_version);
        while rec_ref_buf.has_capacity(record_count) && read_bytes + header_len <= available_data {
            let remaining_data = &self.buffer.data()[read_bytes..];

            let length = match input_frame_len::<H>(self.input_dbn_version, remaining_data) {
                Ok(length) => length,
                // Deliver what's already decoded; the next call repeats the error
                Err(_) if record_count > 0 => break,
                Err(err) => return ProcessResult::Err(err),
            };
            if length > remaining_data.len() {
                break;
            }
            // Records already in the batch borrow `buffer`
            if self.skip_framing_records && is_framing::<H>(self.input_dbn_version, remaining_data)
            {
                break;
            }
            if !self.needs_upgrade {
                // SAFETY: previously validated as record
                let rec = unsafe { RecordRef::new(remaining_data) };
                rec_ref_buf.push(record_count, read_bytes, rec);
                record_count += 1;
                read_bytes += length;
                continue;
            }
            let prev_compat_cap = remaining_compat.len();
            let upgraded = unsafe {
                H::upgrade(
                    &mut self.input_dbn_version,
                    self.upgrade_policy,
                    self.upgrader.as_ref(),
                    self.ts_out,
                    remaining_data,
                    remaining_compat,
                )
            };
            let (new_rem_compat, rec) = match upgraded {
                Ok(upgraded) => upgraded,
                // Deliver what's already decoded; the next call repeats the error
                Err(_) if record_count > 0 => break,
                Err(err) => return ProcessResult::Err(err),
            };
            let Some(rec) = rec else {
                // Insufficient remaining compat space. Growing reallocates and would
                // dangle the records already decoded, so `consume` does it
                expand_compat = true;
                break;
            };
            rec_ref_buf.push(record_count, read_bytes, rec);
            record_count += 1;
            read_bytes += length;
            // Update compat buffer with split borrow
            remaining_compat = new_rem_compat;
            compat_bytes += prev_compat_cap - remaining_compat.len();
        }
        if record_count == 0 && rec_ref_buf.has_capacity(0) {
            debug_assert!(!expand_compat);
            return ProcessResult::ReadMore(Self::record_shortfall(
                &self.buffer,
                self.input_dbn_version,
            ));
        }
        self.state = State::ConsumeBatch {
            read: read_bytes,
            compat: compat_bytes,
            expand_compat,
        };
        ProcessResult::Record(rec_ref_buf.finalize(record_count))
    }

    /// Advances the buffers past the data decoded by the previous call. No-op otherwise.
    fn consume(&mut self) {
        let (read, compat, expand_compat) = match self.state {
            State::ConsumeOne { read, compat } => (read, compat, false),
            State::ConsumeBatch {
                read,
                compat,
                expand_compat,
            } => {
                // A batch defers its compat fill to here, since the records it returns
                // borrow `compat_buffer` for the whole call
                self.compat_buffer.fill(compat);
                // Records the caller never took stay buffered for the next batch
                debug_assert!(compat == 0 || !self.batch.has_next());
                (
                    self.batch.undrained_offset().unwrap_or(read),
                    compat,
                    expand_compat,
                )
            }
            _ => return,
        };
        self.batch.clear();
        self.buffer.consume(read);
        if compat > 0 {
            // After the fill and `consume(compat)`, position == end
            // (both process paths keep them in lockstep), so reset is
            // equivalent to a full shift and avoids the conditional memmove.
            self.compat_buffer.consume(compat);
            debug_assert!(
                self.compat_buffer.is_empty(),
                "compat_buffer must be fully consumed before reset",
            );
            self.compat_buffer.reset();
        }
        if expand_compat {
            self.double_compat_buffer();
        }
        self.state = State::Record;
    }

    fn decode_prelude(&mut self) -> crate::Result<()> {
        let data = self.buffer.data();
        if &data[..DBN_PREFIX_LEN] != DBN_PREFIX {
            return Err(Error::decode("invalid DBN header"));
        }
        let version = DbnVersion::for_header::<H>(data[DBN_PREFIX_LEN], self.upgrade_policy)?;
        self.input_dbn_version = Some(version);
        self.needs_upgrade = H::needs_upgrade(self.upgrade_policy, Some(version));
        let length = u32::from_le_slice(&data[4..]);
        if (length as usize) < METADATA_FIXED_LEN {
            return Err(Error::decode(
                "invalid DBN metadata. Metadata length shorter than fixed length.",
            ));
        }
        if self.upgrade_policy.is_upgrade_situation(version.0) && self.compat_buffer.capacity() == 0
        {
            self.double_compat_buffer();
        }
        self.state = State::Metadata { length };
        self.buffer.consume(crate::METADATA_PRELUDE_LEN);
        self.buffer
            .grow(length as usize + crate::METADATA_PRELUDE_LEN);
        Ok(())
    }

    fn decode_metadata(&mut self, length: u32) -> Result<Metadata> {
        // `length` is the end of the metadata. Bound the parse to protect against an
        // overstated count reading on into the first records
        let metadata_bytes = &self.buffer.data()[..length as usize];
        // Okay to unwrap because decoding the prelude always sets `input_dbn_version`
        let input_dbn_version = self.input_dbn_version.unwrap().0;
        let mut metadata = Self::decode_metadata_impl(input_dbn_version, metadata_bytes)?;
        metadata.upgrade(self.upgrade_policy);
        self.ts_out = metadata.ts_out;
        self.schema = metadata.schema;
        self.update_upgrader();
        if self.upgrader.is_none() {
            if let Some(index) = metadata.layout_index()? {
                self.layout_index = Some(Arc::new(index));
            }
        }
        self.buffer.consume(length as usize);
        // Need to shift to ensure record alignment
        self.buffer.shift();
        self.state = State::Record;
        Ok(metadata)
    }

    fn decode_metadata_impl(input_version: u8, buffer: &[u8]) -> Result<Metadata> {
        const U64_SIZE: usize = size_of::<u64>();

        let lengths = MetadataLengths::for_version(input_version).ok_or_else(|| {
            crate::Error::decode(format!(
                "can't decode metadata with version {input_version}"
            ))
        })?;
        let mut pos = 0;
        let dataset = std::str::from_utf8(&buffer[pos..pos + lengths.dataset_cstr_len])
            .map_err(|e| crate::Error::utf8(e, "reading dataset from metadata"))?
            // remove null bytes
            .trim_end_matches('\0')
            .to_owned();
        pos += lengths.dataset_cstr_len;

        let raw_schema = u16::from_le_slice(&buffer[pos..]);
        let schema = if raw_schema == NULL_SCHEMA {
            None
        } else {
            Some(Schema::try_from(raw_schema).map_err(|_| {
                crate::Error::conversion::<Schema>(format_args!("{:?}", &buffer[pos..pos + 2]))
            })?)
        };
        pos += size_of::<Schema>();
        let start = u64::from_le_slice(&buffer[pos..]);
        pos += U64_SIZE;
        let end = u64::from_le_slice(&buffer[pos..]);
        pos += U64_SIZE;
        let limit = NonZeroU64::new(u64::from_le_slice(&buffer[pos..]));
        pos += U64_SIZE;
        if lengths.has_record_count {
            // skip deprecated record_count
            pos += U64_SIZE;
        }
        let stype_in = if buffer[pos] == NULL_STYPE {
            None
        } else {
            Some(
                SType::try_from(buffer[pos])
                    .map_err(|_| crate::Error::conversion::<SType>(buffer[pos]))?,
            )
        };
        pos += size_of::<SType>();
        let stype_out = SType::try_from(buffer[pos])
            .map_err(|_| crate::Error::conversion::<SType>(buffer[pos]))?;
        pos += size_of::<SType>();
        let ts_out = buffer[pos] != 0;
        pos += size_of::<bool>();
        let symbol_cstr_len = if lengths.has_symbol_cstr_len {
            let res = u16::from_le_slice(&buffer[pos..]);
            pos += size_of::<u16>();
            res as usize
        } else {
            v1::SYMBOL_CSTR_LEN
        };
        // skip reserved
        pos += lengths.reserved_len;
        let mut tail = ByteReader::new(&buffer[pos..]);
        let layout_length = tail.u32("stream layout length")? as usize;
        let layout_bytes = tail.take("stream layout", layout_length)?;
        let layout = if input_version < crate::v4::DBN_VERSION {
            if layout_length != 0 {
                return Err(crate::Error::decode(format!(
                    "version {input_version} metadata carries a {layout_length}-byte stream \
                     layout, which only version {} defines",
                    crate::v4::DBN_VERSION
                )));
            }
            None
        } else if layout_length == 0 {
            return Err(crate::Error::decode(
                "a DBN version 4 stream must carry a stream layout",
            ));
        } else {
            Some(crate::layout::wire::decode(
                layout_bytes,
                symbol_cstr_len as u16,
            )?)
        };
        let symbology = if lengths.has_symbol_intervals {
            let declared = tail.u32("symbology length")? as usize;
            let mut section = ByteReader::new(tail.take("symbology", declared)?);
            let symbology = Self::decode_v4_symbology(&mut section)?;
            let trailing = section.remaining().len();
            if trailing != 0 {
                return Err(crate::Error::decode(format!(
                    "symbology section declares {declared} bytes but its contents span {}",
                    declared - trailing
                )));
            }
            symbology
        } else {
            Self::decode_metadata_symbology(symbol_cstr_len, tail.remaining(), &mut 0)?
        };
        let MetadataSymbology {
            symbols,
            partial,
            not_found,
            mappings,
            intervals,
        } = symbology;

        Ok(Metadata {
            version: input_version,
            dataset,
            schema,
            stype_in,
            stype_out,
            start,
            end: if end == UNDEF_TIMESTAMP {
                None
            } else {
                NonZeroU64::new(end)
            },
            limit,
            ts_out,
            symbol_cstr_len,
            symbols,
            partial,
            not_found,
            mappings,
            intervals,
            layout,
        })
    }

    fn decode_metadata_symbology(
        symbol_cstr_len: usize,
        buffer: &[u8],
        pos: &mut usize,
    ) -> crate::Result<MetadataSymbology> {
        Ok(MetadataSymbology {
            symbols: Self::decode_metadata_repeated_symbol_cstr(symbol_cstr_len, buffer, pos)?,
            partial: Self::decode_metadata_repeated_symbol_cstr(symbol_cstr_len, buffer, pos)?,
            not_found: Self::decode_metadata_repeated_symbol_cstr(symbol_cstr_len, buffer, pos)?,
            mappings: Self::decode_metadata_symbol_mappings(symbol_cstr_len, buffer, pos)?,
            intervals: Vec::new(),
        })
    }

    fn decode_v4_symbology(cur: &mut ByteReader<'_>) -> crate::Result<MetadataSymbology> {
        let symbols = Self::decode_str_list(cur, "symbols")?;
        let partial = Self::decode_str_list(cur, "partial")?;
        let not_found = Self::decode_str_list(cur, "not_found")?;
        let count = cur.u32("symbol interval")?;
        let decoded = decode_symbol_intervals(cur, count)?;
        let mut intervals = Vec::with_capacity(decoded.len());
        for interval in decoded {
            intervals.push(interval?);
        }
        Ok(MetadataSymbology {
            symbols,
            partial,
            not_found,
            mappings: Vec::new(),
            intervals,
        })
    }

    fn decode_str_list(cur: &mut ByteReader<'_>, ctx: &str) -> crate::Result<Vec<String>> {
        let count = cur.u32(ctx)? as usize;
        let count = Self::checked_count(
            format_args!("{ctx} count"),
            count,
            str_len(""),
            cur.remaining().len(),
        )?;
        (0..count).map(|_| cur.str(ctx)).collect()
    }

    pub(crate) fn checked_count(
        ctx: std::fmt::Arguments<'_>,
        count: usize,
        min_item_size: usize,
        remaining: usize,
    ) -> crate::Result<usize> {
        let capacity = remaining.checked_div(min_item_size).unwrap_or(0);
        if count > capacity {
            return Err(crate::Error::decode(format!(
                "{ctx} declares {count} but only {capacity} fit in the remaining {remaining} bytes"
            )));
        }
        Ok(count)
    }

    fn decode_metadata_repeated_symbol_cstr(
        symbol_cstr_len: usize,
        buffer: &[u8],
        pos: &mut usize,
    ) -> crate::Result<Vec<String>> {
        if *pos + Self::U32_SIZE > buffer.len() {
            return Err(crate::Error::decode(
                "unexpected end of metadata buffer in symbol cstr",
            ));
        }
        let count = u32::from_le_slice(&buffer[*pos..]) as usize;
        *pos += Self::U32_SIZE;
        let count = Self::checked_count(
            format_args!("symbol list count"),
            count,
            symbol_cstr_len,
            buffer.len() - *pos,
        )?;
        let mut res = Vec::with_capacity(count);
        for i in 0..count {
            res.push(
                Self::decode_metadata_symbol(symbol_cstr_len, buffer, pos)
                    .map_err(|e| crate::Error::utf8(e, format!("decoding symbol at index {i}")))?,
            );
        }
        Ok(res)
    }

    fn decode_metadata_symbol_mappings(
        symbol_cstr_len: usize,
        buffer: &[u8],
        pos: &mut usize,
    ) -> crate::Result<Vec<SymbolMapping>> {
        if *pos + Self::U32_SIZE > buffer.len() {
            return Err(crate::Error::decode(
                "unexpected end of metadata buffer in symbol mapping",
            ));
        }
        let count = u32::from_le_slice(&buffer[*pos..]) as usize;
        *pos += Self::U32_SIZE;
        let count = Self::checked_count(
            format_args!("symbol mapping count"),
            count,
            // A mapping is at least a symbol and interval count
            symbol_cstr_len + Self::U32_SIZE,
            buffer.len() - *pos,
        )?;
        let mut res = Vec::with_capacity(count);
        // Because each `SymbolMapping` itself is of a variable length, decoding it requires frequent bounds checks
        for i in 0..count {
            res.push(Self::decode_metadata_symbol_mapping(
                symbol_cstr_len,
                i,
                buffer,
                pos,
            )?);
        }
        Ok(res)
    }

    fn decode_metadata_symbol_mapping(
        symbol_cstr_len: usize,
        idx: usize,
        buffer: &[u8],
        pos: &mut usize,
    ) -> crate::Result<SymbolMapping> {
        let min_symbol_mapping_encoded_len = symbol_cstr_len + size_of::<u32>();
        let mapping_interval_encoded_len = size_of::<u32>() * 2 + symbol_cstr_len;
        if *pos + min_symbol_mapping_encoded_len > buffer.len() {
            return Err(crate::Error::decode(format!(
                "unexpected end of metadata buffer while parsing symbol mapping at index {idx}"
            )));
        }
        let raw_symbol = Self::decode_metadata_symbol(symbol_cstr_len, buffer, pos)
            .map_err(|e| crate::Error::utf8(e, "parsing raw symbol"))?;
        let interval_count = u32::from_le_slice(&buffer[*pos..]) as usize;
        *pos += Self::U32_SIZE;
        let interval_count = Self::checked_count(
            format_args!("interval count of symbol mapping at index {idx}"),
            interval_count,
            mapping_interval_encoded_len,
            buffer.len() - *pos,
        )?;
        let mut intervals = Vec::with_capacity(interval_count);
        for i in 0..interval_count {
            let raw_start_date = u32::from_le_slice(&buffer[*pos..]);
            *pos += Self::U32_SIZE;
            let start_date = decode_iso8601(raw_start_date).map_err(|e| {
                crate::Error::decode(format!("{e} while parsing start date of mapping interval at index {i} within mapping at index {idx}"))
            })?;
            let raw_end_date = u32::from_le_slice(&buffer[*pos..]);
            *pos += Self::U32_SIZE;
            let end_date = decode_iso8601(raw_end_date).map_err(|e| {
                crate::Error::decode(format!("{e} while parsing end date of mapping interval at index {i} within mapping at index {idx}"))
            })?;
            let symbol = Self::decode_metadata_symbol(symbol_cstr_len, buffer, pos).map_err(|e| {
                crate::Error::utf8(e, format!("parsing symbol for mapping interval at index {i} within mapping at index {idx}"))
            })?;
            intervals.push(MappingInterval {
                start_date,
                end_date,
                symbol,
            });
        }
        Ok(SymbolMapping {
            raw_symbol,
            intervals,
        })
    }

    fn decode_metadata_symbol(
        symbol_cstr_len: usize,
        buffer: &[u8],
        pos: &mut usize,
    ) -> std::result::Result<String, Utf8Error> {
        let symbol_slice = &buffer[*pos..*pos + symbol_cstr_len];
        let symbol = std::str::from_utf8(symbol_slice)?
            // remove null bytes
            .trim_end_matches('\0')
            .to_owned();
        *pos += symbol_cstr_len;
        Ok(symbol)
    }
}

impl DbnFsm {
    #[doc(hidden)]
    pub unsafe fn upgrade_record<'a>(
        input_dbn_version: &mut Option<DbnVersion>,
        upgrade_policy: VersionUpgradePolicy,
        ts_out: bool,
        read_buffer: &'a [u8],
        compat_buffer: &'a mut [u8],
    ) -> Result<(&'a mut [u8], Option<RecordRef<'a>>)> {
        if let Some(input_dbn_version) = input_dbn_version {
            Self::upgrade_record_with_version(
                input_dbn_version.0,
                upgrade_policy,
                ts_out,
                read_buffer,
                compat_buffer,
            )
        } else {
            Self::upgrade_record_detect_version(
                input_dbn_version,
                upgrade_policy,
                ts_out,
                read_buffer,
                compat_buffer,
            )
        }
    }

    unsafe fn upgrade_record_with_version<'a>(
        version: u8,
        upgrade_policy: VersionUpgradePolicy,
        ts_out: bool,
        read_buffer: &'a [u8],
        compat_buffer: &'a mut [u8],
    ) -> Result<(&'a mut [u8], Option<RecordRef<'a>>)> {
        use crate::{rtype::*, VersionUpgradePolicy::*};

        let rec = RecordRef::<crate::RecordHeader>::new(read_buffer);
        match (version, upgrade_policy, rec.header().rtype) {
            (1, UpgradeToV2, INSTRUMENT_DEF) => {
                return upgrade_record::<v1::InstrumentDefMsg, v2::InstrumentDefMsg>(
                    ts_out,
                    compat_buffer,
                    rec,
                );
            }
            (1, UpgradeToV3, INSTRUMENT_DEF) => {
                return upgrade_record::<v1::InstrumentDefMsg, v3::InstrumentDefMsg>(
                    ts_out,
                    compat_buffer,
                    rec,
                );
            }
            (1 | 2, UpgradeToV3, STATISTICS) => {
                return upgrade_record::<v1::StatMsg, v3::StatMsg>(ts_out, compat_buffer, rec);
            }
            (1, UpgradeToV2 | UpgradeToV3, SYMBOL_MAPPING) => {
                return upgrade_record::<v1::SymbolMappingMsg, v2::SymbolMappingMsg>(
                    ts_out,
                    compat_buffer,
                    rec,
                );
            }
            (1, UpgradeToV2 | UpgradeToV3, ERROR) => {
                return upgrade_record::<v1::ErrorMsg, v2::ErrorMsg>(ts_out, compat_buffer, rec);
            }
            (1, UpgradeToV2 | UpgradeToV3, SYSTEM) => {
                return upgrade_record::<v1::SystemMsg, v2::SystemMsg>(ts_out, compat_buffer, rec);
            }
            (2, UpgradeToV3, INSTRUMENT_DEF) => {
                return upgrade_record::<v2::InstrumentDefMsg, v3::InstrumentDefMsg>(
                    ts_out,
                    compat_buffer,
                    rec,
                );
            }
            (v, _, _) if v > DBN_VERSION => panic!("Unsupported version {version}"),
            _ => (),
        }
        Ok((compat_buffer, Some(rec)))
    }

    /// More dynamic upgrading of records when we don't know the input DBN version:
    /// when reading DBN fragments (no metadata) and an input version wasn't specified.
    /// If the DBN version can be inferred, `input_dbn_version` will be set.
    ///
    /// Invariant: this only writes old versions (1 or 2) to `input_dbn_version`.
    /// `needs_upgrade` is not refreshed after these writes; keep it that way by
    /// never writing `DBN_VERSION` here, or refresh the cache at the call site.
    unsafe fn upgrade_record_detect_version<'a>(
        input_dbn_version: &mut Option<DbnVersion>,
        upgrade_policy: VersionUpgradePolicy,
        ts_out: bool,
        read_buffer: &'a [u8],
        compat_buffer: &'a mut [u8],
    ) -> Result<(&'a mut [u8], Option<RecordRef<'a>>)> {
        use crate::{rtype::*, VersionUpgradePolicy::*};

        let rec = RecordRef::<crate::RecordHeader>::new(read_buffer);
        let rec_size = rec.record_size();
        match (rec.header().rtype, upgrade_policy) {
            (INSTRUMENT_DEF, UpgradeToV2) if rec_size < size_of::<v2::InstrumentDefMsg>() => {
                *input_dbn_version = Some(DbnVersion(1));
                return upgrade_record::<v1::InstrumentDefMsg, v2::InstrumentDefMsg>(
                    ts_out,
                    compat_buffer,
                    rec,
                );
            }
            (INSTRUMENT_DEF, UpgradeToV3) if rec_size < size_of::<v2::InstrumentDefMsg>() => {
                *input_dbn_version = Some(DbnVersion(1));
                return upgrade_record::<v1::InstrumentDefMsg, v3::InstrumentDefMsg>(
                    ts_out,
                    compat_buffer,
                    rec,
                );
            }
            (INSTRUMENT_DEF, UpgradeToV3) if rec_size < size_of::<v3::InstrumentDefMsg>() => {
                *input_dbn_version = Some(DbnVersion(2));
                return upgrade_record::<v2::InstrumentDefMsg, v3::InstrumentDefMsg>(
                    ts_out,
                    compat_buffer,
                    rec,
                );
            }
            (STATISTICS, UpgradeToV3) if rec_size < size_of::<v3::StatMsg>() => {
                // Input version could be either 1 or 2. The difference doesn't matter
                // for `StatMsg` but does matter for `InstrumentDefMsg` so it's safer to not
                // set the version
                return upgrade_record::<v2::StatMsg, v3::StatMsg>(ts_out, compat_buffer, rec);
            }
            (SYMBOL_MAPPING, UpgradeToV2 | UpgradeToV3)
                if rec_size < size_of::<v2::SymbolMappingMsg>() =>
            {
                *input_dbn_version = Some(DbnVersion(1));
                return upgrade_record::<v1::SymbolMappingMsg, v2::SymbolMappingMsg>(
                    ts_out,
                    compat_buffer,
                    rec,
                );
            }
            (ERROR, UpgradeToV2 | UpgradeToV3) if rec_size < size_of::<v2::ErrorMsg>() => {
                *input_dbn_version = Some(DbnVersion(1));
                return upgrade_record::<v1::ErrorMsg, v2::ErrorMsg>(ts_out, compat_buffer, rec);
            }
            (SYSTEM, UpgradeToV2 | UpgradeToV3) if rec_size < size_of::<v2::SystemMsg>() => {
                *input_dbn_version = Some(DbnVersion(1));
                return upgrade_record::<v1::SystemMsg, v2::SystemMsg>(ts_out, compat_buffer, rec);
            }
            _ => (),
        }
        Ok((compat_buffer, Some(rec)))
    }
}

impl DbnFsm<v4::RecordHeader> {
    #[inline]
    pub(crate) fn next_buffered_resolved(&mut self) -> Option<Result<v4::ResolvedRef<'_>>> {
        if !self.batch.advance() {
            return None;
        }
        self.last_resolved()
    }

    #[inline]
    pub(crate) fn last_resolved(&self) -> Option<Result<v4::ResolvedRef<'_>>> {
        let rec = self.last_record()?;
        Some(match self.layout_index() {
            Some(index) => index.resolve(rec),
            None => Err(missing_layout_index()),
        })
    }
}

#[cold]
fn missing_layout_index() -> Error {
    Error::decode(
        "resolving DBN version 4 records requires a layout index, either from metadata \
         or set with `set_layout_index()`",
    )
}

impl DecodeHeader for v3::RecordHeader {
    const DEFAULT_UPGRADE_POLICY: VersionUpgradePolicy = VersionUpgradePolicy::UpgradeToV3;
    const INPUT_DBN_VERSIONS: RangeInclusive<u8> = 1..=3;

    fn needs_upgrade(
        upgrade_policy: VersionUpgradePolicy,
        input_dbn_version: Option<DbnVersion>,
    ) -> bool {
        DbnFsm::compute_needs_upgrade(upgrade_policy, input_dbn_version)
    }

    unsafe fn upgrade<'a>(
        input_dbn_version: &mut Option<DbnVersion>,
        upgrade_policy: VersionUpgradePolicy,
        _: Option<&Upgrader>,
        ts_out: bool,
        read_buffer: &'a [u8],
        compat_buffer: &'a mut [u8],
    ) -> Result<(&'a mut [u8], Option<RecordRef<'a, Self>>)> {
        DbnFsm::upgrade_record(
            input_dbn_version,
            upgrade_policy,
            ts_out,
            read_buffer,
            compat_buffer,
        )
    }
}

impl DecodeHeader for v4::RecordHeader {
    const DEFAULT_UPGRADE_POLICY: VersionUpgradePolicy = VersionUpgradePolicy::UpgradeToV4;
    const INPUT_DBN_VERSIONS: RangeInclusive<u8> = 1..=v4::DBN_VERSION;

    fn needs_upgrade(
        upgrade_policy: VersionUpgradePolicy,
        input_dbn_version: Option<DbnVersion>,
    ) -> bool {
        input_dbn_version.is_some_and(|DbnVersion(v)| upgrade_policy.is_upgrade_situation(v))
    }

    unsafe fn upgrade<'a>(
        _: &mut Option<DbnVersion>,
        _: VersionUpgradePolicy,
        upgrader: Option<&Upgrader>,
        _: bool,
        read_buffer: &'a [u8],
        compat_buffer: &'a mut [u8],
    ) -> Result<(&'a mut [u8], Option<RecordRef<'a, Self>>)> {
        let upgrader = upgrader.expect("upgrader is set whenever records need upgrading");
        let Some(record_size) = upgrader.upgrade(read_buffer, compat_buffer)? else {
            return Ok((compat_buffer, None));
        };
        let (upgraded, rem_compat) = compat_buffer.split_at_mut(record_size);
        Ok((rem_compat, Some(RecordRef::new(upgraded))))
    }
}

struct MetadataSymbology {
    symbols: Vec<String>,
    partial: Vec<String>,
    not_found: Vec<String>,
    mappings: Vec<SymbolMapping>,
    intervals: Vec<SymbolInterval>,
}

impl Default for DbnFsmBuilder {
    fn default() -> Self {
        Self {
            input_dbn_version: None,
            upgrade_policy: None,
            ts_out: false,
            skip_metadata: false,
            skip_framing_records: true,
            buffer_size: DbnFsm::DEFAULT_BUF_SIZE,
            compat_size: None,
            layout_index: None,
            _header: PhantomData,
        }
    }
}

impl DbnFsmBuilder {
    /// Creates a new builder with the default configuration.
    pub fn new() -> Self {
        Self::default()
    }
}

impl<H: DecodeHeader> DbnFsmBuilder<H> {
    /// Creates a new state machine instance.
    ///
    /// # Errors
    /// This function returns an error when the input DBN version override
    /// is incompatible with `H` or the version upgrade policy.
    pub fn build(&self) -> crate::Result<DbnFsm<H>> {
        let state = if self.skip_metadata {
            State::Record
        } else {
            State::default()
        };
        let upgrade_policy = self.upgrade_policy.unwrap_or(H::DEFAULT_UPGRADE_POLICY);
        if let Some(DbnVersion(version)) = self.input_dbn_version {
            DbnVersion::for_header::<H>(version, upgrade_policy)?;
        } else if self.skip_metadata {
            // Otherwise decoding the metadata validates the policy
            DbnVersion::validate_policy::<H>(upgrade_policy)?;
        }
        let mut fsm = DbnFsm {
            input_dbn_version: self.input_dbn_version,
            upgrade_policy,
            needs_upgrade: H::needs_upgrade(upgrade_policy, self.input_dbn_version),
            schema: None,
            ts_out: self.ts_out,
            skip_framing_records: self.skip_framing_records,
            state,
            buffer: AlignedBuffer::with_capacity(self.buffer_size),
            compat_buffer: AlignedBuffer::with_capacity(self.compat_size.unwrap_or_else(|| {
                if self.skip_metadata
                    && self
                        .input_dbn_version
                        .is_none_or(|DbnVersion(v)| upgrade_policy.is_upgrade_situation(v))
                {
                    DbnFsm::DEFAULT_BUF_SIZE
                } else {
                    // Not required or will be set when decoding metadata
                    0
                }
            })),
            upgrader: None,
            layout_index: self.layout_index.clone(),
            batch: RecordBatch::default(),
            _header: PhantomData,
        };
        fsm.update_upgrader();
        Ok(fsm)
    }

    /// Sets the input DBN version. Only applicable if skipping metadata, otherwise  it
    /// will be overwritten by the version in the metadata. If `None`, the state machine
    /// will attempt to detect the version if there's no metadata and it needs to
    /// upgrade records.
    ///
    /// # Errors
    /// This function will return an error if the `version` exceeds the highest
    /// supported version.
    pub fn input_dbn_version(mut self, version: Option<u8>) -> Result<Self> {
        self.input_dbn_version = version.map(DbnVersion::try_from).transpose()?;
        Ok(self)
    }

    /// Sets the record header to decode, which determines the DBN versions the
    /// state machine decodes. Defaults to [`v3::RecordHeader`].
    pub fn header<H2: DecodeHeader>(self) -> DbnFsmBuilder<H2> {
        DbnFsmBuilder {
            input_dbn_version: self.input_dbn_version,
            upgrade_policy: self.upgrade_policy,
            ts_out: self.ts_out,
            skip_metadata: self.skip_metadata,
            skip_framing_records: self.skip_framing_records,
            buffer_size: self.buffer_size,
            compat_size: self.compat_size,
            layout_index: self.layout_index,
            _header: PhantomData,
        }
    }

    /// Sets the DBN version upgrade policy. Defaults to upgrading to the latest version
    /// `H` represents.
    pub fn upgrade_policy(mut self, upgrade_policy: VersionUpgradePolicy) -> Self {
        self.upgrade_policy = Some(upgrade_policy);
        self
    }

    /// Sets whether each record is expected to have `ts_out` appended. Only applicable if
    /// skipping metadata, otherwise it will be overwritten by the value in the metadata.
    pub fn ts_out(mut self, ts_out: bool) -> Self {
        self.ts_out = ts_out;
        self
    }

    /// Sets whether to skip metadata decoding. If `true` the state machine
    /// expect the data to begin with records.
    pub fn skip_metadata(mut self, skip_metadata: bool) -> Self {
        self.skip_metadata = skip_metadata;
        self
    }

    /// Sets whether to skip DBN version 4 framing records, such as record group headers,
    /// instead of returning them as records. Defaults to `true`.
    pub fn skip_framing_records(mut self, skip_framing_records: bool) -> Self {
        self.skip_framing_records = skip_framing_records;
        self
    }

    /// Sets the buffer size.
    ///
    /// For the zero-copy [`space`](DbnFsm::space)-[`fill`](DbnFsm::fill) path, this
    /// must be at least the size of the largest record.
    pub fn buffer_size(mut self, buffer_size: usize) -> Self {
        self.buffer_size = buffer_size;
        self
    }

    /// Sets the size of compatibility buffer used for upgrading records.
    pub fn compat_size(mut self, compat_size: usize) -> Self {
        self.compat_size = Some(compat_size);
        self
    }

    /// Sets the index for resolving DBN version 4 records, for streams without
    /// metadata. See [`DbnFsm::set_layout_index()`].
    pub fn layout_index(mut self, layout_index: Arc<LayoutIndex>) -> Self {
        self.layout_index = Some(layout_index);
        self
    }
}

/// The caller's progress through the records decoded by [`DbnFsm::process_batch()`].
#[derive(Debug, Default)]
struct RecordBatch {
    /// Offset of the record last returned by [`Self::advance()`].
    current: usize,
    /// Offset of each record in the batch.
    offsets: [usize; BATCH_LEN],
    /// Number of records in the batch.
    len: usize,
    /// Index of the next record to return.
    next: usize,
}

impl RecordBatch {
    fn new(offsets: [usize; BATCH_LEN], len: usize) -> Self {
        Self {
            current: 0,
            offsets,
            len,
            next: 0,
        }
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    fn has_next(&self) -> bool {
        self.next < self.len
    }

    /// Advances to the next record. Returns `false` once the batch is drained.
    #[inline(always)]
    fn advance(&mut self) -> bool {
        if !self.has_next() {
            return false;
        }
        self.current = self.offsets[self.next];
        self.next += 1;
        true
    }

    /// The offset of the first record the caller hasn't taken yet.
    fn undrained_offset(&self) -> Option<usize> {
        self.has_next().then(|| self.offsets[self.next])
    }
}

trait RecRefBuf<'a, H: RecordHeaderKind> {
    type Return;

    fn has_capacity(&self, record_count: usize) -> bool;
    fn push(&mut self, record_count: usize, offset: usize, rec_ref: RecordRef<'a, H>);
    fn finalize(self, record_count: usize) -> Self::Return;
}

#[derive(Default)]
struct BatchRecRefBuf {
    offsets: [usize; BATCH_LEN],
}

impl<'a, H: RecordHeaderKind> RecRefBuf<'a, H> for BatchRecRefBuf {
    type Return = RecordBatch;

    fn has_capacity(&self, record_count: usize) -> bool {
        record_count < BATCH_LEN
    }

    fn push(&mut self, record_count: usize, offset: usize, _: RecordRef<'a, H>) {
        self.offsets[record_count] = offset;
    }

    fn finalize(self, record_count: usize) -> Self::Return {
        RecordBatch::new(self.offsets, record_count)
    }
}

struct VecRecRefBuf<'v, 'a, H: RecordHeaderKind> {
    recs: &'v mut Vec<RecordRef<'a, H>>,
    limit: Option<NonZeroU64>,
}

impl<'a, H: RecordHeaderKind> RecRefBuf<'a, H> for VecRecRefBuf<'_, 'a, H> {
    type Return = u64;

    fn has_capacity(&self, record_count: usize) -> bool {
        self.limit.is_none_or(|l| l.get() > record_count as u64)
    }

    fn push(&mut self, _: usize, _: usize, rec_ref: RecordRef<'a, H>) {
        self.recs.push(rec_ref);
    }

    fn finalize(self, record_count: usize) -> Self::Return {
        record_count as u64
    }
}

impl<'a, H: RecordHeaderKind> RecRefBuf<'a, H> for &'a mut [Option<RecordRef<'a, H>>] {
    type Return = &'a mut [RecordRef<'a, H>];

    fn has_capacity(&self, record_count: usize) -> bool {
        record_count < self.len()
    }

    fn push(&mut self, record_count: usize, _: usize, rec_ref: RecordRef<'a, H>) {
        self[record_count] = Some(rec_ref);
    }

    fn finalize(self, record_count: usize) -> Self::Return {
        // SAFETY: `record_count` records in `rec_refs` have been populated so it's safe to cast
        // these `Option<RecordRef>` to `RecordRef`
        unsafe {
            transmute::<&mut [Option<RecordRef<H>>], &mut [RecordRef<H>]>(&mut self[..record_count])
        }
    }
}

impl<'a, H: RecordHeaderKind> RecRefBuf<'a, H> for &mut [MaybeUninit<*const H>] {
    type Return = usize;

    fn has_capacity(&self, record_count: usize) -> bool {
        record_count < self.len()
    }

    fn push(&mut self, record_count: usize, _: usize, rec_ref: RecordRef<'a, H>) {
        self[record_count] = MaybeUninit::new(rec_ref.header());
    }

    fn finalize(self, record_count: usize) -> Self::Return {
        record_count
    }
}

unsafe fn upgrade_record<'a, T, U>(
    ts_out: bool,
    compat_buffer: &'a mut [u8],
    input: RecordRef<'a>,
) -> Result<(&'a mut [u8], Option<RecordRef<'a>>)>
where
    T: v3::HasRType,
    U: AsRef<[u8]> + v3::HasRType + RecordMut + for<'t> From<&'t T>,
{
    if ts_out {
        let rec = input.try_get::<WithTsOut<T>>()?;
        let upgraded = WithTsOut::new(U::from(&rec.rec), rec.ts_out);
        if size_of_val(&upgraded) > compat_buffer.len() {
            return Ok((compat_buffer, None));
        };
        // Split at to have multiple mutable borrows to the same buffer, each
        // with their own unique slice within the buffer
        let (record_compat, rem_compat) = compat_buffer.split_at_mut(size_of_val(&upgraded));
        record_compat.copy_from_slice(upgraded.as_ref());
        Ok((rem_compat, Some(RecordRef::new(record_compat))))
    } else {
        let upgraded = U::from(input.try_get::<T>()?);
        if size_of_val(&upgraded) > compat_buffer.len() {
            return Ok((compat_buffer, None));
        };
        let (record_compat, rem_compat) = compat_buffer.split_at_mut(size_of_val(&upgraded));
        record_compat.copy_from_slice(upgraded.as_ref());
        Ok((rem_compat, Some(RecordRef::new(record_compat))))
    }
}

impl Default for DbnFsm {
    fn default() -> Self {
        let upgrade_policy = VersionUpgradePolicy::default();
        Self {
            input_dbn_version: None,
            upgrade_policy,
            needs_upgrade: Self::compute_needs_upgrade(upgrade_policy, None),
            schema: None,
            ts_out: false,
            skip_framing_records: true,
            state: State::default(),
            buffer: AlignedBuffer::with_capacity(Self::DEFAULT_BUF_SIZE),
            compat_buffer: AlignedBuffer::with_capacity(0),
            upgrader: None,
            layout_index: None,
            batch: RecordBatch::default(),
            _header: PhantomData,
        }
    }
}

// The read buffer holds records as encoded, so framing follows the input version's
// header, not `H`
fn input_header_len<H: RecordHeaderKind>(input_dbn_version: Option<DbnVersion>) -> usize {
    match input_dbn_version {
        Some(DbnVersion(v)) if v < v4::DBN_VERSION => v3::RecordHeader::HEADER_LEN,
        _ => H::HEADER_LEN,
    }
}

#[inline(always)]
fn input_frame_len<H: RecordHeaderKind>(
    input_dbn_version: Option<DbnVersion>,
    data: &[u8],
) -> Result<usize> {
    match input_dbn_version {
        Some(DbnVersion(v)) if v < v4::DBN_VERSION => v3::RecordHeader::frame_len(data),
        _ => H::frame_len(data),
    }
}

pub(crate) fn decode_symbol_intervals<'a, 'b>(
    cur: &'a mut ByteReader<'b>,
    count: u32,
) -> Result<impl ExactSizeIterator<Item = Result<SymbolInterval>> + use<'a, 'b>> {
    const CTX: &str = "symbol interval";
    let min_interval_len = size_of::<u64>() * 3 + str_len("") * 2;
    let count = <DbnFsm>::checked_count(
        format_args!("symbol interval count"),
        count as usize,
        min_interval_len,
        cur.remaining().len(),
    )?;
    Ok((0..count).map(move |_| {
        Ok(SymbolInterval {
            start_ts: cur.u64(CTX)?,
            end_ts: cur.u64(CTX)?,
            instrument_id: cur.u64(CTX)?,
            stype_in_symbol: cur.str(CTX)?,
            stype_out_symbol: cur.str(CTX)?,
        })
    }))
}

fn is_framing<H: RecordHeaderKind>(input_dbn_version: Option<DbnVersion>, data: &[u8]) -> bool {
    match input_dbn_version {
        Some(DbnVersion(v)) if v < v4::DBN_VERSION => false,
        _ => {
            H::DBN_VERSIONS.contains(&v4::DBN_VERSION)
                && v4::framing::is_framing_rtype(u16::from_le_bytes([data[2], data[3]]))
        }
    }
}

fn v4_upgrader_for(
    upgrade_policy: VersionUpgradePolicy,
    input_dbn_version: Option<DbnVersion>,
    schema: Option<Schema>,
    ts_out: bool,
) -> Option<Upgrader> {
    match input_dbn_version {
        Some(DbnVersion(v))
            if upgrade_policy.target_version() == Some(v4::DBN_VERSION)
                && upgrade_policy.is_upgrade_situation(v) =>
        {
            let layout = crate::layout::upgrade_layout(ts_out, schema);
            Some(Upgrader::new(v, &layout, schema))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::c_char;

    use crate::{
        encode::{DbnEncodable, DbnEncoder, DbnMetadataEncoder, DbnRecordEncoder, EncodeRecord},
        Dataset, Mbp1Msg, SType, Schema, SystemMsg, TradeMsg, MAX_RECORD_LEN, SYMBOL_CSTR_LEN,
    };
    use rstest::*;
    use time::{
        macros::{date, datetime},
        OffsetDateTime,
    };

    use super::*;
    use crate::prelude::*;

    const HEADER_LEN: usize = size_of::<v3::RecordHeader>();

    #[test]
    fn test_decode_metadata_symbol_invalid_utf8() {
        let mut bytes = [0; SYMBOL_CSTR_LEN];
        // continuation byte
        bytes[0] = 0x80;
        let mut pos = 0;
        let res = <DbnFsm>::decode_metadata_symbol(bytes.len(), bytes.as_slice(), &mut pos);
        assert!(res.is_err());
    }

    #[rstest]
    #[case::asis_v1(VersionUpgradePolicy::AsIs, Some(1), false)]
    #[case::asis_v2(VersionUpgradePolicy::AsIs, Some(2), false)]
    #[case::asis_v3(VersionUpgradePolicy::AsIs, Some(3), false)]
    #[case::asis_unknown(VersionUpgradePolicy::AsIs, None, false)]
    #[case::v2_from_v1(VersionUpgradePolicy::UpgradeToV2, Some(1), true)]
    #[case::v2_from_v2(VersionUpgradePolicy::UpgradeToV2, Some(2), false)]
    #[case::v3_from_v1(VersionUpgradePolicy::UpgradeToV3, Some(1), true)]
    #[case::v3_from_v2(VersionUpgradePolicy::UpgradeToV3, Some(2), true)]
    #[case::v3_from_v3(VersionUpgradePolicy::UpgradeToV3, Some(3), false)]
    #[case::v2_unknown(VersionUpgradePolicy::UpgradeToV2, None, true)]
    #[case::v3_unknown(VersionUpgradePolicy::UpgradeToV3, None, true)]
    fn test_compute_needs_upgrade(
        #[case] policy: VersionUpgradePolicy,
        #[case] version: Option<u8>,
        #[case] expected: bool,
    ) {
        let dbn_version = version.map(DbnVersion);
        assert_eq!(DbnFsm::compute_needs_upgrade(policy, dbn_version), expected);
    }

    #[test]
    fn test_needs_upgrade_refreshed_on_setters() {
        let mut fsm = DbnFsm::default();
        assert_eq!(fsm.upgrade_policy, VersionUpgradePolicy::UpgradeToV3);
        assert!(fsm.input_dbn_version.is_none());
        assert!(fsm.needs_upgrade);

        fsm.set_input_dbn_version(3).unwrap();
        assert!(!fsm.needs_upgrade);

        fsm.set_input_dbn_version(1).unwrap();
        assert!(fsm.needs_upgrade);

        fsm.set_upgrade_policy(VersionUpgradePolicy::AsIs).unwrap();
        assert!(!fsm.needs_upgrade);

        fsm.reset();
        assert!(!fsm.needs_upgrade);

        fsm.set_upgrade_policy(VersionUpgradePolicy::UpgradeToV3)
            .unwrap();
        assert!(fsm.needs_upgrade);
    }

    #[test]
    fn test_set_upgrade_policy_validates_new_policy_not_old() {
        let mut fsm = DbnFsm::default();
        fsm.set_upgrade_policy(VersionUpgradePolicy::AsIs).unwrap();
        fsm.set_input_dbn_version(3).unwrap();
        assert!(
            fsm.set_upgrade_policy(VersionUpgradePolicy::UpgradeToV2)
                .is_err(),
            "UpgradeToV2 is incompatible with input version 3"
        );
    }

    #[rstest]
    fn test_v3_fragment_fsm_refuses_v4_policy(
        #[values(VersionUpgradePolicy::UpgradeToV4, VersionUpgradePolicy::ExpectV4)]
        upgrade_policy: VersionUpgradePolicy,
    ) {
        let builder = DbnFsm::builder()
            .skip_metadata(true)
            .upgrade_policy(upgrade_policy);
        assert!(builder.build().is_err());
        let mut fsm = DbnFsm::builder().skip_metadata(true).build().unwrap();
        assert!(fsm.set_upgrade_policy(upgrade_policy).is_err());
    }

    #[rstest]
    fn test_v4_fsm_refuses_pre_v4_policy_before_metadata(
        #[values(VersionUpgradePolicy::UpgradeToV2, VersionUpgradePolicy::UpgradeToV3)]
        upgrade_policy: VersionUpgradePolicy,
    ) {
        let mut fsm = DbnFsm::builder()
            .header::<v4::RecordHeader>()
            .build()
            .unwrap();
        assert!(fsm.set_upgrade_policy(upgrade_policy).is_err());
    }

    #[test]
    fn test_decode_metadata_symbol() {
        let bytes = b"SPX.1.2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
        assert_eq!(bytes.len(), v1::SYMBOL_CSTR_LEN);
        let mut pos = 0;
        let res = <DbnFsm>::decode_metadata_symbol(v1::SYMBOL_CSTR_LEN, bytes.as_slice(), &mut pos)
            .unwrap();
        assert_eq!(pos, v1::SYMBOL_CSTR_LEN);
        assert_eq!(&res, "SPX.1.2");
    }

    #[rstest]
    #[case::v1_asis(1, VersionUpgradePolicy::AsIs, true)]
    #[case::v1_upgradev2(1, VersionUpgradePolicy::UpgradeToV2, true)]
    #[case::v1_upgradev3(1, VersionUpgradePolicy::UpgradeToV3, true)]
    #[case::v2_asis(2, VersionUpgradePolicy::AsIs, true)]
    #[case::v2_upgradev2(2, VersionUpgradePolicy::UpgradeToV2, true)]
    #[case::v2_upgradev3(2, VersionUpgradePolicy::UpgradeToV3, true)]
    #[case::v3_asis(3, VersionUpgradePolicy::AsIs, true)]
    #[case::v3_upgradev3(3, VersionUpgradePolicy::UpgradeToV3, true)]
    #[case::no_metadata(DBN_VERSION, VersionUpgradePolicy::default(), false)]
    fn test_process_all(
        #[case] input_version: u8,
        #[case] upgrade_policy: VersionUpgradePolicy,
        #[case] has_metadata: bool,
        #[values(7, 16_384, DbnFsm::DEFAULT_BUF_SIZE)] chunk_size: usize,
        #[values(MAX_RECORD_LEN, DbnFsm::DEFAULT_BUF_SIZE)] buffer_size: usize,
        #[values(0, MAX_RECORD_LEN, DbnFsm::DEFAULT_BUF_SIZE)] compat_size: usize,
        #[values(None, NonZeroU64::new(16))] limit: Option<NonZeroU64>,
    ) {
        let mut data = Vec::new();
        let start_date = date!(2025 - 05 - 15);
        let end_date = date!(2025 - 05 - 17);
        let mut metadata = Metadata::builder()
            .version(input_version)
            .dataset(Dataset::EqusMini)
            .schema(Some(Schema::Trades))
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .start(datetime!(2025-05-15 00:00 UTC).unix_timestamp_nanos() as u64)
            .symbols(vec![
                "AAPL".to_owned(),
                "META".to_owned(),
                "MSFT".to_owned(),
                "NVDA".to_owned(),
            ])
            .mappings(vec![
                SymbolMapping {
                    raw_symbol: "AAPL".to_owned(),
                    intervals: vec![MappingInterval {
                        start_date,
                        end_date,
                        symbol: 1.to_string(),
                    }],
                },
                SymbolMapping {
                    raw_symbol: "META".to_owned(),
                    intervals: vec![MappingInterval {
                        start_date,
                        end_date,
                        symbol: 2.to_string(),
                    }],
                },
                SymbolMapping {
                    raw_symbol: "MSFT".to_owned(),
                    intervals: vec![MappingInterval {
                        start_date,
                        end_date,
                        symbol: 1.to_string(),
                    }],
                },
                SymbolMapping {
                    raw_symbol: "NVDA".to_owned(),
                    intervals: vec![MappingInterval {
                        start_date,
                        end_date,
                        symbol: 1.to_string(),
                    }],
                },
            ])
            .build();
        if has_metadata {
            let mut encoder = DbnMetadataEncoder::new(&mut data);
            encoder.encode(&metadata).unwrap();
        }
        let mut encoder = DbnRecordEncoder::new(&mut data);
        for _ in 0..10_000 {
            encoder.encode_record(&TradeMsg::default()).unwrap();
        }
        let mut target = DbnFsm::builder()
            .buffer_size(buffer_size)
            .compat_size(compat_size)
            .skip_metadata(!has_metadata)
            .input_dbn_version(Some(input_version))
            .unwrap()
            .upgrade_policy(upgrade_policy)
            .build()
            .unwrap();
        let mut rec_count = 0;
        for slice in data.chunks(chunk_size) {
            target.write_all(slice);
            let mut recs = Vec::new();
            let res = target.process_all(&mut recs, limit);
            dbg!(&res, data.len(), slice.len());
            assert!(!matches!(res, ProcessResult::Err(_)));
            match res {
                ProcessResult::ReadMore(_) => continue,
                ProcessResult::Metadata(decoded_metadata) => {
                    assert!(has_metadata);
                    assert!(recs.is_empty());
                    if upgrade_policy.is_upgrade_situation(input_version) {
                        metadata.upgrade(upgrade_policy);
                        assert_eq!(decoded_metadata, metadata);
                    } else {
                        assert_eq!(decoded_metadata, metadata);
                    }
                }
                ProcessResult::Record(processed_count) => {
                    assert!(limit.is_none_or(|l| l.get() >= processed_count));
                    assert_eq!(processed_count, recs.len() as u64);
                    rec_count += recs.len();
                }
                ProcessResult::Err(error) => panic!("unexpected error {error}"),
            }
        }
        loop {
            let mut recs = Vec::new();
            let res = target.process_all(&mut recs, limit);
            dbg!(&res);
            match res {
                ProcessResult::ReadMore(_) => break,
                ProcessResult::Record(processed_count) => {
                    assert!(limit.is_none_or(|l| l.get() >= processed_count));
                    assert_eq!(processed_count, recs.len() as u64);
                    rec_count += recs.len();
                }
                _ => panic!("unexpected result after writing all input"),
            }
        }
        assert_eq!(rec_count, 10_000);
    }

    #[rstest]
    #[case::v1_asis(1, VersionUpgradePolicy::AsIs, true)]
    #[case::v1_upgradev2(1, VersionUpgradePolicy::UpgradeToV2, true)]
    #[case::v1_upgradev3(1, VersionUpgradePolicy::UpgradeToV3, true)]
    #[case::v2_asis(2, VersionUpgradePolicy::AsIs, true)]
    #[case::v2_upgradev2(2, VersionUpgradePolicy::UpgradeToV2, true)]
    #[case::v2_upgradev3(2, VersionUpgradePolicy::UpgradeToV3, true)]
    #[case::v3_asis(3, VersionUpgradePolicy::AsIs, true)]
    #[case::v3_upgradev3(3, VersionUpgradePolicy::UpgradeToV3, true)]
    #[case::no_metadata(DBN_VERSION, VersionUpgradePolicy::default(), false)]
    fn test_process_many(
        #[case] input_version: u8,
        #[case] upgrade_policy: VersionUpgradePolicy,
        #[case] has_metadata: bool,
        #[values(7, 16_384, DbnFsm::DEFAULT_BUF_SIZE)] chunk_size: usize,
        #[values(MAX_RECORD_LEN, DbnFsm::DEFAULT_BUF_SIZE)] buffer_size: usize,
        #[values(0, MAX_RECORD_LEN, DbnFsm::DEFAULT_BUF_SIZE)] compat_size: usize,
    ) {
        let mut data = Vec::new();
        let start_date = date!(2025 - 05 - 15);
        let end_date = date!(2025 - 05 - 17);
        let mut metadata = Metadata::builder()
            .version(input_version)
            .dataset(Dataset::EqusMini)
            .schema(Some(Schema::Trades))
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .start(datetime!(2025-05-15 00:00 UTC).unix_timestamp_nanos() as u64)
            .symbols(vec![
                "AAPL".to_owned(),
                "META".to_owned(),
                "MSFT".to_owned(),
                "NVDA".to_owned(),
            ])
            .mappings(vec![
                SymbolMapping {
                    raw_symbol: "AAPL".to_owned(),
                    intervals: vec![MappingInterval {
                        start_date,
                        end_date,
                        symbol: 1.to_string(),
                    }],
                },
                SymbolMapping {
                    raw_symbol: "META".to_owned(),
                    intervals: vec![MappingInterval {
                        start_date,
                        end_date,
                        symbol: 2.to_string(),
                    }],
                },
                SymbolMapping {
                    raw_symbol: "MSFT".to_owned(),
                    intervals: vec![MappingInterval {
                        start_date,
                        end_date,
                        symbol: 1.to_string(),
                    }],
                },
                SymbolMapping {
                    raw_symbol: "NVDA".to_owned(),
                    intervals: vec![MappingInterval {
                        start_date,
                        end_date,
                        symbol: 1.to_string(),
                    }],
                },
            ])
            .build();
        if has_metadata {
            let mut encoder = DbnMetadataEncoder::new(&mut data);
            encoder.encode(&metadata).unwrap();
        }
        let mut encoder = DbnRecordEncoder::new(&mut data);
        for _ in 0..10_000 {
            encoder.encode_record(&TradeMsg::default()).unwrap();
        }
        let mut target = DbnFsm::builder()
            .buffer_size(buffer_size)
            .compat_size(compat_size)
            .skip_metadata(!has_metadata)
            .input_dbn_version(Some(input_version))
            .unwrap()
            .upgrade_policy(upgrade_policy)
            .build()
            .unwrap();
        let mut rec_count = 0;
        for slice in data.chunks(chunk_size) {
            target.write_all(slice);
            let mut recs = [const { None }; 64];
            let res = target.process_many(&mut recs);
            dbg!(&res, data.len(), slice.len());
            assert!(!matches!(res, ProcessResult::Err(_)));
            match res {
                ProcessResult::ReadMore(_) => continue,
                ProcessResult::Metadata(decoded_metadata) => {
                    assert!(has_metadata);
                    if upgrade_policy.is_upgrade_situation(input_version) {
                        metadata.upgrade(upgrade_policy);
                        assert_eq!(decoded_metadata, metadata);
                    } else {
                        assert_eq!(decoded_metadata, metadata);
                    }
                }
                ProcessResult::Record(recs) => {
                    rec_count += recs.len();
                }
                ProcessResult::Err(error) => panic!("unexpected error {error}"),
            }
        }
        loop {
            let mut recs = [const { None }; 64];
            let res = target.process_many(&mut recs);
            dbg!(&res);
            match res {
                ProcessResult::ReadMore(_) => break,
                ProcessResult::Record(recs) => rec_count += recs.len(),
                _ => panic!("unexpected result after writing all input"),
            }
        }
        assert_eq!(rec_count, 10_000);
    }

    #[rstest]
    #[case::asis_trades(DBN_VERSION, VersionUpgradePolicy::AsIs, false)]
    #[case::upgrade_defs_v1_to_v3(1, VersionUpgradePolicy::UpgradeToV3, true)]
    fn test_process_many_raw(
        #[case] input_version: u8,
        #[case] upgrade_policy: VersionUpgradePolicy,
        #[case] defs: bool,
        #[values(7, 16_384)] chunk_size: usize,
        #[values(1, 32, 512)] batch_size: usize,
    ) {
        const REC_COUNT: usize = 1_000;
        let mut data = Vec::new();
        let mut encoder = DbnRecordEncoder::new(&mut data);
        for _ in 0..REC_COUNT {
            if defs {
                encoder
                    .encode_record(&v1::InstrumentDefMsg::default())
                    .unwrap();
            } else {
                encoder.encode_record(&TradeMsg::default()).unwrap();
            }
        }
        let expected_size = if defs {
            size_of::<v3::InstrumentDefMsg>()
        } else {
            size_of::<TradeMsg>()
        };
        let mut target = DbnFsm::builder()
            .skip_metadata(true)
            .input_dbn_version(Some(input_version))
            .unwrap()
            .upgrade_policy(upgrade_policy)
            .build()
            .unwrap();
        let mut rec_ptrs = vec![MaybeUninit::uninit(); batch_size];
        let mut rec_count = 0;
        for slice in data.chunks(chunk_size) {
            target.write_all(slice);
            loop {
                match target.process_many_raw(&mut rec_ptrs) {
                    ProcessResult::ReadMore(_) => break,
                    ProcessResult::Record(count) => {
                        assert!(count > 0);
                        assert!(count <= batch_size);
                        for rec_ptr in &rec_ptrs[..count] {
                            // SAFETY: `count` pointers were populated by the call above and
                            // the buffers haven't been mutated since
                            let header = unsafe { &*rec_ptr.assume_init() };
                            assert_eq!(
                                header.length as usize * v3::RecordHeader::LENGTH_MULTIPLIER,
                                expected_size
                            );
                        }
                        rec_count += count;
                    }
                    ProcessResult::Metadata(_) => panic!("metadata was skipped"),
                    ProcessResult::Err(error) => panic!("unexpected error {error}"),
                }
            }
        }
        assert_eq!(rec_count, REC_COUNT);
    }

    #[rstest]
    fn test_process_many_raw_v4(
        #[values(1, 2, 3, v4::DBN_VERSION)] input_version: u8,
        #[values(7, 16_384)] chunk_size: usize,
        #[values(1, 32, 512)] batch_size: usize,
    ) {
        const REC_COUNT: usize = 1_000;
        let mut data = Vec::new();
        let expected_size = if input_version == v4::DBN_VERSION {
            for i in 0..REC_COUNT {
                data.extend_from_slice(v4_trade(i as u64).as_ref());
            }
            size_of::<v4::TradeMsg>()
        } else {
            let mut encoder = DbnRecordEncoder::new(&mut data);
            for _ in 0..REC_COUNT {
                encoder.encode_record(&TradeMsg::default()).unwrap();
            }
            // Fields version 4 dropped become extension fields
            crate::layout::upgrade_layout(false, None)
                .record_layout(v4::rtype::MBP_0)
                .unwrap()
                .record_size() as usize
        };
        let mut target = DbnFsm::builder()
            .header::<v4::RecordHeader>()
            .skip_metadata(true)
            .input_dbn_version(Some(input_version))
            .unwrap()
            .build()
            .unwrap();
        let mut rec_ptrs = vec![MaybeUninit::uninit(); batch_size];
        let mut rec_count = 0;
        for slice in data.chunks(chunk_size) {
            target.write_all(slice);
            loop {
                match target.process_many_raw(&mut rec_ptrs) {
                    ProcessResult::ReadMore(_) => break,
                    ProcessResult::Record(count) => {
                        assert!(count > 0);
                        assert!(count <= batch_size);
                        for rec_ptr in &rec_ptrs[..count] {
                            // SAFETY: `count` pointers were populated by the call above and
                            // the buffers haven't been mutated since
                            let header = unsafe { &*rec_ptr.assume_init() };
                            assert_eq!(header.rtype, v4::rtype::MBP_0);
                            assert_eq!(header.record_size(), expected_size);
                        }
                        rec_count += count;
                    }
                    ProcessResult::Metadata(_) => panic!("metadata was skipped"),
                    ProcessResult::Err(error) => panic!("unexpected error {error}"),
                }
            }
        }
        assert_eq!(rec_count, REC_COUNT);
    }

    #[test]
    fn test_process_multiple_returns_read_more_without_a_complete_record() {
        let mut data = Vec::new();
        DbnRecordEncoder::new(&mut data)
            .encode_record(&TradeMsg::default())
            .unwrap();
        let mut target = DbnFsm::builder()
            .skip_metadata(true)
            .input_dbn_version(Some(crate::DBN_VERSION))
            .unwrap()
            .upgrade_policy(VersionUpgradePolicy::AsIs)
            .build()
            .unwrap();

        let mut slice_buf = [const { None }; 4];
        assert!(matches!(
            target.process_many(&mut slice_buf),
            ProcessResult::ReadMore(n) if n == HEADER_LEN
        ));
        let mut vec_buf = Vec::new();
        assert!(matches!(
            target.process_all(&mut vec_buf, None),
            ProcessResult::ReadMore(n) if n == HEADER_LEN
        ));

        target.write_all(&data[..data.len() - 4]);
        let mut slice_buf = [const { None }; 4];
        assert!(matches!(
            target.process_many(&mut slice_buf),
            ProcessResult::ReadMore(4)
        ));

        target.write_all(&data[data.len() - 4..]);
        let mut slice_buf = [const { None }; 4];
        assert!(matches!(
            target.process_many(&mut slice_buf),
            ProcessResult::Record(recs) if recs.len() == 1
        ));
    }

    fn no_metadata_fsm() -> DbnFsm {
        DbnFsm::builder()
            .skip_metadata(true)
            .input_dbn_version(Some(DBN_VERSION))
            .unwrap()
            .upgrade_policy(VersionUpgradePolicy::AsIs)
            .build()
            .unwrap()
    }

    #[test]
    fn test_process_batch_matches_process() {
        const REC_COUNT: u32 = 40;
        let mut data = Vec::new();
        let mut trade = TradeMsg::default();
        let mut encoder = DbnRecordEncoder::new(&mut data);
        for instrument_id in 1..=REC_COUNT {
            trade.hd.instrument_id = instrument_id;
            encoder.encode_record(&trade).unwrap();
        }

        let mut batched = no_metadata_fsm();
        batched.write_all(&data);
        let mut batched_ids = Vec::new();
        loop {
            if batched.has_buffered_record() {
                let rec = batched.next_buffered_record().unwrap();
                batched_ids.push(rec.header().instrument_id);
                continue;
            }
            match batched.process_batch() {
                ProcessResult::Record(count) => {
                    assert!((1..=BATCH_LEN).contains(&count));
                }
                ProcessResult::ReadMore(_) => break,
                res => panic!("unexpected {res:?}"),
            }
        }

        let mut single = no_metadata_fsm();
        single.write_all(&data);
        let mut single_ids = Vec::new();
        loop {
            match single.process() {
                ProcessResult::Record(()) => {
                    single_ids.push(single.last_record().unwrap().header().instrument_id);
                }
                ProcessResult::ReadMore(_) => break,
                res => panic!("unexpected {res:?}"),
            }
        }

        assert_eq!(batched_ids.len(), REC_COUNT as usize);
        assert_eq!(batched_ids, single_ids);
    }

    #[test]
    fn test_process_batch_upgrades_records() {
        let mut data = Vec::new();
        let mut encoder = DbnRecordEncoder::new(&mut data);
        for _ in 0..3 {
            encoder
                .encode_record(&v1::InstrumentDefMsg::default())
                .unwrap();
        }
        let mut target = DbnFsm::builder()
            .skip_metadata(true)
            .input_dbn_version(Some(1))
            .unwrap()
            .upgrade_policy(VersionUpgradePolicy::UpgradeToV3)
            .build()
            .unwrap();
        target.write_all(&data);

        let mut count = 0;
        loop {
            if target.has_buffered_record() {
                let rec = target.next_buffered_record().unwrap();
                assert!(rec.get::<v3::InstrumentDefMsg>().is_some());
                count += 1;
                continue;
            }
            match target.process_batch() {
                // Upgraded records go through the compat buffer one at a time
                ProcessResult::Record(count) => assert_eq!(count, 1),
                ProcessResult::ReadMore(_) => break,
                res => panic!("unexpected {res:?}"),
            }
        }
        assert_eq!(count, 3);
    }

    #[test]
    fn test_processing_one_record_keeps_undrained_batch_records() {
        let data = two_trades();
        let mut target = no_metadata_fsm();
        target.write_all(&data);
        assert!(matches!(target.process_batch(), ProcessResult::Record(2)));
        assert_eq!(instrument_id(target.next_buffered_record().unwrap()), 1);

        // `process` consumes only through the record the caller took
        assert!(matches!(target.process(), ProcessResult::Record(())));
        assert_eq!(instrument_id(target.last_record().unwrap()), 2);
    }

    #[test]
    fn test_buffering_more_data_keeps_undrained_batch_records() {
        let data = two_trades();
        let mut target = no_metadata_fsm();
        target.write_all(&data);
        assert!(matches!(target.process_batch(), ProcessResult::Record(2)));
        assert_eq!(instrument_id(target.next_buffered_record().unwrap()), 1);
        assert!(target.has_buffered_record());

        // The batch holds offsets into the read buffer, which this may shift, but the
        // record the caller hasn't taken is decoded again
        target.write_all(&data);
        assert!(!target.has_buffered_record());
        assert!(matches!(target.process_batch(), ProcessResult::Record(3)));
        assert_eq!(instrument_id(target.next_buffered_record().unwrap()), 2);
    }

    fn instrument_id(rec: RecordRef) -> u32 {
        rec.header().instrument_id
    }

    fn two_trades() -> Vec<u8> {
        let mut data = Vec::new();
        let mut trade = TradeMsg::default();
        let mut encoder = DbnRecordEncoder::new(&mut data);
        for instrument_id in 1..=2 {
            trade.hd.instrument_id = instrument_id;
            encoder.encode_record(&trade).unwrap();
        }
        data
    }

    fn three_trades_then_invalid_record() -> Vec<u8> {
        const LENGTH_BYTE_SHORTER_THAN_HEADER: u8 =
            (HEADER_LEN / v3::RecordHeader::LENGTH_MULTIPLIER) as u8 - 1;
        let mut data = Vec::new();
        let mut trade = TradeMsg::default();
        let mut encoder = DbnRecordEncoder::new(&mut data);
        for instrument_id in 1..=3 {
            trade.hd.instrument_id = instrument_id;
            encoder.encode_record(&trade).unwrap();
        }
        data.extend_from_slice(&[LENGTH_BYTE_SHORTER_THAN_HEADER; HEADER_LEN]);
        data
    }

    #[test]
    fn test_process_all_delivers_records_before_error() {
        let data = three_trades_then_invalid_record();
        let mut target = no_metadata_fsm();
        target.write_all(&data);

        let instrument_ids = {
            let mut recs = Vec::new();
            assert!(matches!(
                target.process_all(&mut recs, None),
                ProcessResult::Record(3)
            ));
            recs.iter()
                .map(|rec| rec.header().instrument_id)
                .collect::<Vec<_>>()
        };
        assert_eq!(instrument_ids, vec![1, 2, 3]);
        assert!(matches!(
            target.process_all(&mut Vec::new(), None),
            ProcessResult::Err(_)
        ));
        assert!(
            matches!(
                target.process_all(&mut Vec::new(), None),
                ProcessResult::Err(_)
            ),
            "the invalid record stays buffered, so the error repeats"
        );
    }

    #[test]
    fn test_process_many_delivers_records_before_error() {
        let data = three_trades_then_invalid_record();
        let mut target = no_metadata_fsm();
        target.write_all(&data);

        let instrument_ids = {
            let mut slice_buf = [const { None }; 8];
            let ProcessResult::Record(recs) = target.process_many(&mut slice_buf) else {
                panic!("expected the records decoded before the invalid one");
            };
            recs.iter()
                .map(|rec| rec.header().instrument_id)
                .collect::<Vec<_>>()
        };
        assert_eq!(instrument_ids, vec![1, 2, 3]);
        let mut slice_buf = [const { None }; 8];
        assert!(matches!(
            target.process_many(&mut slice_buf),
            ProcessResult::Err(_)
        ));
        let mut slice_buf = [const { None }; 8];
        assert!(
            matches!(target.process_many(&mut slice_buf), ProcessResult::Err(_)),
            "the invalid record stays buffered, so the error repeats"
        );
    }

    #[test]
    fn test_process_multiple_short_tail_matches_process() {
        let mut data = Vec::new();
        DbnRecordEncoder::new(&mut data)
            .encode_record(&TradeMsg::default())
            .unwrap();
        data.extend_from_slice(&[0; 3]);

        let mut batched = no_metadata_fsm();
        batched.write_all(&data);
        {
            let mut recs = Vec::new();
            assert!(matches!(
                batched.process_all(&mut recs, None),
                ProcessResult::Record(1)
            ));
        }
        let batched_tail = batched.process_all(&mut Vec::new(), None);

        let mut single = no_metadata_fsm();
        single.write_all(&data);
        assert!(matches!(single.process(), ProcessResult::Record(())));
        let single_tail = single.process();

        assert!(matches!(
            (batched_tail, single_tail),
            (ProcessResult::ReadMore(batched), ProcessResult::ReadMore(single))
                if batched == single && batched == HEADER_LEN - 3
        ));
    }

    #[rstest]
    fn test_process_multiple_upgrades_record_that_fills_compat_buffer(
        #[values(0, MAX_RECORD_LEN)] compat_size: usize,
    ) {
        assert_eq!(size_of::<WithTsOut<v3::InstrumentDefMsg>>(), MAX_RECORD_LEN);
        let mut data = Vec::new();
        DbnRecordEncoder::new(&mut data)
            .encode_record(&WithTsOut::new(v1::InstrumentDefMsg::default(), 1))
            .unwrap();
        let mut target = DbnFsm::builder()
            .compat_size(compat_size)
            .skip_metadata(true)
            .input_dbn_version(Some(1))
            .unwrap()
            .upgrade_policy(VersionUpgradePolicy::UpgradeToV3)
            .ts_out(true)
            .build()
            .unwrap();
        target.write_all(&data);

        let mut recs = Vec::new();
        assert!(matches!(
            target.process_all(&mut recs, None),
            ProcessResult::Record(1)
        ));
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].record_size(), MAX_RECORD_LEN);
    }

    #[rstest]
    fn test_decode_ts_out_set_in_metadata() -> crate::Result<()> {
        let metadata = Metadata::builder()
            .schema(None)
            .start(1)
            .end(None)
            .dataset(Dataset::IfusImpact)
            .ts_out(true)
            .stype_in(None)
            .stype_out(SType::InstrumentId)
            .build();
        let mut buf = Vec::new();
        let mut encoder = DbnEncoder::new(&mut buf, &metadata)?;
        encoder.encode_record(&WithTsOut::new(SystemMsg::heartbeat(2), 2))?;

        let mut target = DbnFsm::default();
        // false by default
        assert!(!target.ts_out);
        target.write_all(&buf);
        let metadata_res = target.process();
        assert!(matches!(metadata_res, ProcessResult::Metadata(metadata) if metadata.ts_out));
        assert!(target.ts_out);
        let record_res = target.process();
        assert!(matches!(record_res, ProcessResult::Record(())));
        assert_eq!(
            target
                .last_record()
                .unwrap()
                .try_get::<WithTsOut<SystemMsg>>()?
                .ts_out,
            2
        );
        Ok(())
    }

    #[rstest]
    #[case::v1_def(
        crate::rtype::INSTRUMENT_DEF,
        Some(1),
        VersionUpgradePolicy::UpgradeToV3
    )]
    #[case::v1_def_to_v2(
        crate::rtype::INSTRUMENT_DEF,
        Some(1),
        VersionUpgradePolicy::UpgradeToV2
    )]
    #[case::v2_def(
        crate::rtype::INSTRUMENT_DEF,
        Some(2),
        VersionUpgradePolicy::UpgradeToV3
    )]
    #[case::v1_stat(crate::rtype::STATISTICS, Some(1), VersionUpgradePolicy::UpgradeToV3)]
    #[case::v1_symbol_mapping(
        crate::rtype::SYMBOL_MAPPING,
        Some(1),
        VersionUpgradePolicy::UpgradeToV3
    )]
    #[case::v1_error(crate::rtype::ERROR, Some(1), VersionUpgradePolicy::UpgradeToV3)]
    #[case::v1_system(crate::rtype::SYSTEM, Some(1), VersionUpgradePolicy::UpgradeToV3)]
    #[case::detected_def(crate::rtype::INSTRUMENT_DEF, None, VersionUpgradePolicy::UpgradeToV3)]
    fn test_upgrade_undersized_record_returns_error(
        #[case] rtype: u8,
        #[case] input_version: Option<u8>,
        #[case] upgrade_policy: VersionUpgradePolicy,
        #[values(false, true)] ts_out: bool,
    ) {
        let mut header = [0; HEADER_LEN];
        header[0] = 4;
        header[1] = rtype;
        let mut target = DbnFsm::builder()
            .skip_metadata(true)
            .input_dbn_version(input_version)
            .unwrap()
            .upgrade_policy(upgrade_policy)
            .ts_out(ts_out)
            .build()
            .unwrap();
        target.write_all(&header);
        assert!(matches!(target.process(), ProcessResult::Err(_)));
    }

    #[rstest]
    fn test_upgrade_symbol_mapping_ts_out(
        #[values(None, Some(DbnVersion(1)))] mut input_dbn_version: Option<DbnVersion>,
    ) -> crate::Result<()> {
        let orig = WithTsOut::new(
            v1::SymbolMappingMsg::new(1, 2, "ES.c.0", "ESH4", 0, 0)?,
            OffsetDateTime::now_utc().unix_timestamp_nanos() as u64,
        );
        let mut compat_buffer = [0; MAX_RECORD_LEN];
        let (rem_compat, res) = unsafe {
            DbnFsm::upgrade_record(
                &mut input_dbn_version,
                VersionUpgradePolicy::UpgradeToV2,
                true,
                orig.as_ref(),
                &mut compat_buffer,
            )
        }?;
        assert_eq!(input_dbn_version, Some(DbnVersion(1)));
        let res = res.unwrap();
        assert_eq!(
            rem_compat.len(),
            MAX_RECORD_LEN - size_of::<WithTsOut<v2::SymbolMappingMsg>>()
        );
        assert_eq!(rem_compat.len(), MAX_RECORD_LEN - res.record_size());
        let upgraded = res.get::<WithTsOut<v2::SymbolMappingMsg>>().unwrap();
        assert_eq!(orig.ts_out, upgraded.ts_out);
        assert_eq!(orig.rec.stype_in_symbol()?, upgraded.rec.stype_in_symbol()?);
        assert_eq!(
            orig.rec.stype_out_symbol()?,
            upgraded.rec.stype_out_symbol()?
        );
        assert_eq!(upgraded.record_size(), size_of_val(upgraded));
        // used compat buffer
        assert!(std::ptr::addr_eq(&upgraded.rec.hd, compat_buffer.as_ptr()));
        Ok(())
    }

    #[test]
    fn test_upgrade_mbp1_ts_out() -> crate::Result<()> {
        let rec = Mbp1Msg {
            price: 1_250_000_000,
            side: b'A' as c_char,
            ..Mbp1Msg::default()
        };
        let orig = WithTsOut::new(rec, OffsetDateTime::now_utc().unix_timestamp_nanos() as u64);
        let mut compat_buffer = [0; MAX_RECORD_LEN];
        let mut input_dbn_version = Some(DbnVersion(1));
        let (rem_compat, res) = unsafe {
            DbnFsm::upgrade_record(
                &mut input_dbn_version,
                VersionUpgradePolicy::UpgradeToV2,
                true,
                orig.as_ref(),
                &mut compat_buffer,
            )
        }?;
        assert_eq!(input_dbn_version, Some(DbnVersion(1)));
        let res = res.unwrap();
        // Unchanged
        assert_eq!(rem_compat.len(), MAX_RECORD_LEN);
        let upgraded = res.get::<WithTsOut<Mbp1Msg>>().unwrap();
        // compat buffer unused and pointer unchanged
        assert!(std::ptr::eq(&orig.rec.hd, &upgraded.rec.hd));
        Ok(())
    }

    #[rstest]
    #[case::v1_def(
        v1::InstrumentDefMsg::default(),
        Some(DbnVersion(1)),
        VersionUpgradePolicy::UpgradeToV3
    )]
    #[case::v1_def(
        v1::InstrumentDefMsg::default(),
        Some(DbnVersion(1)),
        VersionUpgradePolicy::UpgradeToV2
    )]
    #[case::v2_def(
        v2::InstrumentDefMsg::default(),
        Some(DbnVersion(2)),
        VersionUpgradePolicy::UpgradeToV3
    )]
    #[case::stat(v2::StatMsg::default(), None, VersionUpgradePolicy::UpgradeToV3)]
    #[case::error(
        v1::ErrorMsg::default(),
        Some(DbnVersion(1)),
        VersionUpgradePolicy::UpgradeToV2
    )]
    #[case::error(
        v1::ErrorMsg::default(),
        Some(DbnVersion(1)),
        VersionUpgradePolicy::UpgradeToV3
    )]
    fn test_upgrade_record_detect_version<R: DbnEncodable>(
        #[case] rec: R,
        #[case] exp_ver: Option<DbnVersion>,
        #[case] upgrade_policy: VersionUpgradePolicy,
    ) {
        // Use u64 arrays to guarantee 8-byte alignment for RecordRef
        let mut buf_storage = [0u64; MAX_RECORD_LEN / 8];
        let buf_bytes: &mut [u8] = unsafe {
            std::slice::from_raw_parts_mut(buf_storage.as_mut_ptr().cast::<u8>(), MAX_RECORD_LEN)
        };
        let mut cursor = std::io::Cursor::new(&mut *buf_bytes);
        let mut encoder = DbnRecordEncoder::new(&mut cursor);
        encoder.encode_record(&rec).unwrap();
        let written = cursor.position() as usize;
        let buf = &buf_bytes[..written];

        let mut compat_storage = [0u64; MAX_RECORD_LEN / 8];
        let compat_buf: &mut [u8] = unsafe {
            std::slice::from_raw_parts_mut(compat_storage.as_mut_ptr().cast::<u8>(), MAX_RECORD_LEN)
        };
        let mut ver = None;
        let (rem_compat, rec) = unsafe {
            DbnFsm::upgrade_record_detect_version(&mut ver, upgrade_policy, false, buf, compat_buf)
        }
        .unwrap();
        assert!(rem_compat.len() < MAX_RECORD_LEN - size_of::<R>());
        assert!(rec.is_some());
        let rec = rec.unwrap();
        assert!(rec.record_size() > size_of::<R>());
        assert_eq!(ver, exp_ver);
    }

    /// After `skip()` advances the read position, `space()` must reclaim the
    /// consumed prefix and the decoder must be ready to process the tail.
    #[test]
    fn test_skip_reclaims_prefix_for_next_read() {
        let rec_size = size_of::<TradeMsg>();
        // Smallest buffer `space()` can uphold its invariant with.
        let buf_size = MAX_RECORD_LEN;
        let n_records = buf_size / rec_size;
        let mut fsm = DbnFsm::builder()
            .buffer_size(buf_size)
            .skip_metadata(true)
            .input_dbn_version(Some(DBN_VERSION))
            .unwrap()
            .build()
            .unwrap();

        let rec = TradeMsg::default();
        for _ in 0..n_records {
            fsm.write_all(rec.as_ref());
        }
        fsm.skip(rec_size * (n_records - 1));

        let space_len = fsm.space().len();
        assert!(
            space_len >= rec_size,
            "space() returned {space_len} bytes after skip, expected >= {rec_size}",
        );
        // Remaining record is still decodable; decoder is not wedged.
        assert!(matches!(fsm.process(), ProcessResult::Record(())));
    }

    const FULL_BUFFER_RECORDS: u32 = 64;

    fn trade(instrument_id: u32) -> TradeMsg {
        let mut trade = TradeMsg::default();
        trade.hd.instrument_id = instrument_id;
        trade
    }

    /// Returns an FSM whose buffer is full of trades with instrument IDs
    /// `1..=FULL_BUFFER_RECORDS`.
    fn full_buffer_fsm() -> DbnFsm {
        let mut fsm = DbnFsm::builder()
            .buffer_size(FULL_BUFFER_RECORDS as usize * size_of::<TradeMsg>())
            .skip_metadata(true)
            .input_dbn_version(Some(DBN_VERSION))
            .unwrap()
            .build()
            .unwrap();
        for id in 1..=FULL_BUFFER_RECORDS {
            fsm.write_all(trade(id).as_ref());
        }
        assert_eq!(fsm.buffer.available_space(), 0);
        fsm
    }

    /// Writes `trade` through `space()` and `fill()`.
    fn fill_trade(fsm: &mut DbnFsm, trade: &TradeMsg) {
        let len = size_of::<TradeMsg>();
        let space = fsm.space();
        assert!(space.len() >= len, "space() returned {} bytes", space.len());
        space[..len].copy_from_slice(trade.as_ref());
        fsm.fill(len);
    }

    fn drain_ids(fsm: &mut DbnFsm) -> Vec<u32> {
        let mut ids = Vec::new();
        loop {
            match fsm.process() {
                ProcessResult::Record(()) => ids.push(instrument_id(fsm.last_record().unwrap())),
                ProcessResult::ReadMore(_) => return ids,
                res => panic!("unexpected {res:?}"),
            }
        }
    }

    #[test]
    fn test_space_reclaims_partially_drained_batch() {
        let mut fsm = full_buffer_fsm();
        let capacity = fsm.buffer.capacity();
        let mut ids = Vec::new();
        // Take one record of each batch, then refill the space it freed
        for id in 1..=FULL_BUFFER_RECORDS {
            assert!(matches!(fsm.process_batch(), ProcessResult::Record(_)));
            ids.push(instrument_id(fsm.next_buffered_record().unwrap()));
            fill_trade(&mut fsm, &trade(FULL_BUFFER_RECORDS + id));
        }
        ids.extend(drain_ids(&mut fsm));
        assert_eq!(ids, (1..=2 * FULL_BUFFER_RECORDS).collect::<Vec<_>>());
        assert_eq!(fsm.buffer.capacity(), capacity);
    }

    #[test]
    fn test_space_grows_when_full_of_undecoded_records() {
        let mut fsm = full_buffer_fsm();
        let capacity = fsm.buffer.capacity();
        fill_trade(&mut fsm, &trade(FULL_BUFFER_RECORDS + 1));
        assert!(fsm.buffer.capacity() > capacity);
        assert_eq!(
            drain_ids(&mut fsm),
            (1..=FULL_BUFFER_RECORDS + 1).collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_write_all_reclaims_drained_batch() {
        let mut fsm = full_buffer_fsm();
        let capacity = fsm.buffer.capacity();
        let ProcessResult::Record(count) = fsm.process_batch() else {
            panic!("expected a batch");
        };
        let mut ids = Vec::new();
        while let Some(rec) = fsm.next_buffered_record() {
            ids.push(instrument_id(rec));
        }
        for id in 1..=count as u32 {
            fsm.write_all(trade(FULL_BUFFER_RECORDS + id).as_ref());
        }
        ids.extend(drain_ids(&mut fsm));
        assert_eq!(
            ids,
            (1..=FULL_BUFFER_RECORDS + count as u32).collect::<Vec<_>>()
        );
        assert_eq!(fsm.buffer.capacity(), capacity);
    }

    #[test]
    fn test_space_ends_last_record() {
        let mut fsm = no_metadata_fsm();
        fsm.write_all(&two_trades());
        assert!(matches!(fsm.process(), ProcessResult::Record(())));
        assert_eq!(instrument_id(fsm.last_record().unwrap()), 1);
        fsm.space();
        assert!(fsm.last_record().is_none());
        assert!(matches!(fsm.process(), ProcessResult::Record(())));
        assert_eq!(instrument_id(fsm.last_record().unwrap()), 2);
    }

    #[test]
    fn test_space_keeps_undrained_batch_records() {
        let mut fsm = no_metadata_fsm();
        fsm.write_all(&two_trades());
        assert!(matches!(fsm.process_batch(), ProcessResult::Record(2)));
        assert_eq!(instrument_id(fsm.next_buffered_record().unwrap()), 1);
        fsm.space();
        assert!(!fsm.has_buffered_record());
        assert!(matches!(fsm.process_batch(), ProcessResult::Record(1)));
        assert_eq!(instrument_id(fsm.next_buffered_record().unwrap()), 2);
    }

    /// Streams metadata and records through `space()` alone, starting from buffers
    /// smaller than the prelude, a record, and the metadata.
    #[rstest]
    fn test_space_streams_from_any_buffer_size(
        #[values(0, 8, 40, MAX_RECORD_LEN)] buffer_size: usize,
    ) -> crate::Result<()> {
        const REC_COUNT: u32 = 100;
        let metadata = Metadata::builder()
            .schema(Some(Schema::Trades))
            .dataset(Dataset::XnasItch)
            .start(1)
            .stype_in(None)
            .stype_out(SType::InstrumentId)
            .build();
        let mut stream = Vec::new();
        let mut encoder = DbnEncoder::new(&mut stream, &metadata)?;
        for id in 1..=REC_COUNT {
            encoder.encode_record(&trade(id))?;
        }

        let mut fsm = DbnFsm::builder().buffer_size(buffer_size).build()?;
        let mut src = stream.as_slice();
        let mut has_metadata = false;
        let mut ids = Vec::new();
        loop {
            while let Some(rec) = fsm.next_buffered_record() {
                ids.push(instrument_id(rec));
            }
            match fsm.process_batch() {
                ProcessResult::Record(_) => {}
                ProcessResult::Metadata(_) => has_metadata = true,
                ProcessResult::ReadMore(_) if src.is_empty() => break,
                ProcessResult::ReadMore(_) => {
                    let space = fsm.space();
                    assert!(!space.is_empty());
                    let len = space.len().min(src.len());
                    space[..len].copy_from_slice(&src[..len]);
                    fsm.fill(len);
                    src = &src[len..];
                }
                ProcessResult::Err(err) => return Err(err),
            }
        }
        assert!(has_metadata);
        assert_eq!(ids, (1..=REC_COUNT).collect::<Vec<_>>());
        Ok(())
    }

    /// Repeated upgrades must reuse the compat buffer rather than grow it.
    #[test]
    fn test_compat_buffer_stable_under_upgrades() {
        const N: usize = 16;
        let mut fsm = DbnFsm::builder()
            .skip_metadata(true)
            .input_dbn_version(Some(1))
            .unwrap()
            .upgrade_policy(VersionUpgradePolicy::UpgradeToV3)
            .compat_size(MAX_RECORD_LEN)
            .build()
            .unwrap();

        let rec = v1::InstrumentDefMsg::default();
        for _ in 0..N {
            fsm.write_all(rec.as_ref());
        }

        let mut decoded = 0;
        while matches!(fsm.process(), ProcessResult::Record(())) {
            decoded += 1;
        }
        assert_eq!(decoded, N);
        assert_eq!(
            fsm.compat_buffer.capacity(),
            MAX_RECORD_LEN,
            "compat_buffer must not grow when each upgrade fits in the existing capacity",
        );
    }

    #[rstest]
    #[case::symbols(0)]
    #[case::partial(1)]
    #[case::not_found(2)]
    #[case::mappings(3)]
    fn test_no_count_sizes_an_allocation_on_its_own(#[case] which: usize) -> crate::Result<()> {
        let metadata = Metadata::builder()
            .dataset(Dataset::GlbxMdp3)
            .schema(Some(Schema::Trades))
            .start(1)
            .end(None)
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .build();
        let mut buf = Vec::new();
        DbnEncoder::new(&mut buf, &metadata)?;

        // with every list empty, the four counts sit back to back past `layout_length`
        let counts = crate::METADATA_PRELUDE_LEN + crate::METADATA_FIXED_LEN + size_of::<u32>();
        let at = counts + which * size_of::<u32>();
        assert_eq!(u32::from_le_slice(&buf[at..]), 0, "the list is empty");
        buf[at..at + size_of::<u32>()].copy_from_slice(&u32::MAX.to_le_bytes());

        let mut target = DbnFsm::default();
        target.write_all(&buf);
        assert!(matches!(target.process(), ProcessResult::Err(_)));
        Ok(())
    }

    #[test]
    fn test_a_section_cannot_read_past_the_metadata_length() -> crate::Result<()> {
        let metadata = Metadata::builder()
            .dataset(Dataset::GlbxMdp3)
            .schema(Some(Schema::Trades))
            .start(1)
            .end(None)
            .stype_in(Some(SType::RawSymbol))
            .stype_out(SType::InstrumentId)
            .symbols(vec!["ESH4".to_owned()])
            .build();
        let mut buf = Vec::new();
        let mut encoder = DbnEncoder::new(&mut buf, &metadata)?;
        // enough trailing records that an overstated symbol count would find bytes to read
        for _ in 0..8 {
            encoder.encode_record(&SystemMsg::heartbeat(2))?;
        }
        // the symbols count follows the prelude, the fixed fields, and `layout_length`
        let at = crate::METADATA_PRELUDE_LEN + crate::METADATA_FIXED_LEN + size_of::<u32>();
        assert_eq!(u32::from_le_slice(&buf[at..]), 1, "one symbol was encoded");
        buf[at..at + size_of::<u32>()].copy_from_slice(&9u32.to_le_bytes());

        let mut target = DbnFsm::default();
        target.write_all(&buf);
        assert!(matches!(target.process(), ProcessResult::Err(_)));
        Ok(())
    }

    fn v4_symbology_metadata() -> Metadata {
        let mut metadata = crate::decode::dbn::tests::metadata_v4(Schema::Trades);
        metadata.symbols = vec!["ES.c.0".to_owned(), "SPX".to_owned()];
        metadata.partial = vec!["ESZ6".to_owned()];
        metadata.not_found = vec!["NOPE".to_owned()];
        metadata.intervals = vec![
            SymbolInterval {
                start_ts: 1_771_459_200_000_000_000,
                end_ts: 1_771_511_400_000_000_000,
                instrument_id: 12345,
                stype_in_symbol: "ES.c.0".to_owned(),
                stype_out_symbol: "12345".to_owned(),
            },
            SymbolInterval {
                start_ts: 1_771_511_400_000_000_000,
                end_ts: crate::UNDEF_TIMESTAMP,
                instrument_id: 12346,
                stype_in_symbol: "ES.c.0".to_owned(),
                stype_out_symbol: "12346".to_owned(),
            },
        ];
        metadata
    }

    fn encode_v4_metadata(metadata: &Metadata) -> crate::Result<Vec<u8>> {
        let mut buf = Vec::new();
        DbnMetadataEncoder::new(&mut buf).encode(metadata)?;
        Ok(buf)
    }

    #[rstest]
    fn test_v4_symbology_round_trips(#[values(2, 4_000)] interval_count: u64) -> crate::Result<()> {
        let mut metadata = v4_symbology_metadata();
        let template = metadata.intervals[0].clone();
        metadata.intervals = (0..interval_count)
            .map(|i| SymbolInterval {
                instrument_id: i,
                stype_out_symbol: i.to_string(),
                ..template.clone()
            })
            .collect();
        let mut target = crate::decode::dbn::tests::fsm_v4()?;
        target.write_all(&encode_v4_metadata(&metadata)?);
        let ProcessResult::Metadata(decoded) = target.process() else {
            panic!("expected metadata");
        };
        assert_eq!(decoded, metadata);
        Ok(())
    }

    #[rstest]
    #[case::symbols(0)]
    #[case::partial(1)]
    #[case::not_found(2)]
    #[case::intervals(3)]
    fn test_v4_no_count_sizes_an_allocation_on_its_own(#[case] which: usize) -> crate::Result<()> {
        let metadata = crate::decode::dbn::tests::metadata_v4(Schema::Trades);
        let mut buf = encode_v4_metadata(&metadata)?;
        let layout_len_at = crate::METADATA_PRELUDE_LEN + crate::METADATA_FIXED_LEN;
        let layout_len = u32::from_le_slice(&buf[layout_len_at..]) as usize;
        // with every list empty, the four counts sit back to back past the symbology length
        let counts = layout_len_at + size_of::<u32>() + layout_len + size_of::<u32>();
        let at = counts + which * size_of::<u32>();
        assert_eq!(u32::from_le_slice(&buf[at..]), 0, "the list is empty");
        buf[at..at + size_of::<u32>()].copy_from_slice(&u32::MAX.to_le_bytes());

        let mut target = crate::decode::dbn::tests::fsm_v4()?;
        target.write_all(&buf);
        assert!(matches!(target.process(), ProcessResult::Err(_)));
        Ok(())
    }

    #[test]
    fn test_v4_symbology_must_fill_its_declared_length() -> crate::Result<()> {
        let mut buf = encode_v4_metadata(&v4_symbology_metadata())?;
        let layout_len_at = crate::METADATA_PRELUDE_LEN + crate::METADATA_FIXED_LEN;
        let layout_len = u32::from_le_slice(&buf[layout_len_at..]) as usize;
        let at = layout_len_at + size_of::<u32>() + layout_len;
        let declared = u32::from_le_slice(&buf[at..]);
        buf[at..at + size_of::<u32>()].copy_from_slice(&(declared - 1).to_le_bytes());

        let mut target = crate::decode::dbn::tests::fsm_v4()?;
        target.write_all(&buf);
        assert!(matches!(target.process(), ProcessResult::Err(_)));
        Ok(())
    }

    const UNKNOWN_FRAMING_RTYPE: u16 = 0xF5;

    fn v4_trade(instrument_id: u64) -> v4::TradeMsg {
        v4::TradeMsg {
            hd: v4::RecordHeader::new::<v4::TradeMsg>(
                v4::rtype::MBP_0,
                1,
                instrument_id,
                1_697_240_529_000_000_000,
            ),
            price: 4_500_250_000_000,
            size: 3,
            ..Default::default()
        }
    }

    fn framing_record(rtype: u16, trailer_length: u32) -> Vec<u8> {
        let mut rec = vec![0; v4::RecordHeader::HEADER_LEN + 8];
        rec[..2].copy_from_slice(&8u16.to_le_bytes());
        rec[2..4].copy_from_slice(&rtype.to_le_bytes());
        rec[4..8].copy_from_slice(&trailer_length.to_le_bytes());
        rec.extend((0..trailer_length).map(|i| i as u8));
        rec
    }

    /// Trades 1 to 3 with a framing record before each of the last two.
    fn v4_stream_with_framing(trailer_length: u32) -> (Vec<u8>, Vec<u8>) {
        let framing = framing_record(UNKNOWN_FRAMING_RTYPE, trailer_length);
        let mut stream = Vec::new();
        stream.extend_from_slice(v4_trade(1).as_ref());
        stream.extend_from_slice(&framing);
        stream.extend_from_slice(v4_trade(2).as_ref());
        stream.extend_from_slice(&framing);
        stream.extend_from_slice(v4_trade(3).as_ref());
        (stream, framing)
    }

    fn v4_fsm(buffer_size: usize, skip_framing_records: bool) -> DbnFsm<v4::RecordHeader> {
        DbnFsm::builder()
            .header::<v4::RecordHeader>()
            .skip_metadata(true)
            .input_dbn_version(Some(v4::DBN_VERSION))
            .unwrap()
            .skip_framing_records(skip_framing_records)
            .buffer_size(buffer_size)
            .build()
            .unwrap()
    }

    #[derive(Clone, Copy, Debug)]
    enum ProcessMethod {
        One,
        Batch,
        All,
    }

    /// Feeds `stream` through `space()` and `fill()` `chunk_len` bytes at a time,
    /// returning each decoded record's bytes.
    fn decode_v4_chunked(
        mut fsm: DbnFsm<v4::RecordHeader>,
        method: ProcessMethod,
        stream: &[u8],
        chunk_len: usize,
    ) -> crate::Result<Vec<Vec<u8>>> {
        let mut records = Vec::new();
        let mut rest = stream;
        loop {
            let res = match method {
                ProcessMethod::One => fsm.process().map(|()| {
                    records.push(fsm.last_record().unwrap().as_ref().to_vec());
                }),
                ProcessMethod::Batch => fsm.process_batch().map(|_| {
                    while let Some(rec) = fsm.next_buffered_record() {
                        records.push(rec.as_ref().to_vec());
                    }
                }),
                ProcessMethod::All => {
                    let mut recs = Vec::new();
                    fsm.process_all(&mut recs, None).map(|_| {
                        records.extend(recs.iter().map(|rec| rec.as_ref().to_vec()));
                    })
                }
            };
            match res {
                ProcessResult::Record(()) => {}
                ProcessResult::ReadMore(_) if rest.is_empty() => return Ok(records),
                ProcessResult::ReadMore(_) => {
                    let space = fsm.space();
                    assert!(!space.is_empty(), "no space for the pending record");
                    let nbytes = chunk_len.min(rest.len()).min(space.len());
                    space[..nbytes].copy_from_slice(&rest[..nbytes]);
                    fsm.fill(nbytes);
                    rest = &rest[nbytes..];
                }
                ProcessResult::Err(err) => return Err(err),
                ProcessResult::Metadata(_) => panic!("metadata was skipped"),
            }
        }
    }

    #[rstest]
    fn test_v4_skips_framing_records(
        #[values(ProcessMethod::One, ProcessMethod::Batch, ProcessMethod::All)]
        method: ProcessMethod,
        #[values(usize::MAX, 7)] chunk_len: usize,
        #[values(64, 8_192)] trailer_length: u32,
    ) -> crate::Result<()> {
        let (stream, _) = v4_stream_with_framing(trailer_length);
        let records = decode_v4_chunked(v4_fsm(MAX_RECORD_LEN, true), method, &stream, chunk_len)?;
        let expected: Vec<Vec<u8>> = (1..=3).map(|id| v4_trade(id).as_ref().to_vec()).collect();
        assert_eq!(records, expected);
        Ok(())
    }

    #[rstest]
    fn test_v4_yields_framing_records_with_their_trailer(
        #[values(ProcessMethod::One, ProcessMethod::Batch, ProcessMethod::All)]
        method: ProcessMethod,
        #[values(usize::MAX, 7)] chunk_len: usize,
        #[values(64, 8_192)] trailer_length: u32,
    ) -> crate::Result<()> {
        let (stream, framing) = v4_stream_with_framing(trailer_length);
        let records = decode_v4_chunked(v4_fsm(MAX_RECORD_LEN, false), method, &stream, chunk_len)?;
        let expected = vec![
            v4_trade(1).as_ref().to_vec(),
            framing.clone(),
            v4_trade(2).as_ref().to_vec(),
            framing,
            v4_trade(3).as_ref().to_vec(),
        ];
        assert_eq!(records, expected);
        Ok(())
    }

    #[rstest]
    fn test_v4_framing_trailer_must_be_a_multiple_of_8(
        #[values(true, false)] skip_framing_records: bool,
    ) {
        let mut target = v4_fsm(MAX_RECORD_LEN, skip_framing_records);
        target.write_all(&framing_record(UNKNOWN_FRAMING_RTYPE, 12));
        assert!(matches!(target.process(), ProcessResult::Err(_)));
    }

    #[test]
    fn test_v4_record_length_must_be_a_multiple_of_8() {
        let mut rec = v4::TradeMsg::default().as_ref().to_vec();
        let length = u16::from_le_bytes([rec[0], rec[1]]) + 4;
        rec[..2].copy_from_slice(&length.to_le_bytes());
        rec.extend([0; 4]);
        let mut target = v4_fsm(MAX_RECORD_LEN, true);
        target.write_all(&rec);
        assert!(matches!(target.process(), ProcessResult::Err(_)));
    }

    #[test]
    fn test_v4_framing_record_cut_short_needs_more_data() {
        let mut target = v4_fsm(MAX_RECORD_LEN, true);
        let framing = framing_record(UNKNOWN_FRAMING_RTYPE, 64);
        target.write_all(&framing[..framing.len() - 8]);
        assert!(matches!(target.process(), ProcessResult::ReadMore(8)));
    }

    #[test]
    fn test_v3_framing_range_rtype_is_a_record() {
        let mut rec = v3::TradeMsg::default();
        rec.hd.rtype = UNKNOWN_FRAMING_RTYPE as u8;
        let mut target = DbnFsm::builder()
            .skip_metadata(true)
            .input_dbn_version(Some(3))
            .unwrap()
            .build()
            .unwrap();
        target.write_all(rec.as_ref());
        assert!(matches!(target.process(), ProcessResult::Record(())));
        assert_eq!(target.last_record().unwrap().as_ref(), rec.as_ref());
    }

    #[test]
    fn test_v4_upgrade_builds_one_index() -> crate::Result<()> {
        let metadata = Metadata::builder()
            .schema(Some(Schema::Trades))
            .start(1)
            .end(None)
            .dataset(Dataset::IfusImpact)
            .stype_in(None)
            .stype_out(SType::InstrumentId)
            .build();
        let mut buf = Vec::new();
        DbnEncoder::new(&mut buf, &metadata)?.encode_record(&TradeMsg::default())?;

        let mut target = DbnFsm::builder().header::<v4::RecordHeader>().build()?;
        target.write_all(&buf);
        assert!(matches!(target.process(), ProcessResult::Metadata(_)));
        assert!(
            target.layout_index.is_none(),
            "metadata index skipped while upgrading"
        );
        let upgrade_index = target
            .upgrader
            .as_ref()
            .expect("upgrading to v4")
            .layout_index();
        assert!(Arc::ptr_eq(target.layout_index().unwrap(), upgrade_index));
        assert!(matches!(target.process(), ProcessResult::Record(())));
        target.last_resolved().unwrap()?;
        Ok(())
    }

    #[test]
    fn test_caller_layout_index_survives_setters() -> crate::Result<()> {
        let layout = crate::layout::upgrade_layout(false, Some(Schema::Trades));
        let caller = Arc::new(LayoutIndex::new(&layout, v4::layouts::default_layout())?);
        let mut target = DbnFsm::builder()
            .header::<v4::RecordHeader>()
            .skip_metadata(true)
            .input_dbn_version(Some(v4::DBN_VERSION))?
            .layout_index(caller.clone())
            .build()?;
        target.set_ts_out(true);
        assert!(Arc::ptr_eq(target.layout_index().unwrap(), &caller));

        target.set_input_dbn_version(3)?;
        assert!(
            !Arc::ptr_eq(target.layout_index().unwrap(), &caller),
            "upgrade index applies while upgrading"
        );
        target.set_ts_out(false);
        target.set_input_dbn_version(v4::DBN_VERSION)?;
        assert!(
            Arc::ptr_eq(target.layout_index().unwrap(), &caller),
            "no stale upgrade index"
        );
        Ok(())
    }
}
