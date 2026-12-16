//! Errors of the IPP codec.
//!
//! Every parse path returns `Err` on malformed input. Nothing in this crate
//! panics on untrusted bytes.

use std::fmt;

/// Result alias of this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong while decoding an IPP message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The buffer ended in the middle of a field.
    UnexpectedEof {
        /// What was being read.
        field: &'static str,
    },
    /// A byte that has no meaning in the position it appeared in.
    InvalidTag {
        /// The tag byte.
        tag: u8,
        /// Where it appeared.
        context: &'static str,
    },
    /// A length field that does not fit the type it describes.
    InvalidLength {
        /// Name of the field.
        field: &'static str,
        /// The length that was read.
        len: usize,
        /// The length the syntax requires, if it is fixed.
        expected: Option<usize>,
    },
    /// A string value that is not valid UTF-8.
    InvalidUtf8 {
        /// Name of the attribute.
        attribute: String,
    },
    /// A hard limit of the codec was reached.
    LimitExceeded {
        /// Name of the limit.
        limit: &'static str,
        /// The limit.
        max: usize,
    },
    /// The protocol version is not one this codec accepts.
    UnsupportedVersion {
        /// Major version.
        major: u8,
        /// Minor version.
        minor: u8,
    },
    /// The structure of the message is not valid IPP.
    Malformed {
        /// Why.
        reason: &'static str,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnexpectedEof { field } => {
                write!(f, "unexpected end of input while reading {field}")
            }
            Error::InvalidTag { tag, context } => {
                write!(f, "invalid tag 0x{tag:02x} in {context}")
            }
            Error::InvalidLength {
                field,
                len,
                expected: Some(exp),
            } => write!(f, "invalid length {len} for {field}, expected {exp}"),
            Error::InvalidLength {
                field,
                len,
                expected: None,
            } => write!(f, "invalid length {len} for {field}"),
            Error::InvalidUtf8 { attribute } => {
                write!(f, "value of attribute '{attribute}' is not valid UTF-8")
            }
            Error::LimitExceeded { limit, max } => {
                write!(f, "limit '{limit}' exceeded (max {max})")
            }
            Error::UnsupportedVersion { major, minor } => {
                write!(f, "unsupported IPP version {major}.{minor}")
            }
            Error::Malformed { reason } => write!(f, "malformed IPP message: {reason}"),
        }
    }
}

impl std::error::Error for Error {}
