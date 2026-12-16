//! The integration test of the S02 spike listener.
//!
//! The spike is a binary, not a library, so the test drives it as a process:
//! it starts the binary on a free port, sends real IPP requests over the
//! loopback interface and checks what comes back and what lands in the spool.
//!
//! The test runs on Linux and on Windows. It proves that the listener and the
//! codec work. It does not prove that Windows can reach the listener: that is
//! what the PowerShell scripts of `tools/spike/` are for.

use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use rusty_ipp::message::{Attribute, AttributeGroup, IppMessage};
use rusty_ipp::tag::GroupTag;
use rusty_ipp::value::Value;
use rusty_ipp::{encode, ok_response};

/// Numbers the test runs, so each one gets its own spool directory.
static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A free port on the loopback interface.
fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().expect("the local address").port();
    drop(listener);
    port
}

/// The spike process, killed when the guard goes out of scope.
struct Spike {
    child: Child,
    port: u16,
    spool: PathBuf,
    log: PathBuf,
}

impl Spike {
    fn start() -> Self {
        Self::start_with(None)
    }

    /// Starts the spike, optionally with a file that holds the name of the
    /// printer.
    fn start_with(name_file: Option<&Path>) -> Self {
        let port = free_port();
        // Every test needs its own spool, or the saved jobs of one test show up
        // in the assertion of another one.
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("rusty-spike-test-{}-{serial}", std::process::id()));
        let spool = root.join("spool");
        let log = root.join("spike.log");
        std::fs::create_dir_all(&spool).expect("the spool directory");

        let mut command = Command::new(env!("CARGO_BIN_EXE_spike"));
        command.args([
            "--port",
            &port.to_string(),
            "--spool",
            &spool.to_string_lossy(),
            "--log",
            &log.to_string_lossy(),
        ]);
        if let Some(path) = name_file {
            command.args(["--printer-name-file", &path.to_string_lossy()]);
        }
        let child = command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the spike binary must start");

        let spike = Spike {
            child,
            port,
            spool,
            log,
        };
        spike.wait_until_ready();
        spike
    }

    /// Waits until the port accepts a connection.
    fn wait_until_ready(&self) {
        for _ in 0..100 {
            if std::net::TcpStream::connect(("127.0.0.1", self.port)).is_ok() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("the spike did not start listening on port {}", self.port);
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.port, path)
    }

    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    fn spooled(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&self.spool)
            .expect("the spool directory")
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .collect();
        files.sort();
        files
    }
}

impl Drop for Spike {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Sends a raw HTTP POST and returns the status code and the body.
fn post(url: &str, body: &[u8]) -> (u16, Vec<u8>) {
    // A tiny HTTP/1.1 client, so the test needs no HTTP dependency.
    let address = url
        .trim_start_matches("http://")
        .split('/')
        .next()
        .expect("the host and the port");
    let path = url
        .trim_start_matches("http://")
        .split_once('/')
        .map(|(_, rest)| format!("/{rest}"))
        .unwrap_or_else(|| "/".to_string());

    let mut stream = std::net::TcpStream::connect(address).expect("the connection to the spike");
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .expect("the request head");
    stream.write_all(body).expect("the request body");
    stream.flush().expect("the flush");

    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut stream, &mut raw).expect("the response must be readable");

    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("the response must have a head and a body");
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let body = raw[split + 4..].to_vec();

    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .expect("the status code");

    (status, body)
}

/// Builds a Print-Job request with the given attributes.
fn print_job(document_format: Option<&str>, document: &[u8]) -> Vec<u8> {
    let mut request = rusty_ipp::encode::new_request(0x0002, 42);
    let mut operation = vec![
        Attribute::new("attributes-charset", Value::Charset("utf-8".to_string())),
        Attribute::new(
            "attributes-natural-language",
            Value::NaturalLanguage("en-us".to_string()),
        ),
        Attribute::new(
            "printer-uri",
            Value::Uri("http://127.0.0.1:47633/p/1".to_string()),
        ),
    ];
    if let Some(format) = document_format {
        operation.push(Attribute::new(
            "document-format",
            Value::MimeMediaType(format.to_string()),
        ));
    }
    request.groups = vec![AttributeGroup::new(GroupTag::Operation, operation)];
    request.data = document.to_vec();
    encode(&IppMessage::Request(request))
}

