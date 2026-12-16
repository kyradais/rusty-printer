//! Regressions of defects that the property tests found.
//!
//! Every test here pins a defect that was found by a failing property run or
//! by a failing round trip. They must never fail again.

use rusty_ipp::message::{Attribute, AttributeGroup, IppMessage};
use rusty_ipp::tag::GroupTag;
use rusty_ipp::value::{Member, Value};
use rusty_ipp::{encode, parse_response};

fn collection_message(members: Vec<Member>) -> IppMessage {
    let mut response = rusty_ipp::encode::new_response(0x0000, 1);
    response.groups = vec![AttributeGroup::new(
        GroupTag::Printer,
        vec![Attribute::new("a-collection", Value::Collection(members))],
    )];
    IppMessage::Response(response)
}

fn parse_collection(message: &IppMessage) -> Vec<Member> {
    let bytes = encode(message);
    let (parsed, _) = parse_response(&bytes).expect("parseable");
    match &parsed
        .attribute("a-collection")
        .expect("the attribute")
        .values[0]
    {
        Value::Collection(members) => members.clone(),
        other => panic!("expected a collection, got {other:?}"),
    }
}

/// Two members with the same name are one member with several values.
///
/// A member name appears only once in a collection (RFC 8011 §5.3.2), so the
/// encoder writes the name once and the second value as an additional value.
/// The parser must read both values back, not lose one.
#[test]
fn two_members_with_the_same_name_become_one_member_with_two_values() {
    let message = collection_message(vec![
        Member::new("media-type", Value::Keyword("stationery".into())),
        Member::new("media-type", Value::Keyword("continuous".into())),
    ]);

    let members = parse_collection(&message);
    assert_eq!(members.len(), 1, "the two members must merge into one");
    assert_eq!(members[0].name, "media-type");
    assert_eq!(members[0].values.len(), 2, "both values must survive");
    assert_eq!(members[0].values[0], Value::Keyword("stationery".into()));
    assert_eq!(members[0].values[1], Value::Keyword("continuous".into()));
}

/// The same name in two places in the collection must merge as well.
#[test]
fn the_same_name_in_two_places_merges_into_one_member() {
    let message = collection_message(vec![
        Member::new("a", Value::Integer(1)),
        Member::new("b", Value::Integer(2)),
        Member::new("a", Value::Integer(3)),
    ]);

    let members = parse_collection(&message);
    assert_eq!(members.len(), 2);
    let a = members.iter().find(|m| m.name == "a").expect("member a");
    assert_eq!(a.values, vec![Value::Integer(1), Value::Integer(3)]);
}

/// A member with several values must keep all of them.
#[test]
fn a_member_with_several_values_keeps_all_of_them() {
    let message = collection_message(vec![Member::many(
        "media-size",
        vec![
            Value::Keyword("na_letter".into()),
            Value::Keyword("na_a4".into()),
        ],
    )]);

    let members = parse_collection(&message);
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].values.len(), 2);
}

/// The values of different members must not leak into each other.
#[test]
fn the_values_of_different_members_do_not_mix() {
    let message = collection_message(vec![
        Member::new("a", Value::Integer(1)),
        Member::new("b", Value::Integer(2)),
    ]);

    let members = parse_collection(&message);
    assert_eq!(members.len(), 2);
    let a = members.iter().find(|m| m.name == "a").expect("member a");
    let b = members.iter().find(|m| m.name == "b").expect("member b");
    assert_eq!(a.values, vec![Value::Integer(1)]);
    assert_eq!(b.values, vec![Value::Integer(2)]);
}
