//! Attribute values of RFC 8010 §3.5.2 and §3.9.

use crate::error::{Error, Result};
use crate::tag::ValueTag;

/// The `dateTime` value of RFC 2579 `DateAndTime` (11 octets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    /// Year, e.g. 2026.
    pub year: u16,
    /// Month, 1..=12.
    pub month: u8,
    /// Day of the month, 1..=31.
    pub day: u8,
    /// Hour, 0..=23.
    pub hour: u8,
    /// Minute, 0..=59.
    pub minute: u8,
    /// Second, 0..=60.
    pub second: u8,
    /// Fraction of a second in tenths.
    pub deci_seconds: u8,
    /// UTC offset direction: 1 is plus, -1 is minus, 0 is unknown.
    pub utc_direction: i8,
    /// UTC offset hours.
    pub utc_hours: u8,
    /// UTC offset minutes.
    pub utc_minutes: u8,
}

impl DateTime {
    /// The fixed size of the encoding, in octets.
    pub const ENCODED_LEN: usize = 11;

    /// Decodes the 11 octets of a `dateTime` value.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != Self::ENCODED_LEN {
            return Err(Error::InvalidLength {
                field: "dateTime",
                len: bytes.len(),
                expected: Some(Self::ENCODED_LEN),
            });
        }
        Ok(DateTime {
            year: u16::from_be_bytes([bytes[0], bytes[1]]),
            month: bytes[2],
            day: bytes[3],
            hour: bytes[4],
            minute: bytes[5],
            second: bytes[6],
            deci_seconds: bytes[7],
            utc_direction: bytes[8] as i8,
            utc_hours: bytes[9],
            utc_minutes: bytes[10],
        })
    }

    /// Encodes the value into its 11 octets.
    pub fn encode(&self) -> [u8; Self::ENCODED_LEN] {
        let mut out = [0u8; Self::ENCODED_LEN];
        out[0..2].copy_from_slice(&self.year.to_be_bytes());
        out[2] = self.month;
        out[3] = self.day;
        out[4] = self.hour;
        out[5] = self.minute;
        out[6] = self.second;
        out[7] = self.deci_seconds;
        out[8] = self.utc_direction as u8;
        out[9] = self.utc_hours;
        out[10] = self.utc_minutes;
        out
    }
}

/// The `resolution` value: two resolutions and a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution {
    /// Cross-feed direction resolution.
    pub x_res: i32,
    /// Feed direction resolution.
    pub y_res: i32,
    /// Units: 3 = dpi, 4 = dpcm, 5 = dpmm.
    pub units: i8,
}

impl Resolution {
    /// The fixed size of the encoding, in octets.
    pub const ENCODED_LEN: usize = 9;

    /// Decodes the 9 octets of a `resolution` value.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != Self::ENCODED_LEN {
            return Err(Error::InvalidLength {
                field: "resolution",
                len: bytes.len(),
                expected: Some(Self::ENCODED_LEN),
            });
        }
        Ok(Resolution {
            x_res: i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            y_res: i32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            units: bytes[8] as i8,
        })
    }

    /// Encodes the value into its 9 octets.
    pub fn encode(&self) -> [u8; Self::ENCODED_LEN] {
        let mut out = [0u8; Self::ENCODED_LEN];
        out[0..4].copy_from_slice(&self.x_res.to_be_bytes());
        out[4..8].copy_from_slice(&self.y_res.to_be_bytes());
        out[8] = self.units as u8;
        out
    }
}

/// A `rangeOfInteger` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeOfInteger {
    /// Lower bound.
    pub lower: i32,
    /// Upper bound.
    pub upper: i32,
}

impl RangeOfInteger {
    /// The fixed size of the encoding, in octets.
    pub const ENCODED_LEN: usize = 8;

    /// Decodes the 8 octets of a `rangeOfInteger` value.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != Self::ENCODED_LEN {
            return Err(Error::InvalidLength {
                field: "rangeOfInteger",
                len: bytes.len(),
                expected: Some(Self::ENCODED_LEN),
            });
        }
        Ok(RangeOfInteger {
            lower: i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            upper: i32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        })
    }

    /// Encodes the value into its 8 octets.
    pub fn encode(&self) -> [u8; Self::ENCODED_LEN] {
        let mut out = [0u8; Self::ENCODED_LEN];
        out[0..4].copy_from_slice(&self.lower.to_be_bytes());
        out[4..8].copy_from_slice(&self.upper.to_be_bytes());
        out
    }
}

/// A `textWithLanguage` or `nameWithLanguage` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalizedText {
    /// The natural language of the text, e.g. `en-us`.
    pub language: String,
    /// The text itself.
    pub text: String,
}

impl LocalizedText {
    /// Builds a localized text.
    pub fn new(language: impl Into<String>, text: impl Into<String>) -> Self {
        LocalizedText {
            language: language.into(),
            text: text.into(),
        }
    }

    /// The size of the encoding, in octets.
    pub fn encoded_len(&self) -> usize {
        4 + self.language.len() + self.text.len()
    }