/// Builds a Get-Printer-Attributes request.
fn get_printer_attributes() -> Vec<u8> {
    let request = rusty_ipp::encode::new_request(0x000b, 7);
    let operation = vec![
        Attribute::new("attributes-charset", Value::Charset("utf-8".to_string())),
        Attribute::new(
            "attributes-natural-language",
            Value::NaturalLanguage("en-us".to_string()),
        ),
        Attribute::new(
            "printer-uri",
            Value::Uri("http://127.0.0.1:47633/p/1".to_string()),
        ),
    ];
    let mut request = request;
    request.groups = vec![AttributeGroup::new(GroupTag::Operation, operation)];
    encode(&IppMessage::Request(request))
}

/// Reads the value of an attribute out of an IPP answer.
///
/// The answer is parsed by the parser of the crate, so the test does not need
/// a second implementation of the format.
fn attribute_value(bytes: &[u8], name: &str) -> Option<String> {
    let (message, _) = rusty_ipp::parse::parse(bytes).ok()?;
    let attribute = message
        .groups()
        .iter()
        .flat_map(|g| &g.attributes)
        .find(|a| a.name == name)?;
    attribute
        .values
        .first()
        .and_then(|value| value.as_str().map(str::to_string))
}

/// The status code of an IPP response.
fn status_code(bytes: &[u8]) -> u16 {
    assert!(bytes.len() >= 4, "the response is too short");
    u16::from_be_bytes([bytes[2], bytes[3]])
}

