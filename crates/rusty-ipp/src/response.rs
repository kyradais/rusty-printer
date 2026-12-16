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
    let mut all = vec![operation_group()];
    all.extend(groups);
    IppMessage::Response(Response {
        version: crate::message::VERSION,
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
    let mut group = operation_group();
    group.attributes.push(Attribute::new(
        "status-message",
        Value::Text(status_message.to_string()),
    ));
    IppMessage::Response(Response {
        version: crate::message::VERSION,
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
