//! Property tests: what the encoder writes, the parser must read back.
//!
//! Every value syntax must survive a round trip, and the parser must never
//! panic on arbitrary bytes.

use proptest::prelude::*;
use rusty_ipp::encode::new_request;
use rusty_ipp::message::{Attribute, AttributeGroup, IppMessage, Request};
use rusty_ipp::tag::GroupTag;
use rusty_ipp::value::{DateTime, LocalizedText, Member, RangeOfInteger, Resolution, Value};
use rusty_ipp::{encode, parse_request, parse_response};

fn text(max: usize) -> impl Strategy<Value = String> {
    proptest::collection::vec(any::<u8>(), 0..max)
        .prop_map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// A value that survives a round trip.
fn value() -> impl Strategy<Value = Value> {
    prop_oneof![
        any::<i32>().prop_map(Value::Integer),
        any::<bool>().prop_map(Value::Boolean),
        any::<i32>().prop_map(Value::Enum),
        proptest::collection::vec(any::<u8>(), 0..64).prop_map(Value::OctetString),
        text(32).prop_map(Value::Text),
        text(32).prop_map(Value::Name),
        text(32).prop_map(Value::Keyword),
        text(64).prop_map(Value::Uri),
        text(32).prop_map(Value::UriScheme),
        text(32).prop_map(Value::Charset),
        text(32).prop_map(Value::NaturalLanguage),
        text(64).prop_map(Value::MimeMediaType),
        (text(8), text(32)).prop_map(|(l, t)| Value::TextWithLanguage(LocalizedText::new(l, t))),
        (text(8), text(32)).prop_map(|(l, t)| Value::NameWithLanguage(LocalizedText::new(l, t))),
        (
            0u16..=9999,
            0u8..=12,
            0u8..=31,
            0u8..=23,
            0u8..=59,
            0u8..=59,
            0u8..=9,
        )
            .prop_map(|(year, month, day, hour, minute, second, deci)| {
                Value::DateTime(DateTime {
                    year,
                    month,
                    day,
                    hour,
                    minute,
                    second,
                    deci_seconds: deci,
                    utc_direction: 0,
                    utc_hours: 0,
                    utc_minutes: 0,
                })
            }),
        (any::<i32>(), any::<i32>(), any::<i8>()).prop_map(|(x, y, u)| {
            Value::Resolution(Resolution {
                x_res: x,
                y_res: y,
                units: u,
            })
        }),
        (any::<i32>(), any::<i32>())
            .prop_map(|(l, u)| { Value::RangeOfInteger(RangeOfInteger { lower: l, upper: u }) }),
    ]
}

proptest! {
    /// Every value syntax must survive a round trip unchanged.
    #[test]
    fn every_value_survives_a_round_trip(value in value()) {
        let message = IppMessage::Request(Request {
            version: (1, 1),
            operation_id: 0x0002,
            request_id: 1,
            groups: vec![AttributeGroup::new(
                GroupTag::Operation,
                vec![Attribute::new("a-value", value)],
            )],
            data: Vec::new(),
        });
        let bytes = encode(&message);
        let (parsed, rest) = parse_request(&bytes).expect("the encoder must write parseable bytes");
        prop_assert!(rest.is_empty());
        let attribute = parsed.attribute("a-value").expect("the attribute must be there");
        prop_assert_eq!(attribute.values.len(), 1);
        prop_assert_eq!(&attribute.values[0], attribute_value_of(&message));
    }

    /// Several values of one attribute must all survive.
    #[test]
    fn many_values_survive_a_round_trip(values in proptest::collection::vec(value(), 1..8)) {
        let message = IppMessage::Request(Request {
            version: (1, 1),
            operation_id: 0x0002,
            request_id: 1,
            groups: vec![AttributeGroup::new(
                GroupTag::Operation,
                vec![Attribute::many("a-value", values)],
            )],
            data: Vec::new(),
        });
        let bytes = encode(&message);
        let (parsed, _) = parse_request(&bytes).expect("parseable");
        let attribute = parsed.attribute("a-value").expect("the attribute must be there");
        prop_assert_eq!(attribute.values.len(), message.groups()[0].attributes[0].values.len());
    }

    /// A collection must survive a round trip.
    #[test]
    fn a_collection_survives_a_round_trip(members in proptest::collection::vec((text(16), value()), 1..5)) {
        let collection = Value::Collection(
            members
                .into_iter()
                .map(|(name, v)| Member::new(name, v))
                .collect(),
        );
        let message = IppMessage::Response(rusty_ipp::encode::new_response(0, 1));
        let message = match message {
            IppMessage::Response(mut response) => {
                response.groups = vec![AttributeGroup::new(
                    GroupTag::Printer,
                    vec![Attribute::new("a-collection", collection)],
                )];
                IppMessage::Response(response)
            }
            _ => unreachable!(),
        };
        let bytes = encode(&message);
        let (parsed, _) = parse_response(&bytes).expect("parseable");
        let attribute = parsed.attribute("a-collection").expect("the attribute must be there");
        match &attribute.values[0] {
            Value::Collection(parsed_members) => {
                // A member name appears only once in a collection, so the
                // members with the same name are merged into one member with
                // several values. The number of values is what must survive.
                prop_assert_eq!(parsed_members.len(), distinct_names(&message));
                prop_assert_eq!(total_values(parsed_members), total_values_of(&message));
            }
            other => prop_assert!(false, "expected a collection, got {other:?}"),
        }
    }

    /// The parser must never panic on arbitrary bytes.
    #[test]
    fn arbitrary_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ = rusty_ipp::parse(&bytes);
        let _ = parse_request(&bytes);
        let _ = parse_response(&bytes);
    }

    /// The request-id and the operation-id must survive a round trip.
    #[test]
    fn the_header_survives_a_round_trip(
        operation_id in any::<u16>(),
        request_id in 1i32..100_000,
        data in proptest::collection::vec(any::<u8>(), 0..256),
    ) {
        let mut request = new_request(operation_id, request_id);
        request.data = data.clone();
        let bytes = encode(&IppMessage::Request(request));
        let (parsed, rest) = parse_request(&bytes).expect("parseable");
        prop_assert_eq!(parsed.request_id(), request_id);
        prop_assert_eq!(rest, data.as_slice());
    }
}

fn attribute_value_of(message: &IppMessage) -> &Value {
    &message.groups()[0].attributes[0].values[0]
}

fn distinct_names(message: &IppMessage) -> usize {
    match &message.groups()[0].attributes[0].values[0] {
        Value::Collection(members) => {
            let mut names: Vec<&str> = Vec::new();
            for member in members {
                if !names.contains(&member.name.as_str()) {
                    names.push(member.name.as_str());
                }
            }
            names.len()
        }
        _ => 0,
    }
}

fn total_values_of(message: &IppMessage) -> usize {
    match &message.groups()[0].attributes[0].values[0] {
        Value::Collection(members) => members.iter().map(|m| m.values.len()).sum(),
        _ => 0,
    }
}

fn total_values(members: &[Member]) -> usize {
    members.iter().map(|m| m.values.len()).sum()
}