#[test]
fn the_answer_carries_the_name_of_the_printer_out_of_the_file() {
    let root = std::env::temp_dir().join(format!(
        "rusty-spike-name-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&root).expect("the directory of the test");
    let name_file = root.join("printer-name.txt");
    std::fs::write(&name_file, "rusty-spike-127-0-0-1\n").expect("the name file");

    let spike = Spike::start_with(Some(&name_file));

    let (http_status, body) = post(&spike.url("/p/1"), &get_printer_attributes());
    assert_eq!(http_status, 200);
    assert_eq!(
        attribute_value(&body, "printer-name").as_deref(),
        Some("rusty-spike-127-0-0-1"),
        "the answer must carry the name of the printer"
    );
}

#[test]
fn a_print_job_is_saved_in_the_spool_and_answered_with_successful_ok() {
    let spike = Spike::start();
    let document = b"%PDF-1.4\n% a test document\n%%EOF\n";

    let (http_status, body) = post(
        &spike.url("/p/1"),
        &print_job(Some("application/pdf"), document),
    );

    assert_eq!(http_status, 200);
    assert_eq!(
        status_code(&body),
        0x0000,
        "the IPP status must be successful-ok"
    );

    let files = spike.spooled();
    assert_eq!(files.len(), 1, "exactly one document must be in the spool");
    let saved = std::fs::read(&files[0]).expect("the saved document");
    assert_eq!(saved, document, "the document must arrive intact");
}

#[test]
fn the_log_holds_the_request_the_format_and_a_hex_dump() {
    let spike = Spike::start();
    let document = b"%PDF-1.4\n% a test document\n%%EOF\n";

    post(
        &spike.url("/p/1"),
        &print_job(Some("application/pdf"), document),
    );

    let log = spike.log();
    assert!(
        log.contains("operation: 0x0002"),
        "the operation must be logged"
    );
    assert!(log.contains("printer-uri"), "the attributes must be logged");
    assert!(
        log.contains("document-format: application/pdf"),
        "the format must be logged"
    );
    assert!(
        log.contains("25 50 44 46"),
        "the head of the document must be hex-dumped"
    );
    assert!(
        log.contains("content-type: application/ipp"),
        "the headers must be logged"
    );
}

#[test]
fn a_print_job_without_a_document_format_is_accepted() {
    let spike = Spike::start();
    let document = b"%PDF-1.4\n% a test document\n%%EOF\n";

    let (http_status, body) = post(&spike.url("/p/1"), &print_job(None, document));

    assert_eq!(http_status, 200);
    assert_eq!(
        status_code(&body),
        0x0000,
        "a job without a format must use the default format"
    );
    assert_eq!(spike.spooled().len(), 1);
}

#[test]
fn a_document_in_a_format_that_is_not_advertised_is_rejected() {
    let spike = Spike::start();
    let document = b"%PDF-1.4\n% a test document\n%%EOF\n";

    let (http_status, body) = post(
        &spike.url("/p/1"),
        &print_job(Some("application/x-not-a-print-format"), document),
    );

    assert_eq!(http_status, 200);
    assert_eq!(
        status_code(&body),
        0x0408,
        "the status must be client-error-document-format-not-supported"
    );
    assert!(
        spike.spooled().is_empty(),
        "a rejected job must not be saved"
    );
}

#[test]
fn a_get_printer_attributes_request_is_answered_with_the_printer_attributes() {
    let spike = Spike::start();

    let mut request = rusty_ipp::encode::new_request(0x000b, 7);
    request.groups = vec![AttributeGroup::new(
        GroupTag::Operation,
        vec![
            Attribute::new("attributes-charset", Value::Charset("utf-8".to_string())),
            Attribute::new(
                "attributes-natural-language",
                Value::NaturalLanguage("en-us".to_string()),
            ),
            Attribute::new(
                "printer-uri",
                Value::Uri("http://127.0.0.1:47633/p/1".to_string()),
            ),
        ],
    )];

    let (http_status, body) = post(&spike.url("/p/1"), &encode(&IppMessage::Request(request)));

    assert_eq!(http_status, 200);
    assert_eq!(status_code(&body), 0x0000);

    let (parsed, _) = rusty_ipp::parse_response(&body).expect("the response must parse");
    assert!(
        parsed.attribute("printer-name").is_some(),
        "the response must carry the printer name"
    );
    assert!(
        parsed.attribute("document-format-supported").is_some(),
        "the response must carry the supported formats"
    );
}

#[test]
fn a_body_that_is_not_an_ipp_message_is_answered_with_bad_request() {
    let spike = Spike::start();

    let (http_status, _) = post(&spike.url("/p/1"), b"this is not an IPP message");

    assert_eq!(http_status, 400);
    assert!(spike.spooled().is_empty());
}

#[test]
fn every_job_gets_its_own_file_and_its_own_job_id() {
    let spike = Spike::start();
    let document = b"%PDF-1.4\n%%EOF\n";

    let (_, first) = post(
        &spike.url("/p/1"),
        &print_job(Some("application/pdf"), document),
    );
    let (_, second) = post(
        &spike.url("/p/1"),
        &print_job(Some("application/pdf"), document),
    );

    let files = spike.spooled();
    assert_eq!(files.len(), 2, "every job must get its own file");

    let first_id = job_id(&first);
    let second_id = job_id(&second);
    assert_ne!(first_id, second_id, "every job must get its own job-id");
}

/// The `job-id` of a Print-Job response.
fn job_id(bytes: &[u8]) -> i32 {
    let (parsed, _) = rusty_ipp::parse_response(bytes).expect("the response must parse");
    parsed
        .attribute("job-id")
        .and_then(|attribute| attribute.first())
        .and_then(Value::as_i32)
        .expect("the response must carry a job-id")
}

/// A response that the spike builds itself must be a valid IPP message.
#[test]
fn the_response_helper_of_the_codec_is_used_consistently() {
    let response = ok_response(
        1,
        vec![AttributeGroup::new(
            GroupTag::Printer,
            vec![Attribute::new("printer-name", Value::Name("test".into()))],
        )],
    );
    let bytes = encode(&response);
    let (parsed, _) = rusty_ipp::parse_response(&bytes).expect("the response must parse");
    assert_eq!(parsed.request_id(), 1);
}