    /// Decodes a localized text.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 4 {
            return Err(Error::UnexpectedEof {
                field: "localized text",
            });
        }
        let lang_len = u16::from_be_bytes([bytes[0], bytes[1]]) as usize;
        let text_len = u16::from_be_bytes([bytes[2], bytes[3]]) as usize;
        let expected = 4 + lang_len + text_len;
        if bytes.len() != expected {
            return Err(Error::InvalidLength {
                field: "localized text",
                len: bytes.len(),
                expected: Some(expected),
            });
        }
        let language = std::str::from_utf8(&bytes[4..4 + lang_len])
            .map_err(|_| Error::InvalidUtf8 {
                attribute: "language".to_string(),
            })?
            .to_string();
        let text = std::str::from_utf8(&bytes[4 + lang_len..expected])
            .map_err(|_| Error::InvalidUtf8 {
                attribute: "text".to_string(),
            })?
            .to_string();
        Ok(LocalizedText { language, text })
    }

    /// Encodes the localized text.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.encoded_len());
        out.extend_from_slice(&(self.language.len() as u16).to_be_bytes());
        out.extend_from_slice(&(self.text.len() as u16).to_be_bytes());
        out.extend_from_slice(self.language.as_bytes());
        out.extend_from_slice(self.text.as_bytes());
        out
    }
}

/// One member of a collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Name of the member attribute.
    pub name: String,
    /// Value of the member attribute. More than one value is possible.
    pub values: Vec<Value>,
}

impl Member {
    /// Builds a member with a single value.
    pub fn new(name: impl Into<String>, value: Value) -> Self {
        Member {
            name: name.into(),
            values: vec![value],
        }
    }

    /// Builds a member with several values.
    pub fn many(name: impl Into<String>, values: Vec<Value>) -> Self {
        Member {
            name: name.into(),
            values,
        }
    }
}

/// A value of an attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// `integer` (0x21).
    Integer(i32),
    /// `boolean` (0x22).
    Boolean(bool),
    /// `enum` (0x23).
    Enum(i32),
    /// `octetString` (0x30).
    OctetString(Vec<u8>),
    /// `dateTime` (0x31).
    DateTime(DateTime),
    /// `resolution` (0x32).
    Resolution(Resolution),
    /// `rangeOfInteger` (0x33).
    RangeOfInteger(RangeOfInteger),
    /// `textWithoutLanguage` (0x41).
    Text(String),
    /// `nameWithoutLanguage` (0x42).
    Name(String),
    /// `textWithLanguage` (0x35).
    TextWithLanguage(LocalizedText),
    /// `nameWithLanguage` (0x36).
    NameWithLanguage(LocalizedText),
    /// `keyword` (0x44).
    Keyword(String),
    /// `uri` (0x45).
    Uri(String),
    /// `uriScheme` (0x46).
    UriScheme(String),
    /// `charset` (0x47).
    Charset(String),
    /// `naturalLanguage` (0x48).
    NaturalLanguage(String),
    /// `mimeMediaType` (0x49).
    MimeMediaType(String),
    /// `collection` (0x34/0x37).
    Collection(Vec<Member>),
    /// Out-of-band `unsupported` (0x10).
    Unsupported,
    /// Out-of-band `unknown` (0x12).
    Unknown,
    /// Out-of-band `no-value` (0x13).
    NoValue,
}

impl Value {
    /// The tag this value is encoded with.
    pub fn tag(&self) -> ValueTag {
        match self {
            Value::Integer(_) => ValueTag::Integer,
            Value::Boolean(_) => ValueTag::Boolean,
            Value::Enum(_) => ValueTag::Enum,
            Value::OctetString(_) => ValueTag::OctetString,
            Value::DateTime(_) => ValueTag::DateTime,
            Value::Resolution(_) => ValueTag::Resolution,
            Value::RangeOfInteger(_) => ValueTag::RangeOfInteger,
            Value::Text(_) => ValueTag::TextWithoutLanguage,
            Value::Name(_) => ValueTag::NameWithoutLanguage,
            Value::TextWithLanguage(_) => ValueTag::TextWithLanguage,
            Value::NameWithLanguage(_) => ValueTag::NameWithLanguage,
            Value::Keyword(_) => ValueTag::Keyword,
            Value::Uri(_) => ValueTag::Uri,
            Value::UriScheme(_) => ValueTag::UriScheme,
            Value::Charset(_) => ValueTag::Charset,
            Value::NaturalLanguage(_) => ValueTag::NaturalLanguage,
            Value::MimeMediaType(_) => ValueTag::MimeMediaType,
            Value::Collection(_) => ValueTag::BegCollection,
            Value::Unsupported => ValueTag::Unsupported,
            Value::Unknown => ValueTag::Unknown,
            Value::NoValue => ValueTag::NoValue,
        }
    }

    /// The value as a string, when it is a character-string type.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(s)
            | Value::Name(s)
            | Value::Keyword(s)
            | Value::Uri(s)
            | Value::UriScheme(s)
            | Value::Charset(s)
            | Value::NaturalLanguage(s)
            | Value::MimeMediaType(s) => Some(s.as_str()),
            Value::TextWithLanguage(t) | Value::NameWithLanguage(t) => Some(t.text.as_str()),
            _ => None,
        }
    }

    /// The value as an integer, when it is an `integer` or an `enum`.
    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Value::Integer(v) | Value::Enum(v) => Some(*v),
            _ => None,
        }
    }
}
