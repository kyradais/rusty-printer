//! Encoding of IPP messages (RFC 8010 §3.1).

use crate::message::{Attribute, AttributeGroup, IppMessage, Request, Response, VERSION};
use crate::tag::{GroupTag, ValueTag};
use crate::value::{Member, Value};

/// The end-of-attributes tag (RFC 8010 §3.5.1).
pub const END_OF_ATTRIBUTES: u8 = 0x03;

/// Encodes a message into the octets of RFC 8010 §3.1.
pub fn encode(message: &IppMessage) -> Vec<u8> {
    let mut out = Vec::new();
    match message {
        IppMessage::Request(request) => {
            encode_request(request, &mut out);
        }
        IppMessage::Response(response) => {
            encode_response(response, &mut out);
        }
    }
    out
}

/// Encodes an operation request.
pub fn encode_request(request: &Request, out: &mut Vec<u8>) {
    out.push(request.version.0);
    out.push(request.version.1);
    out.extend_from_slice(&request.operation_id.to_be_bytes());
    out.extend_from_slice(&request.request_id.to_be_bytes());
    encode_groups(&request.groups, out);
    out.push(END_OF_ATTRIBUTES);
    out.extend_from_slice(&request.data);
}

/// Encodes an operation response.
pub fn encode_response(response: &Response, out: &mut Vec<u8>) {
    out.push(response.version.0);
    out.push(response.version.1);
    out.extend_from_slice(&response.status_code.to_be_bytes());
    out.extend_from_slice(&response.request_id.to_be_bytes());
    encode_groups(&response.groups, out);
    out.push(END_OF_ATTRIBUTES);
    out.extend_from_slice(&response.data);
}

fn encode_groups(groups: &[AttributeGroup], out: &mut Vec<u8>) {
    for group in groups {
        out.push(group.tag.to_byte());
        for attribute in &group.attributes {
            encode_attribute(attribute, out);
        }
    }
}

fn encode_attribute(attribute: &Attribute, out: &mut Vec<u8>) {
    for (index, value) in attribute.values.iter().enumerate() {
        let tag = value.tag();
        if index == 0 {
            // attribute-with-one-value: the name is written here.
            out.push(tag.to_byte());
            out.extend_from_slice(&(attribute.name.len() as u16).to_be_bytes());
            out.extend_from_slice(attribute.name.as_bytes());
        } else {
            // additional-value: the name-length is zero.
            out.push(tag.to_byte());
            out.extend_from_slice(&0u16.to_be_bytes());
        }
        encode_value(tag, value, out);
    }
}

