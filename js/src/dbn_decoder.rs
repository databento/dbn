use std::{io::Write, mem};

use dbn::{
    decode::{
        dbn::fsm::{DbnFsm, ProcessResult},
        zstd::starts_with_prefix,
    },
    VersionUpgradePolicy,
};
use napi::{
    bindgen_prelude::{BufferSlice, Uint8ArraySlice},
    Env,
};
use napi_derive::napi;
use zstd::stream::{raw, zio};

use crate::{
    error::{DbnError, Result},
    metadata::Metadata,
};

const ZSTD_MAGIC_LEN: usize = 4;
const INPUT_SLICE_LEN: usize = 1 << 20;

/// Options for creating a `DbnDecoder`.
#[napi(object, object_to_js = false)]
#[derive(Default)]
pub struct DbnDecoderOptions {
    /// How to decode records from DBN versions 1 and 2. `"upgradeToV3"` upgrades
    /// them and their metadata to version 3, and `"asIs"` returns them as stored.
    /// Defaults to `"upgradeToV3"`.
    #[napi(ts_type = "'upgradeToV3' | 'asIs'")]
    pub upgrade_policy: Option<String>,
    /// Whether each record ends with a gateway send timestamp. Only used with
    /// `skipMetadata`, otherwise the metadata says. Defaults to `false`.
    pub ts_out: Option<bool>,
    /// The DBN version of the input. Only used with `skipMetadata`, otherwise the
    /// metadata says. Detected from the records when omitted.
    pub input_version: Option<u8>,
    /// Whether the input is a fragment: records with no metadata header. Defaults to
    /// `false`.
    pub skip_metadata: Option<bool>,
}

/// What one call to `write()` decoded.
#[napi(object, object_from_js = false)]
pub struct WriteResult<'env> {
    /// The metadata header, returned once when it's complete.
    pub metadata: Option<Metadata>,
    /// The complete records decoded by this call, one after another. Each record
    /// starts with its header, whose first byte is its length in 32-bit words. Empty
    /// when there are none.
    pub records: BufferSlice<'env>,
    /// The number of records in `records`.
    pub count: u32,
}

#[expect(clippy::large_enum_variant)]
enum State {
    Decoding(Decoding),
    Ended,
    Closed,
    Failed(DbnError),
}

struct Decoding {
    fsm: DbnFsm,
    input: Input,
    records: Vec<u8>,
}

#[derive(Default)]
struct Decoded {
    metadata: Option<Metadata>,
    count: usize,
    error: Option<DbnError>,
}

enum Input {
    Detect(Vec<u8>),
    Uncompressed,
    Zstd(Box<zio::Writer<Vec<u8>, raw::Decoder<'static>>>),
}

/// Decodes DBN. Each call to `write()` returns the records it completed as
/// one buffer. Zstandard-compressed input is detected and decompressed.
#[napi]
pub struct DbnDecoder {
    state: State,
}

#[napi]
impl DbnDecoder {
    /// Creates a decoder. Throws if an option is invalid.
    #[napi(constructor)]
    pub fn new(options: Option<DbnDecoderOptions>) -> Result<Self> {
        let options = options.unwrap_or_default();
        let upgrade_policy = match options.upgrade_policy.as_deref() {
            None | Some("upgradeToV3") => VersionUpgradePolicy::UpgradeToV3,
            Some("asIs") => VersionUpgradePolicy::AsIs,
            Some(other) => {
                return Err(DbnError::bad_argument(format!(
                    "invalid upgradePolicy '{other}', expected 'upgradeToV3' or 'asIs'"
                ))
                .into())
            }
        };
        let fsm = DbnFsm::builder()
            .upgrade_policy(upgrade_policy)
            .ts_out(options.ts_out.unwrap_or(false))
            .skip_metadata(options.skip_metadata.unwrap_or(false))
            .input_dbn_version(options.input_version)
            .and_then(|builder| builder.build())
            .map_err(DbnError::bad_argument)?;
        Ok(Self {
            state: State::Decoding(Decoding {
                fsm,
                input: Input::Detect(Vec::with_capacity(ZSTD_MAGIC_LEN)),
                records: Vec::new(),
            }),
        })
    }

