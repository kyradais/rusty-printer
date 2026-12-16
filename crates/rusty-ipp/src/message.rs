//! The message model of RFC 8010 §3.1.

use crate::tag::GroupTag;
use crate::value::Value;

/// The IPP version of this codec.
pub const VERSION: (u8, u8) = (1, 1);

/// One attribute: a name and one or more values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    /// Name of the attribute, e.g. `printer-uri`.
    pub name: String,
    /// The values of the attribute. The first one carries the syntax.
    pub values: Vec<Value>,
}

impl Attribute {
    /// Builds an attribute with a single value.
    pub fn new(name: impl Into<String>, value: Value) -> Self {
        Attribute {
            name: name.into(),
            values: vec![value],
        }
    }

    /// Builds an attribute with several values.
    pub fn many(name: impl Into<String>, values: Vec<Value>) -> Self {
        Attribute {
            name: name.into(),
            values,
        }
    }

    /// The first value of the attribute, if it has one.
    pub fn first(&self) -> Option<&Value> {
        self.values.first()
    }

    /// The value as a string, if the first value is a character-string type.
    pub fn as_str(&self) -> Option<&str> {
        self.first().and_then(Value::as_str)
    }
}

/// A group of attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeGroup {
    /// Which group this is.
    pub tag: GroupTag,
    /// The attributes of the group.
    pub attributes: Vec<Attribute>,
}

impl AttributeGroup {
    /// Builds a group.
    pub fn new(tag: GroupTag, attributes: Vec<Attribute>) -> Self {
        AttributeGroup { tag, attributes }
    }

    /// The first attribute with the given name.
    pub fn get(&self, name: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|a| a.name == name)
    }
}

/// An IPP message: either a request or a response.
///
/// The third field of the encoding is an `operation-id` in a request and a
/// `status-code` in a response (RFC 8010 §3.4.2 and §3.4.3). This codec keeps
/// both apart so a caller cannot mix them up by accident.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IppMessage {
    /// An operation request.
    Request(Request),
    /// An operation response.
    Response(Response),
}

impl IppMessage {
    /// The request-id of the message.
    pub fn request_id(&self) -> i32 {
        match self {
            IppMessage::Request(r) => r.request_id,
            IppMessage::Response(r) => r.request_id,
        }
    }

    /// The attribute groups of the message.
    pub fn groups(&self) -> &[AttributeGroup] {
        match self {
            IppMessage::Request(r) => &r.groups,
            IppMessage::Response(r) => &r.groups,
        }
    }

    /// The document data of the message, if any.
    pub fn data(&self) -> &[u8] {
        match self {
            IppMessage::Request(r) => &r.data,
            IppMessage::Response(r) => &r.data,
        }
    }

    /// The operation group of the message, if it has one.
    pub fn operation_group(&self) -> Option<&AttributeGroup> {
        self.groups().iter().find(|g| g.tag == GroupTag::Operation)
    }

    /// The first attribute with the given name in any group.
    pub fn attribute(&self, name: &str) -> Option<&Attribute> {
        self.groups().iter().find_map(|g| g.get(name))
    }
}

/// An operation request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Major and minor version number.
    pub version: (u8, u8),
    /// The operation, e.g. `0x000B` for Print-Job.
    pub operation_id: u16,
    /// The request-id, > 0.
    pub request_id: i32,
    /// The attribute groups.
    pub groups: Vec<AttributeGroup>,
    /// The document data.
    pub data: Vec<u8>,
}

/// An operation response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// Major and minor version number.
    pub version: (u8, u8),
    /// The status code, e.g. `0x0000` for successful-ok.
    pub status_code: u16,
    /// The request-id, > 0.
    pub request_id: i32,
    /// The attribute groups.
    pub groups: Vec<AttributeGroup>,
    /// The document data.
    pub data: Vec<u8>,
}
