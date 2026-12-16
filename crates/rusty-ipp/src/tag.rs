//! Tag values of RFC 8010 §3.5.

use crate::error::{Error, Result};

/// A delimiter tag: it starts an attribute group (RFC 8010 §3.5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupTag {
    /// 0x00, reserved.
    Reserved,
    /// 0x01, operation attributes.
    Operation,
    /// 0x02, job attributes.
    Job,
    /// 0x04, printer attributes.
    Printer,
    /// 0x05, unsupported attributes.
    Unsupported,
    /// 0x06..=0x0f, a group tag reserved for a future extension.
    Future(u8),
}

impl GroupTag {
    /// Decodes a delimiter tag byte.
    pub fn from_byte(byte: u8) -> Result<Self> {
        match byte {
            0x00 => Ok(GroupTag::Reserved),
            0x01 => Ok(GroupTag::Operation),
            0x02 => Ok(GroupTag::Job),
            0x04 => Ok(GroupTag::Printer),
            0x05 => Ok(GroupTag::Unsupported),
            0x06..=0x0f => Ok(GroupTag::Future(byte)),
            other => Err(Error::InvalidTag {
                tag: other,
                context: "attribute group",
            }),
        }
    }

    /// The byte this tag is encoded as.
    pub fn to_byte(self) -> u8 {
        match self {
            GroupTag::Reserved => 0x00,
            GroupTag::Operation => 0x01,
            GroupTag::Job => 0x02,
            GroupTag::Printer => 0x04,
            GroupTag::Unsupported => 0x05,
            GroupTag::Future(byte) => byte,
        }
    }
}

/// A value tag: it states the syntax of an attribute value (RFC 8010 §3.5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueTag {
    /// 0x10, out-of-band `unsupported`.
    Unsupported,
    /// 0x12, out-of-band `unknown`.
    Unknown,
    /// 0x13, out-of-band `no-value`.
    NoValue,
    /// 0x21, `integer`.
    Integer,
    /// 0x22, `boolean`.
    Boolean,
    /// 0x23, `enum`.
    Enum,
    /// 0x30, `octetString`.
    OctetString,
    /// 0x31, `dateTime`.
    DateTime,
    /// 0x32, `resolution`.
    Resolution,
    /// 0x33, `rangeOfInteger`.
    RangeOfInteger,
    /// 0x34, `begCollection`.
    BegCollection,
    /// 0x35, `textWithLanguage`.
    TextWithLanguage,
    /// 0x36, `nameWithLanguage`.
    NameWithLanguage,
    /// 0x37, `endCollection`.
    EndCollection,
    /// 0x41, `textWithoutLanguage`.
    TextWithoutLanguage,
    /// 0x42, `nameWithoutLanguage`.
    NameWithoutLanguage,
    /// 0x44, `keyword`.
    Keyword,
    /// 0x45, `uri`.
    Uri,
    /// 0x46, `uriScheme`.
    UriScheme,
    /// 0x47, `charset`.
    Charset,
    /// 0x48, `naturalLanguage`.
    NaturalLanguage,
    /// 0x49, `mimeMediaType`.
    MimeMediaType,
    /// 0x4a, `memberAttrName`.
    MemberAttrName,
}

impl ValueTag {
    /// Decodes a value tag byte.
    pub fn from_byte(byte: u8) -> Result<Self> {
        match byte {
            0x10 => Ok(ValueTag::Unsupported),
            0x12 => Ok(ValueTag::Unknown),
            0x13 => Ok(ValueTag::NoValue),
            0x21 => Ok(ValueTag::Integer),
            0x22 => Ok(ValueTag::Boolean),
            0x23 => Ok(ValueTag::Enum),
            0x30 => Ok(ValueTag::OctetString),
            0x31 => Ok(ValueTag::DateTime),
            0x32 => Ok(ValueTag::Resolution),
            0x33 => Ok(ValueTag::RangeOfInteger),
            0x34 => Ok(ValueTag::BegCollection),
            0x35 => Ok(ValueTag::TextWithLanguage),
            0x36 => Ok(ValueTag::NameWithLanguage),
            0x37 => Ok(ValueTag::EndCollection),
            0x41 => Ok(ValueTag::TextWithoutLanguage),
            0x42 => Ok(ValueTag::NameWithoutLanguage),
            0x44 => Ok(ValueTag::Keyword),
            0x45 => Ok(ValueTag::Uri),
            0x46 => Ok(ValueTag::UriScheme),
            0x47 => Ok(ValueTag::Charset),
            0x48 => Ok(ValueTag::NaturalLanguage),
            0x49 => Ok(ValueTag::MimeMediaType),
            0x4a => Ok(ValueTag::MemberAttrName),
            other => Err(Error::InvalidTag {
                tag: other,
                context: "attribute value",
            }),
        }
    }

    /// The byte this tag is encoded as.
    pub fn to_byte(self) -> u8 {
        match self {
            ValueTag::Unsupported => 0x10,
            ValueTag::Unknown => 0x12,
            ValueTag::NoValue => 0x13,
            ValueTag::Integer => 0x21,
            ValueTag::Boolean => 0x22,
            ValueTag::Enum => 0x23,
            ValueTag::OctetString => 0x30,
            ValueTag::DateTime => 0x31,
            ValueTag::Resolution => 0x32,
            ValueTag::RangeOfInteger => 0x33,
            ValueTag::BegCollection => 0x34,
            ValueTag::TextWithLanguage => 0x35,
            ValueTag::NameWithLanguage => 0x36,
            ValueTag::EndCollection => 0x37,
            ValueTag::TextWithoutLanguage => 0x41,
            ValueTag::NameWithoutLanguage => 0x42,
            ValueTag::Keyword => 0x44,
            ValueTag::Uri => 0x45,
            ValueTag::UriScheme => 0x46,
            ValueTag::Charset => 0x47,
            ValueTag::NaturalLanguage => 0x48,
            ValueTag::MimeMediaType => 0x49,
            ValueTag::MemberAttrName => 0x4a,
        }
    }

    /// True for the out-of-band tags, whose value must be empty.
    pub fn is_out_of_band(self) -> bool {
        matches!(
            self,
            ValueTag::Unsupported | ValueTag::Unknown | ValueTag::NoValue
        )
    }
}