    /// Writes a chunk of input of any size and returns what it completed. Throws if
    /// the input isn't valid DBN or can't be decompressed. Records
    /// decoded before an error are returned first, and the error is thrown by the next
    /// call. Every call after an error throws it again.
    #[napi]
    pub fn write<'env>(
        &mut self,
        env: &'env Env,
        chunk: Uint8ArraySlice,
    ) -> Result<WriteResult<'env>> {
        let decoding = match &mut self.state {
            State::Decoding(decoding) => decoding,
            State::Ended => return Err(DbnError::bad_argument("write() called after end()").into()),
            State::Closed => {
                return Err(DbnError::bad_argument("write() called after close()").into())
            }
            State::Failed(err) => return Err(err.clone().into()),
        };
        let Decoded {
            metadata,
            count,
            error,
        } = decoding.write(&chunk);
        if metadata.is_none() && count == 0 {
            if let Some(err) = error {
                return Err(self.fail(err));
            }
        }
        let records = match BufferSlice::copy_from(env, &decoding.records) {
            Ok(records) => records,
            Err(err) => {
                return Err(self.fail(DbnError::io(format!(
                    "failed to create the records buffer: {err}"
                ))))
            }
        };
        if let Some(err) = error {
            self.state = State::Failed(err);
        }
        Ok(WriteResult {
            metadata,
            records,
            count: count as u32,
        })
    }

    /// Ends the input. Throws if it ended inside the metadata, a record
    /// or a Zstandard frame.
    #[napi]
    pub fn end(&mut self) -> Result<()> {
        match mem::replace(&mut self.state, State::Ended) {
            State::Decoding(decoding) => decoding.finish().map_err(|err| self.fail(err)),
            State::Ended => Ok(()),
            State::Closed => {
                self.state = State::Closed;
                Err(DbnError::bad_argument("end() called after close()").into())
            }
            State::Failed(err) => Err(self.fail(err)),
        }
    }

    /// Frees the decoder's native memory without checking that the input is complete,
    /// for a decoder that won't be used again. Later calls to `write()` and `end()`
    /// throw, unless the input had an error, which they throw instead. Calling it
    /// again does nothing.
    #[napi]
    pub fn close(&mut self) {
        if !matches!(self.state, State::Failed(_)) {
            self.state = State::Closed;
        }
    }
}

impl DbnDecoder {
    fn fail(&mut self, err: DbnError) -> napi::Error<&'static str> {
        self.state = State::Failed(err.clone());
        err.into()
    }
}

impl Decoding {
    fn write(&mut self, chunk: &[u8]) -> Decoded {
        let mut decoded = Decoded::default();
        self.records.clear();
        for slice in chunk.chunks(INPUT_SLICE_LEN) {
            decoded.error = self.write_input(slice).err();
            self.decode(&mut decoded);
            if decoded.error.is_some() {
                break;
            }
        }
        decoded
    }

    fn write_input(&mut self, bytes: &[u8]) -> std::result::Result<(), DbnError> {
        match &mut self.input {
            Input::Detect(pending) => {
                pending.extend_from_slice(bytes);
                if pending.len() >= ZSTD_MAGIC_LEN {
                    let pending = mem::take(pending);
                    self.input = if starts_with_prefix(&pending) {
                        let decoder = raw::Decoder::new().map_err(DbnError::decompress)?;
                        Input::Zstd(Box::new(zio::Writer::new(Vec::new(), decoder)))
                    } else {
                        Input::Uncompressed
                    };
                    self.write_input(&pending)?;
                }
            }
            Input::Uncompressed => self.fsm.write_all(bytes),
            Input::Zstd(writer) => {
                let result = writer.write_all(bytes).and_then(|()| writer.flush());
                let decompressed = writer.writer_mut();
                self.fsm.write_all(decompressed);
                decompressed.clear();
                result.map_err(DbnError::decompress)?;
            }
        }
        Ok(())
    }

    fn decode(&mut self, decoded: &mut Decoded) {
        self.records.reserve(self.fsm.data().len());
        loop {
            match self.fsm.process_batch() {
                ProcessResult::ReadMore(_) => break,
                ProcessResult::Metadata(metadata) => {
                    decoded.metadata = Some(Metadata::from(metadata))
                }
                ProcessResult::Record(n) => {
                    while let Some(rec) = self.fsm.next_buffered_record() {
                        self.records.extend_from_slice(rec.as_ref());
                    }
                    decoded.count += n;
                }
                ProcessResult::Err(err) => {
                    decoded.error = Some(DbnError::from_input(err));
                    break;
                }
            }
        }
    }

    fn finish(self) -> std::result::Result<(), DbnError> {
        let pending = match self.input {
            Input::Detect(pending) => pending.len(),
            Input::Uncompressed => 0,
            Input::Zstd(mut writer) => {
                writer.finish().map_err(DbnError::decompress)?;
                0
            }
        };
        let trailing = pending + self.fsm.data().len();
        if !self.fsm.has_decoded_metadata() {
            return Err(DbnError::decode(format!(
                "input ended before its metadata was complete ({trailing} bytes)"
            )));
        }
        if trailing > 0 {
            return Err(DbnError::decode(format!(
                "input ended inside a record ({trailing} trailing bytes)"
            )));
        }
        Ok(())
    }
}
