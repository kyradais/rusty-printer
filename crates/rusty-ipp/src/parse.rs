//! Parsing of IPP messages (RFC 8010 §3.1).
//!
//! The input is untrusted. Every malformed input returns an `Err`; the
//! parser never panics and never allocates before a limit has been checked.

use crate::error::{Error, Result};
use crate::limits::*;
use crate::message::{Attribute, AttributeGroup, IppMessage, Request, Response};
use crate::tag::{GroupTag, ValueTag};
use crate::value::{DateTime, LocalizedText, Member, RangeOfInteger, Resolution, Value};

/// A cursor over the input bytes.
struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Cursor { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn take(&mut self, count: usize, field: &'static str) -> Result<&'a [u8]> {
        if self.remaining() < count {
            return Err(Error::UnexpectedEof { field });
        }
        let slice = &self.bytes[self.pos..self.pos + count];
        self.pos += count;
        Ok(slice)
    }

    fn u8(&mut self, field: &'static str) -> Result<u8> {
        Ok(self.take(1, field)?[0])
    }

    fn u16(&mut self, field: &'static str) -> Result<u16> {
        let bytes = self.take(2, field)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn i32(&mut self, field: &'static str) -> Result<i32> {
        let bytes = self.take(4, field)?;
        Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}

/// Parses an IPP message.
///
/// Returns the message and the bytes that follow the end-of-attributes tag.
/// Those trailing bytes are the document data of the operation (RFC 8010
/// §3.1.1); their length is decided by the transport, not by the encoding.
///
/// # Which kind of message is this?
///
/// The third field of the encoding is an `operation-id` in a request and a
/// `status-code` in a response, and the two number spaces overlap: the
/// operation ids `0x0001`..`0x0007` are also successful status codes. This
/// function therefore guesses, and the guess is only right for the common
/// cases:
///
/// - `0x0000` is `successful-ok`, and no operation has the id `0x0000`:
///   a response.
/// - every value from `0x0100` up is a status code (the successful
///   sub-statuses start at `0x0100`, the client errors at `0x0400`): a
///   response.
/// - everything else is read as an operation-id: a request.
///
/// A caller that knows the kind of the message must use [`parse_request`] or
/// [`parse_response`] instead. Every side of the protocol knows its own
/// role, so this ambiguity never needs a guess in practice.
pub fn parse(bytes: &[u8]) -> Result<(IppMessage, &[u8])> {
    if bytes.len() < 8 {
        return Err(Error::UnexpectedEof {
            field: "message header",
        });
    }
    let third = u16::from_be_bytes([bytes[2], bytes[3]]);
    if third == 0 || third >= 0x0100 {
        parse_response(bytes)
    } else {
        parse_request(bytes)
    }
}

/// True for the IPP versions this codec speaks.
///
/// IPP 1.0 and 1.1 are RFC 8010. IPP 2.0 is PWG 5100.11 and uses the same
/// encoding of the header, the groups, the attributes and the values, so the
/// codec reads it. Windows sends 2.0 first and falls back to 1.1, so both have
/// to work.
fn is_supported_version(major: u8, minor: u8) -> bool {
    matches!((major, minor), (1, 0) | (1, 1) | (2, 0))
}

/// Parses an operation request.
pub fn parse_request(bytes: &[u8]) -> Result<(IppMessage, &[u8])> {
    let mut cursor = Cursor::new(bytes);
    let major = cursor.u8("version-number")?;
    let minor = cursor.u8("version-number")?;
    if !is_supported_version(major, minor) {
        return Err(Error::UnsupportedVersion { major, minor });
    }
    let operation_id = cursor.u16("operation-id")?;
    let request_id = cursor.i32("request-id")?;
    let (groups, _) = parse_groups(&mut cursor)?;
    let rest = &bytes[cursor.pos..];
    Ok((
        IppMessage::Request(Request {
            version: (major, minor),
            operation_id,
            request_id,
            groups,
            data: Vec::new(),
        }),
        rest,
    ))
}

/// Parses an operation response.
pub fn parse_response(bytes: &[u8]) -> Result<(IppMessage, &[u8])> {
    let mut cursor = Cursor::new(bytes);
    let major = cursor.u8("version-number")?;
    let minor = cursor.u8("version-number")?;
    if !is_supported_version(major, minor) {
        return Err(Error::UnsupportedVersion { major, minor });
    }
    let status_code = cursor.u16("status-code")?;
    let request_id = cursor.i32("request-id")?;
    let (groups, _) = parse_groups(&mut cursor)?;
    let rest = &bytes[cursor.pos..];
    Ok((
        IppMessage::Response(Response {
            version: (major, minor),
            status_code,
            request_id,
            groups,
            data: Vec::new(),
        }),
        rest,
    ))
}

/// Parses the attribute groups up to the end-of-attributes tag.
///
/// Returns the groups and the tag byte that ended them.
fn parse_groups(cursor: &mut Cursor<'_>) -> Result<(Vec<AttributeGroup>, u8)> {
    let mut groups: Vec<AttributeGroup> = Vec::new();
    let mut current: Option<AttributeGroup> = None;

    loop {
        let tag_byte = match cursor.peek() {
            Some(byte) => byte,
            None => {
                return Err(Error::UnexpectedEof {
                    field: "end-of-attributes-tag",
                })
            }
        };

        if tag_byte == crate::encode::END_OF_ATTRIBUTES {
            cursor.u8("end-of-attributes-tag")?;
            if let Some(group) = current.take() {
                groups.push(group);
            }
            if groups.len() > MAX_GROUPS {
                return Err(Error::LimitExceeded {
                    limit: "groups",
                    max: MAX_GROUPS,
                });
            }
            return Ok((groups, tag_byte));
        }

        // A delimiter tag starts a new group.
        if tag_byte <= 0x0f {
            let group_tag = GroupTag::from_byte(tag_byte)?;
            cursor.u8("attribute group tag")?;
            if let Some(group) = current.take() {
                groups.push(group);
            }
            if groups.len() >= MAX_GROUPS {
                return Err(Error::LimitExceeded {
                    limit: "groups",
                    max: MAX_GROUPS,
                });
            }
            current = Some(AttributeGroup::new(group_tag, Vec::new()));
            continue;
        }

        // Otherwise it is a value tag of an attribute in the current group.
        let group = current.as_mut().ok_or(Error::Malformed {
            reason: "an attribute appears before any attribute group",
        })?;
        parse_attribute(cursor, group, 0)?;
    }
}

fn parse_attribute(
    cursor: &mut Cursor<'_>,
    group: &mut AttributeGroup,
    depth: usize,
) -> Result<()> {
    let tag_byte = cursor.u8("value-tag")?;
    let tag = ValueTag::from_byte(tag_byte)?;
    let name_len = cursor.u16("name-length")? as usize;

    if name_len == 0 {
        // An additional value of the attribute before it.
        let attribute = group.attributes.last_mut().ok_or(Error::Malformed {
            reason: "an additional value appears before any attribute",
        })?;
        if attribute.values.len() >= MAX_VALUES_PER_ATTRIBUTE {
            return Err(Error::LimitExceeded {
                limit: "values per attribute",
                max: MAX_VALUES_PER_ATTRIBUTE,
            });
        }
        let value = parse_value(cursor, tag, "", depth)?;
        attribute.values.push(value);
        return Ok(());
    }

    if name_len > MAX_NAME_LEN {
        return Err(Error::LimitExceeded {
            limit: "name length",
            max: MAX_NAME_LEN,
        });
    }
    if group.attributes.len() >= MAX_ATTRIBUTES_PER_GROUP {
        return Err(Error::LimitExceeded {
            limit: "attributes per group",
            max: MAX_ATTRIBUTES_PER_GROUP,
        });
    }

    let name_bytes = cursor.take(name_len, "name")?;
    let name = std::str::from_utf8(name_bytes)
        .map_err(|_| Error::InvalidUtf8 {
            attribute: String::from_utf8_lossy(name_bytes).into_owned(),
        })?
        .to_string();

    let value = if tag == ValueTag::BegCollection {
        parse_collection(cursor, depth)?
    } else {
        parse_value(cursor, tag, &name, depth)?
    };

    group.attributes.push(Attribute {
        name,
        values: vec![value],
    });
    Ok(())
}

fn parse_value(
    cursor: &mut Cursor<'_>,
    tag: ValueTag,
    attribute: &str,
    depth: usize,
) -> Result<Value> {
    if tag.is_out_of_band() {
        let len = cursor.u16("value-length")? as usize;
        if len != 0 {
            return Err(Error::InvalidLength {
                field: "out-of-band value",
                len,
                expected: Some(0),
            });
        }
        return Ok(match tag {
            ValueTag::Unsupported => Value::Unsupported,
            ValueTag::Unknown => Value::Unknown,
            ValueTag::NoValue => Value::NoValue,
            _ => unreachable!("checked by is_out_of_band"),
        });
    }

    let len = cursor.u16("value-length")? as usize;
    if len > MAX_VALUE_LEN {
        return Err(Error::LimitExceeded {
            limit: "value length",
            max: MAX_VALUE_LEN,
        });
    }

    match tag {
        ValueTag::Integer | ValueTag::Enum => {
            if len != 4 {
                return Err(Error::InvalidLength {
                    field: "integer value",
                    len,
                    expected: Some(4),
                });
            }
            let number = cursor.i32("integer value")?;
            Ok(if tag == ValueTag::Integer {
                Value::Integer(number)
            } else {
                Value::Enum(number)
            })
        }
        ValueTag::Boolean => {
            if len != 1 {
                return Err(Error::InvalidLength {
                    field: "boolean value",
                    len,
                    expected: Some(1),
                });
            }
            let byte = cursor.u8("boolean value")?;
            Ok(Value::Boolean(byte != 0))
        }
        ValueTag::OctetString => {
            let bytes = cursor.take(len, "octetString value")?;
            Ok(Value::OctetString(bytes.to_vec()))
        }
        ValueTag::DateTime => {
            let bytes = cursor.take(len, "dateTime value")?;
            Ok(Value::DateTime(DateTime::decode(bytes)?))
        }
        ValueTag::Resolution => {
            let bytes = cursor.take(len, "resolution value")?;
            Ok(Value::Resolution(Resolution::decode(bytes)?))
        }
        ValueTag::RangeOfInteger => {
            let bytes = cursor.take(len, "rangeOfInteger value")?;
            Ok(Value::RangeOfInteger(RangeOfInteger::decode(bytes)?))
        }
        ValueTag::TextWithLanguage => {
            let bytes = cursor.take(len, "textWithLanguage value")?;
            Ok(Value::TextWithLanguage(LocalizedText::decode(bytes)?))
        }
        ValueTag::NameWithLanguage => {
            let bytes = cursor.take(len, "nameWithLanguage value")?;
            Ok(Value::NameWithLanguage(LocalizedText::decode(bytes)?))
        }
        ValueTag::TextWithoutLanguage => Ok(Value::Text(text_value(cursor, len, attribute)?)),
        ValueTag::NameWithoutLanguage => Ok(Value::Name(text_value(cursor, len, attribute)?)),
        ValueTag::Keyword => Ok(Value::Keyword(text_value(cursor, len, attribute)?)),
        ValueTag::Uri => Ok(Value::Uri(text_value(cursor, len, attribute)?)),
        ValueTag::UriScheme => Ok(Value::UriScheme(text_value(cursor, len, attribute)?)),
        ValueTag::Charset => Ok(Value::Charset(text_value(cursor, len, attribute)?)),
        ValueTag::NaturalLanguage => {
            Ok(Value::NaturalLanguage(text_value(cursor, len, attribute)?))
        }
        ValueTag::MimeMediaType => Ok(Value::MimeMediaType(text_value(cursor, len, attribute)?)),
        ValueTag::BegCollection => {
            // A collection as an additional value of a collection member.
            parse_collection(cursor, depth + 1)
        }
        ValueTag::EndCollection => Err(Error::Malformed {
            reason: "an end-collection tag must not appear here",
        }),
        ValueTag::MemberAttrName => Err(Error::Malformed {
            reason: "a memberAttrName must not appear here",
        }),
        ValueTag::Unsupported | ValueTag::Unknown | ValueTag::NoValue => {
            unreachable!("handled above")
        }
    }
}

fn text_value(cursor: &mut Cursor<'_>, len: usize, attribute: &str) -> Result<String> {
    let bytes = cursor.take(len, "string value")?;
    std::str::from_utf8(bytes)
        .map(str::to_string)
        .map_err(|_| Error::InvalidUtf8 {
            attribute: attribute.to_string(),
        })
}

/// Parses the body of a collection attribute (RFC 8010 §3.1.6 and §3.1.7).
fn parse_collection(cursor: &mut Cursor<'_>, depth: usize) -> Result<Value> {
    if depth >= MAX_COLLECTION_DEPTH {
        return Err(Error::LimitExceeded {
            limit: "collection depth",
            max: MAX_COLLECTION_DEPTH,
        });
    }

    // The value-length of a collection attribute is zero.
    let len = cursor.u16("value-length")? as usize;
    if len != 0 {
        return Err(Error::InvalidLength {
            field: "collection",
            len,
            expected: Some(0),
        });
    }

    let mut members: Vec<Member> = Vec::new();

    loop {
        let tag_byte = cursor.u8("collection tag")?;
        if tag_byte == ValueTag::EndCollection.to_byte() {
            // end-name-length and end-value-length are both zero.
            let name_len = cursor.u16("end-name-length")? as usize;
            let value_len = cursor.u16("end-value-length")? as usize;
            if name_len != 0 || value_len != 0 {
                return Err(Error::Malformed {
                    reason: "the end of a collection must have zero lengths",
                });
            }
            if members.len() > MAX_COLLECTION_MEMBERS {
                return Err(Error::LimitExceeded {
                    limit: "collection members",
                    max: MAX_COLLECTION_MEMBERS,
                });
            }
            return Ok(Value::Collection(members));
        }

        let tag = ValueTag::from_byte(tag_byte)?;
        if tag != ValueTag::MemberAttrName {
            // Not a member name: this is an additional value of the member
            // before it (RFC 8010 §3.1.5). It carries the value tag and a
            // zero name-length.
            let member = members.last_mut().ok_or(Error::Malformed {
                reason: "an additional value appears before any member",
            })?;
            let name_len = cursor.u16("name-length")? as usize;
            if name_len != 0 {
                return Err(Error::Malformed {
                    reason: "an additional member value must have a zero name-length",
                });
            }
            let value = parse_value(cursor, tag, &member.name, depth + 1)?;
            member.values.push(value);
            continue;
        }

        let name_len = cursor.u16("name-length")? as usize;
        if name_len != 0 {
            return Err(Error::Malformed {
                reason: "a member attribute must have a zero name-length",
            });
        }
        let value_len = cursor.u16("value-length")? as usize;
        if value_len > MAX_VALUE_LEN {
            return Err(Error::LimitExceeded {
                limit: "value length",
                max: MAX_VALUE_LEN,
            });
        }
        let name_bytes = cursor.take(value_len, "member name")?;
        let name = std::str::from_utf8(name_bytes)
            .map_err(|_| Error::InvalidUtf8 {
                attribute: String::from_utf8_lossy(name_bytes).into_owned(),
            })?
            .to_string();

        // The value of the member follows.
        let member_tag_byte = cursor.u8("member-value-tag")?;
        let member_tag = ValueTag::from_byte(member_tag_byte)?;
        let member_name_len = cursor.u16("name-length")? as usize;
        if member_name_len != 0 {
            return Err(Error::Malformed {
                reason: "a member value must have a zero name-length",
            });
        }
        let value = parse_value(cursor, member_tag, &name, depth + 1)?;

        // A member name may appear only once in a collection: a second
        // occurrence is another value of the same member (RFC 8011 §5.3.2).
        match members.iter_mut().find(|member| member.name == name) {
            Some(member) => member.values.push(value),
            None => {
                if members.len() >= MAX_COLLECTION_MEMBERS {
                    return Err(Error::LimitExceeded {
                        limit: "collection members",
                        max: MAX_COLLECTION_MEMBERS,
                    });
                }
                members.push(Member {
                    name,
                    values: vec![value],
                });
            }
        }
    }
}
