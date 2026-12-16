//! Golden-bytes tests: a message must encode to the exact octets on file and
//! decode back to the same message.
//!
//! The golden files are the source of truth for the wire format. Regenerate
//! them after an intentional change with:
//!
//! ```text
//! GOLDEN_WRITE=1 cargo test -p rusty-ipp --test golden
//! ```
//!
//! Review the diff of `tests/golden/*.bin` before committing it.

use rusty_ipp::encode::new_response;
use rusty_ipp::message::{Attribute, AttributeGroup, IppMessage, Request, VERSION};
use rusty_ipp::tag::GroupTag;
use rusty_ipp::value::{DateTime, LocalizedText, Member, RangeOfInteger, Resolution, Value};
use rusty_ipp::{encode, parse_request, parse_response};

const GOLDEN_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden");

/// Writes the golden file when GOLDEN_WRITE=1, otherwise compares against it.
fn assert_golden(name: &str, message: &IppMessage) {
    let encoded = encode(message);
    let path = format!("{GOLDEN_DIR}/{name}.bin");

    if std::env::var_os("GOLDEN_WRITE").is_some() {
        std::fs::create_dir_all(GOLDEN_DIR).expect("cannot create the golden directory");
        std::fs::write(&path, &encoded).expect("cannot write the golden file");
        return;
    }

    let expected = std::fs::read(&path)
        .unwrap_or_else(|e| panic!("cannot read golden file {path}: {e}\nrun with GOLDEN_WRITE=1"));
    assert_eq!(
        encoded.len(),
        expected.len(),
        "golden {name}: length differs\nencoded: {encoded:02x?}\nexpected: {expected:02x?}"
    );
    assert!(
        encoded == expected,
        "golden {name}: bytes differ\nencoded: {encoded:02x?}\nexpected: {expected:02x?}"
    );
}

fn operation_attributes() -> Vec<Attribute> {
    vec![
        Attribute::new("attributes-charset", Value::Charset("utf-8".into())),
        Attribute::new(
            "attributes-natural-language",
            Value::NaturalLanguage("en-us".into()),
        ),
    ]
}

#[test]
fn golden_get_printer_attributes_request() {
    let mut attributes = operation_attributes();
    attributes.push(Attribute::new(
        "printer-uri",
        Value::Uri("ipp://127.0.0.1:47633/p/1".into()),
    ));
    attributes.push(Attribute::many(
        "requested-attributes",
        vec![
            Value::Keyword("printer-name".into()),
            Value::Keyword("printer-state".into()),
            Value::Keyword("document-format-supported".into()),
        ],
    ));

    let message = IppMessage::Request(Request {
        version: VERSION,
        operation_id: 0x000b, // Get-Printer-Attributes
        request_id: 1,
        groups: vec![AttributeGroup::new(GroupTag::Operation, attributes)],
        data: Vec::new(),
    });
    assert_golden("get-printer-attributes-request", &message);
}

#[test]
fn golden_print_job_request() {
    let mut attributes = operation_attributes();
    attributes.push(Attribute::new(
        "printer-uri",
        Value::Uri("http://127.0.0.1:47633/p/1".into()),
    ));
    attributes.push(Attribute::new(
        "document-format",
        Value::MimeMediaType("application/pdf".into()),
    ));
    attributes.push(Attribute::new(
        "document-name",
        Value::Name("invoice.pdf".into()),
    ));
    attributes.push(Attribute::new("copies", Value::Integer(2)));

    let data = b"%PDF-1.4\n% a tiny document\n%%EOF\n".to_vec();
    let message = IppMessage::Request(Request {
        version: VERSION,
        operation_id: 0x0002, // Print-Job
        request_id: 42,
        groups: vec![AttributeGroup::new(GroupTag::Operation, attributes)],
        data,
    });
    assert_golden("print-job-request", &message);
}

#[test]
fn golden_successful_ok_response() {
    let mut attributes = operation_attributes();
    attributes.push(Attribute::new(
        "status-message",
        Value::Text("successful-ok".into()),
    ));

    let mut response = new_response(0x0000, 42);
    response.groups = vec![AttributeGroup::new(GroupTag::Operation, attributes)];
    assert_golden("successful-ok-response", &IppMessage::Response(response));
}