fn encode_value(tag: ValueTag, value: &Value, out: &mut Vec<u8>) {
    match tag {
        ValueTag::Integer | ValueTag::Enum => {
            let number = value.as_i32().unwrap_or_default();
            out.extend_from_slice(&4u16.to_be_bytes());
            out.extend_from_slice(&number.to_be_bytes());
        }
        ValueTag::Boolean => {
            let flag = matches!(value, Value::Boolean(true));
            out.extend_from_slice(&1u16.to_be_bytes());
            out.push(u8::from(flag));
        }
        ValueTag::OctetString => {
            let bytes = match value {
                Value::OctetString(b) => b.as_slice(),
                _ => &[],
            };
            out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
            out.extend_from_slice(bytes);
        }
        ValueTag::DateTime => {
            let datetime = match value {
                Value::DateTime(d) => d,
                _ => return,
            };
            out.extend_from_slice(&(crate::value::DateTime::ENCODED_LEN as u16).to_be_bytes());
            out.extend_from_slice(&datetime.encode());
        }
        ValueTag::Resolution => {
            let resolution = match value {
                Value::Resolution(r) => r,
                _ => return,
            };
            out.extend_from_slice(&(crate::value::Resolution::ENCODED_LEN as u16).to_be_bytes());
            out.extend_from_slice(&resolution.encode());
        }
        ValueTag::RangeOfInteger => {
            let range = match value {
                Value::RangeOfInteger(r) => r,
                _ => return,
            };
            out.extend_from_slice(
                &(crate::value::RangeOfInteger::ENCODED_LEN as u16).to_be_bytes(),
            );
            out.extend_from_slice(&range.encode());
        }
        ValueTag::TextWithLanguage | ValueTag::NameWithLanguage => {
            let localized = match value {
                Value::TextWithLanguage(t) | Value::NameWithLanguage(t) => t,
                _ => return,
            };
            let bytes = localized.encode();
            out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
            out.extend_from_slice(&bytes);
        }
        ValueTag::BegCollection => {
            let members = match value {
                Value::Collection(members) => members,
                _ => return,
            };
            // A collection attribute carries no value of its own.
            out.extend_from_slice(&0u16.to_be_bytes());
            encode_members(members, out);
            // end-value-tag, end-name-length, end-value-length.
            out.push(ValueTag::EndCollection.to_byte());
            out.extend_from_slice(&0u16.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes());
        }
        ValueTag::Unsupported | ValueTag::Unknown | ValueTag::NoValue => {
            out.extend_from_slice(&0u16.to_be_bytes());
        }
        ValueTag::MemberAttrName => {
            // A memberAttrName never appears outside a collection.
            out.extend_from_slice(&0u16.to_be_bytes());
        }
        ValueTag::EndCollection => {
            // The end of a collection is written by encode_value of the
            // collection itself, never on its own.
            out.extend_from_slice(&0u16.to_be_bytes());
        }
        ValueTag::TextWithoutLanguage
        | ValueTag::NameWithoutLanguage
        | ValueTag::Keyword
        | ValueTag::Uri
        | ValueTag::UriScheme
        | ValueTag::Charset
        | ValueTag::NaturalLanguage
        | ValueTag::MimeMediaType => {
            let text = value.as_str().unwrap_or("");
            out.extend_from_slice(&(text.len() as u16).to_be_bytes());
            out.extend_from_slice(text.as_bytes());
        }
    }
}

/// Encodes the members of a collection.
///
/// The member name is written once, in front of the first value. Every further
/// value of the same member is an additional value: it carries the value tag
/// and a zero name-length (RFC 8010 §3.1.5 and §3.1.7).
fn encode_members(members: &[Member], out: &mut Vec<u8>) {
    // A member name appears only once in a collection: two members with the
    // same name are one member with several values (RFC 8011 §5.3.2). The
    // name is written once, the values follow it as additional values
    // (RFC 8010 §3.1.5).
    let mut grouped: Vec<(&str, Vec<&Value>)> = Vec::new();
    for member in members {
        match grouped.iter_mut().find(|(n, _)| *n == member.name.as_str()) {
            Some((_, values)) => values.extend(member.values.iter()),
            None => grouped.push((member.name.as_str(), member.values.iter().collect())),
        }
    }

    for (name, values) in grouped {
        out.push(ValueTag::MemberAttrName.to_byte());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        for value in values {
            let tag = value.tag();
            out.push(tag.to_byte());
            out.extend_from_slice(&0u16.to_be_bytes());
            encode_value(tag, value, out);
        }
    }
}

/// Builds a request with the given operation and request-id, without groups.
pub fn new_request(operation_id: u16, request_id: i32) -> Request {
    Request {
        version: VERSION,
        operation_id,
        request_id,
        groups: Vec::new(),
        data: Vec::new(),
    }
}

/// Builds a response with the given status code and request-id, without groups.
pub fn new_response(status_code: u16, request_id: i32) -> Response {
    Response {
        version: VERSION,
        status_code,
        request_id,
        groups: Vec::new(),
        data: Vec::new(),
    }
}

/// The status code of a successful response.
pub const STATUS_SUCCESSFUL_OK: u16 = 0x0000;

/// Builds an operation group holding `attributes-charset` and
/// `attributes-natural-language`, as every response needs (RFC 8011 §5.1).
pub fn operation_group() -> AttributeGroup {
    AttributeGroup::new(
        GroupTag::Operation,
        vec![
            Attribute::new("attributes-charset", Value::Charset("utf-8".to_string())),
            Attribute::new(
                "attributes-natural-language",
                Value::NaturalLanguage("en-us".to_string()),
            ),
        ],
    )
}
