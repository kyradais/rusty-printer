//! Response helpers.
//!
//! Every response needs the `attributes-charset` and `attributes-natural-language`
//! operation attributes (RFC 8011 §5.1). These helpers build them so no caller
//! can forget them.

use crate::encode::STATUS_SUCCESSFUL_OK;
use crate::message::{Attribute, AttributeGroup, IppMessage, Response};
use crate::tag::GroupTag;
use crate::value::Value;

/// Builds a `successful-ok` response with the charset and the natural language.
///
/// The groups are the operation group with `attributes-charset` and
/// `attributes-natural-language`, plus the groups the caller adds.
pub fn ok_response(request_id: i32, groups: Vec<AttributeGroup>) -> IppMessage {
    ok_response_with_version(crate::message::VERSION, request_id, groups)
}

/// Builds a `successful-ok` response in the given IPP version.
///
/// The version of the response has to be the version of the request: a client
/// that asked in IPP 2.0 refuses an answer in 1.1.
pub fn ok_response_with_version(
    version: (u8, u8),
    request_id: i32,
    groups: Vec<AttributeGroup>,
) -> IppMessage {
    let mut all = vec![operation_group()];
    all.extend(groups);
    IppMessage::Response(Response {
        version,
        status_code: STATUS_SUCCESSFUL_OK,
        request_id,
        groups: all,
        data: Vec::new(),
    })
}

/// Builds a response with a status code other than `successful-ok`.
///
/// The status message is put into the operation group as `status-message`, as
/// RFC 8011 §5.3.4 asks for.
pub fn error_response(request_id: i32, status_code: u16, status_message: &str) -> IppMessage {
    error_response_with_version(
        crate::message::VERSION,
        request_id,
        status_code,
        status_message,
    )
}

/// Builds a response with a status code other than `successful-ok`, in the
/// given IPP version.
pub fn error_response_with_version(
    version: (u8, u8),
    request_id: i32,
    status_code: u16,
    status_message: &str,
) -> IppMessage {
    let mut group = operation_group();
    group.attributes.push(Attribute::new(
        "status-message",
        Value::Text(status_message.to_string()),
    ));
    IppMessage::Response(Response {
        version,
        status_code,
        request_id,
        groups: vec![group],
        data: Vec::new(),
    })
}

/// The operation group with `attributes-charset` and `attributes-natural-language`.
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
