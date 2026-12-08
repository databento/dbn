use std::fmt;

/// An error kept by the decoder so every later call throws it again.
#[derive(Clone, Debug)]
pub struct DbnError {
    code: &'static str,
    message: String,
}

impl DbnError {
    pub fn bad_argument(message: impl fmt::Display) -> Self {
        Self::new("ERR_DBN_BAD_ARGUMENT", message)
    }

    pub fn decode(message: impl fmt::Display) -> Self {
        Self::new("ERR_DBN_DECODE", message)
    }

    pub fn io(message: impl fmt::Display) -> Self {
        Self::new("ERR_DBN_IO", message)
    }

    /// Converts an error from decoding input. Anything but an I/O error means the
    /// input isn't valid DBN.
    pub fn from_input(err: dbn::Error) -> Self {
        match err {
            dbn::Error::Io { .. } => Self::io(err),
            _ => Self::decode(err),
        }
    }

    pub fn decompress(err: std::io::Error) -> Self {
        Self::io(format!("failed to decompress: {err}"))
    }

    fn new(code: &'static str, message: impl fmt::Display) -> Self {
        Self {
            code,
            message: message.to_string(),
        }
    }
}

impl From<DbnError> for napi::Error<&'static str> {
    fn from(err: DbnError) -> Self {
        napi::Error::new(err.code, err.message)
    }
}

pub type Result<T> = std::result::Result<T, napi::Error<&'static str>>;