#[test]
fn golden_collection_response() {
    let mut response = new_response(0x0000, 7);
    response.groups = vec![
        AttributeGroup::new(GroupTag::Operation, operation_attributes()),
        AttributeGroup::new(
            GroupTag::Printer,
            vec![Attribute::new(
                "media-col",
                Value::Collection(vec![
                    Member::new("media-size-name", Value::Keyword("na_letter".into())),
                    Member::new("media-type", Value::Keyword("stationery".into())),
                ]),
            )],
        ),
    ];
    assert_golden("collection-response", &IppMessage::Response(response));
}

#[test]
fn golden_all_value_syntaxes() {
    let mut response = new_response(0x0000, 9);
    response.groups = vec![AttributeGroup::new(
        GroupTag::Printer,
        vec![
            Attribute::new("an-integer", Value::Integer(-7)),
            Attribute::new("a-boolean", Value::Boolean(true)),
            Attribute::new("an-enum", Value::Enum(3)),
            Attribute::new("an-octet-string", Value::OctetString(vec![0xde, 0xad])),
            Attribute::new(
                "a-datetime",
                Value::DateTime(DateTime {
                    year: 2026,
                    month: 12,
                    day: 16,
                    hour: 13,
                    minute: 30,
                    second: 0,
                    deci_seconds: 0,
                    utc_direction: 0,
                    utc_hours: 0,
                    utc_minutes: 0,
                }),
            ),
            Attribute::new(
                "a-resolution",
                Value::Resolution(Resolution {
                    x_res: 300,
                    y_res: 600,
                    units: 3,
                }),
            ),
            Attribute::new(
                "a-range",
                Value::RangeOfInteger(RangeOfInteger {
                    lower: 1,
                    upper: 10,
                }),
            ),
            Attribute::new("a-text", Value::Text("hello".into())),
            Attribute::new("a-name", Value::Name("name".into())),
            Attribute::new(
                "a-text-with-language",
                Value::TextWithLanguage(LocalizedText::new("en-us", "hello")),
            ),
            Attribute::new(
                "a-name-with-language",
                Value::NameWithLanguage(LocalizedText::new("de-de", "hallo")),
            ),
            Attribute::new("a-keyword", Value::Keyword("keyword".into())),
            Attribute::new("a-uri", Value::Uri("ipp://host/printer".into())),
            Attribute::new("a-uri-scheme", Value::UriScheme("ipp".into())),
            Attribute::new("a-charset", Value::Charset("utf-8".into())),
            Attribute::new("a-natural-language", Value::NaturalLanguage("en-us".into())),
            Attribute::new(
                "a-mime-media-type",
                Value::MimeMediaType("application/pdf".into()),
            ),
            Attribute::new("an-unsupported", Value::Unsupported),
            Attribute::new("an-unknown", Value::Unknown),
            Attribute::new("a-no-value", Value::NoValue),
        ],
    )];
    assert_golden("all-value-syntaxes", &IppMessage::Response(response));
}

/// Every golden file must decode back to the same bytes.
#[test]
fn golden_files_decode_back_to_the_same_bytes() {
    for name in [
        "get-printer-attributes-request",
        "print-job-request",
        "successful-ok-response",
        "collection-response",
        "all-value-syntaxes",
    ] {
        let path = format!("{GOLDEN_DIR}/{name}.bin");
        let bytes = std::fs::read(&path).expect("cannot read the golden file");
        let (message, rest) = if name.ends_with("response") {
            parse_response(&bytes).expect("response must parse")
        } else {
            parse_request(&bytes).expect("request must parse")
        };

        // The document data follows the end-of-attributes tag and is returned
        // separately, so the parser never copies it.
        let expected_data: &[u8] = if name == "print-job-request" {
            b"%PDF-1.4\n% a tiny document\n%%EOF\n"
        } else {
            &[]
        };
        assert_eq!(rest, expected_data, "golden {name}: data differs");

        // Re-encoding the message with the data gives the original bytes.
        let re_encoded = match message {
            IppMessage::Request(mut request) => {
                request.data = rest.to_vec();
                encode(&IppMessage::Request(request))
            }
            IppMessage::Response(mut response) => {
                response.data = rest.to_vec();
                encode(&IppMessage::Response(response))
            }
        };
        assert_eq!(re_encoded, bytes, "golden {name}: re-encode differs");
    }
}
