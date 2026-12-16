//! Robustness: malformed input must return an `Err` and must never panic.
//!
//! The parser reads bytes that come from a printer driver or from the network,
//! so every path that touches them has to fail cleanly.

use rusty_ipp::limits::{
    MAX_ATTRIBUTES_PER_GROUP, MAX_COLLECTION_DEPTH, MAX_NAME_LEN, MAX_VALUES_PER_ATTRIBUTE,
};
use rusty_ipp::{parse, parse_request, parse_response};

/// A deterministic pseudo-random generator, so a failure is reproducible.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed)
    }

    fn next_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| (self.next_u64() & 0xff) as u8).collect()
    }
}

#[test]
fn an_empty_input_is_an_error() {
    assert!(parse(&[]).is_err());
}

#[test]
fn a_truncated_header_is_an_error() {
    for len in 0..8 {
        let bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01][..len].to_vec();
        assert!(parse(&bytes).is_err(), "a header of {len} bytes must fail");
    }
}

#[test]
fn a_truncated_message_is_an_error() {
    let full = [
        0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01, 0x47, 0x00, 0x12,
    ];
    // Cut the message at every length: every cut must be an error, never a panic.
    for len in 0..full.len() {
        let result = parse(&full[..len]);
        assert!(result.is_err(), "a cut at {len} bytes must fail");
    }
}

#[test]
fn random_input_never_panics() {
    let mut rng = Rng::new(0x1234_5678_9abc_def0);
    for round in 0..5_000 {
        let len = (rng.next_u64() % 128) as usize;
        let bytes = rng.bytes(len);
        // The result may be Ok or Err; what matters is that it is one of them
        // and that nothing panicked.
        let _ = parse(&bytes);
        let _ = parse_request(&bytes);
        let _ = parse_response(&bytes);
        if round % 1_000 == 0 {
            // A cheap progress marker, so a hang is visible in the log.
            eprintln!("round {round}");
        }
    }
}

#[test]
fn random_input_that_looks_like_a_message_never_panics() {
    let mut rng = Rng::new(0xfeed_face_cafe_beef);
    for _ in 0..5_000 {
        // Start with a valid header, then fill the rest with noise.
        let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01];
        let len = (rng.next_u64() % 64) as usize;
        bytes.extend(rng.bytes(len));
        let _ = parse(&bytes);
    }
}

#[test]
fn an_unknown_tag_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    // 0x99 is not a registered value tag.
    bytes.push(0x99);
    bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x01, b'x']);
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn an_attribute_before_any_group_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01];
    bytes.push(0x44); // keyword
    bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x01, b'x']);
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn an_additional_value_before_any_attribute_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    bytes.push(0x44); // keyword, name-length 0
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, b'x']);
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn an_integer_with_the_wrong_length_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    bytes.push(0x21); // integer
    bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x02, 0x00, 0x01]); // 2 octets
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn a_boolean_with_the_wrong_length_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    bytes.push(0x22); // boolean
    bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x04, 0, 0, 0, 1]); // 4 octets
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn an_out_of_band_value_with_a_length_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    bytes.push(0x10); // unsupported
    bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x01, b'x']); // must be empty
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn an_unsupported_version_is_an_error() {
    // Version 3.0 does not exist, so it has to be refused.
    let bytes = vec![0x03, 0x00, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x03];
    assert!(parse(&bytes).is_err());
}

#[test]
fn ipp_2_0_is_accepted() {
    // Windows sends IPP 2.0 first and falls back to 1.1, so both have to work.
    let mut bytes = vec![0x02, 0x00, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    bytes.push(0x45); // uri
    bytes.extend_from_slice(&[0x00, 0x0b]);
    bytes.extend_from_slice(b"printer-uri");
    bytes.extend_from_slice(&[0x00, 0x1a]);
    bytes.extend_from_slice(b"http://127.0.0.1:47633/p/1");
    bytes.push(0x03);
    let (message, rest) = parse(&bytes).expect("IPP 2.0 must parse");
    assert!(rest.is_empty());
    assert_eq!(
        message.attribute("printer-uri").unwrap().as_str().unwrap(),
        "http://127.0.0.1:47633/p/1"
    );
}

#[test]
fn an_invalid_utf8_value_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    bytes.push(0x44); // keyword
    bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x02, 0xff, 0xfe]);
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn a_too_long_name_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    let name = vec![b'a'; MAX_NAME_LEN + 1];
    bytes.push(0x44);
    bytes.extend_from_slice(&(name.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&name);
    bytes.extend_from_slice(&[0x00, 0x00]);
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn too_many_values_of_one_attribute_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    bytes.push(0x44); // keyword, the first value carries the name
    bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x01, b'x']);
    for _ in 0..(MAX_VALUES_PER_ATTRIBUTE + 1) {
        bytes.push(0x44); // an additional value
        bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, b'x']);
    }
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn too_many_attributes_in_one_group_is_an_error() {
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    for _ in 0..(MAX_ATTRIBUTES_PER_GROUP + 1) {
        bytes.push(0x44);
        bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x01, b'x']);
    }
    bytes.push(0x03);
    assert!(parse(&bytes).is_err());
}

#[test]
fn a_collection_that_is_too_deep_is_an_error() {
    // Build nested collections until the depth limit is passed.
    let mut bytes = vec![0x01, 0x01, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x01, 0x01];
    bytes.push(0x34); // begCollection
    bytes.extend_from_slice(&[0x00, 0x01, b'a', 0x00, 0x00]); // name, value-length 0
    for _ in 0..(MAX_COLLECTION_DEPTH + 2) {
        // A member whose value is another collection.
        bytes.push(0x4a); // memberAttrName
        bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, b'a']);
        bytes.push(0x34); // begCollection
        bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]); // value-length 0
    }
    assert!(parse(&bytes).is_err());
}
