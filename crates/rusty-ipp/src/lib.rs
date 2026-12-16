//! A minimal IPP codec (RFC 8010) for the rusty-printer loopback endpoint.
//!
//! The codec is pure: it encodes and decodes bytes and does no I/O. It covers
//! the subset of RFC 8010 that the loopback endpoint of BLUEPRINT.md §5.5
//! needs, and nothing more.
//!
//! ```
//! use rusty_ipp::{parse_request, Attribute, GroupTag, Value};
//!
//! let bytes = [
//!     0x01, 0x01,             // version 1.1
//!     0x00, 0x0b,             // operation-id: Print-Job
//!     0x00, 0x00, 0x00, 0x01, // request-id
//!     0x01,                   // operation-attributes-tag
//!     0x45, 0x00, 0x0b, b'p', b'r', b'i', b'n', b't', b'e', b'r', b'-', b'u', b'r', b'i',
//!     0x00, 0x1a,
//!     b'h', b't', b't', b'p', b':', b'/', b'/', b'1', b'2', b'7', b'.', b'0', b'.', b'0', b'.', b'1',
//!     b':', b'4', b'7', b'6', b'3', b'3', b'/', b'p', b'/', b'1',
//!     0x03,                   // end-of-attributes-tag
//! ];
//!
//! let (message, rest) = parse_request(&bytes).unwrap();
//! assert!(rest.is_empty());
//! let uri = message.attribute("printer-uri").unwrap().as_str().unwrap();
//! assert_eq!(uri, "http://127.0.0.1:47633/p/1");
//! ```

#![forbid(unsafe_code)]

pub mod encode;
pub mod error;
pub mod limits;
pub mod message;
pub mod parse;
pub mod response;
pub mod tag;
pub mod value;

pub use error::{Error, Result};
pub use message::{Attribute, AttributeGroup, IppMessage, Request, Response};
pub use tag::{GroupTag, ValueTag};
pub use value::{DateTime, LocalizedText, Member, RangeOfInteger, Resolution, Value};

/// Encodes a message into the octets of RFC 8010 §3.1.
pub use encode::encode;

/// Parses an IPP message and returns the rest of the buffer.
pub use parse::parse;

/// Parses an operation request.
pub use parse::parse_request;

/// Parses an operation response.
pub use parse::parse_response;

/// Builds a `successful-ok` response.
pub use response::ok_response;

/// Builds a `successful-ok` response in the given IPP version.
pub use response::ok_response_with_version;

/// Builds a response with a status code other than `successful-ok`.
pub use response::error_response;

/// Builds a response with a status code other than `successful-ok`, in the given
/// IPP version.
pub use response::error_response_with_version;
