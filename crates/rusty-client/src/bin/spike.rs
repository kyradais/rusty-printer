//! S02 spike: a tiny loopback IPP listener.
//!
//! This binary exists only to answer the questions of BLUEPRINT S02. It is not
//! part of the product and it must not grow into one.
//!
//! It listens on `127.0.0.1:47633` and implements the three operations the
//! spike needs:
//!
//! - `Get-Printer-Attributes` (0x000b) — answers with the printer attributes.
//! - `Validate-Job` (0x0004) — answers `successful-ok` without a document.
//! - `Print-Job` (0x0002) — saves the document body into `spool/` and answers
//!   `successful-ok` with a job-id.
//!
//! Every request is logged in full: the HTTP headers, the operation, every
//! attribute group, the `document-format` and a hex dump of the first bytes of
//! the document. The log goes to stdout and to `spike/spike.log`.
//!
//! Run it:
//!
//! ```text
//! cargo run -p rusty-client --bin spike
//! cargo run -p rusty-client --bin spike -- --port 47633 --spool ./spool
//! ```
//!
//! The advertised `document-format-supported` can be changed at runtime to
//! observe what Windows sends:
//!
//! ```text
//! cargo run -p rusty-client --bin spike -- --formats application/pdf
//! cargo run -p rusty-client --bin spike -- --formats application/pdf,image/urf
//! ```

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri};
use axum::response::IntoResponse;
use axum::Router;
use rusty_ipp::message::{Attribute, AttributeGroup, IppMessage};
use rusty_ipp::tag::GroupTag;
use rusty_ipp::value::Value;
use rusty_ipp::{encode, error_response_with_version, ok_response_with_version, parse_request};

/// The operation ids of RFC 8011 Table 19.
const OP_PRINT_JOB: u16 = 0x0002;
const OP_VALIDATE_JOB: u16 = 0x0004;
const OP_GET_PRINTER_ATTRIBUTES: u16 = 0x000b;

/// The status code of `client-error-document-format-not-supported` (RFC 8011 §5.4.1).
const STATUS_DOCUMENT_FORMAT_NOT_SUPPORTED: u16 = 0x0408;

/// How many bytes of a request, an answer or a document go into the log as a
/// hex dump.
///
/// The request of Windows is 577 bytes, so a short dump hides the interesting
/// part: the groups and the attributes that come after the header.
// The answer of the printer holds about 3 kB with every attribute of the
// driver in it, so a smaller dump cuts the last attributes away and they
// cannot be read.
const HEX_DUMP_BYTES: usize = 8192;

/// The size of the log line buffer, so a huge header cannot blow up the log.
const MAX_LOG_LINE: usize = 8192;

struct Config {
    /// The port the listener binds to.
    port: u16,
    /// The advertised `document-format-supported` values.
    formats: Vec<String>,
    /// Where the documents are saved.
    spool: PathBuf,
    /// The name of the printer in the answer.
    ///
    /// It has to be the name the printer has on the machine of the human: the
    /// Windows spooler compares it with the name of the printer it holds.
    printer_name: String,
    /// A file with the name of the printer in it.
    ///
    /// The runner writes the name there once the printer is installed, and the
    /// listener reads it on every request. The listener is started before the
    /// install, so the name is not known when it starts.
    printer_name_file: Option<PathBuf>,
    /// Where the log is written.
    log: PathBuf,
}

#[derive(Clone)]
struct AppState {
    config: Arc<Config>,
    /// The counter of the saved jobs, so every job gets its own number.
    job_counter: Arc<AtomicU64>,
    /// The log file, opened once.
    log: Arc<Mutex<Option<std::fs::File>>>,
}

use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut port: u16 = 47633;
    // The list is wide on purpose: the spike must accept whatever Windows
    // sends, because the question of S02 is which format Windows picks. The
    // log records the format of every job, so nothing is lost by accepting
    // them all.
    let mut formats: Vec<String> = vec![
        "application/pdf".to_string(),
        "application/urf".to_string(),
        "application/pcl".to_string(),
        "application/postscript".to_string(),
        "image/urf".to_string(),
        "image/pcl".to_string(),
    ];
    let mut spool = PathBuf::from("spool");
    let mut log = PathBuf::from("spike/spike.log");
    let mut printer_name = "rusty-printer spike".to_string();
    let mut printer_name_file: Option<PathBuf> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => {
                port = args
                    .next()
                    .ok_or("--port needs a value")?
                    .parse()
                    .map_err(|_| "--port must be a number")?;
            }
            "--formats" => {
                let value = args.next().ok_or("--formats needs a value")?;
                formats = value
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            "--spool" => spool = PathBuf::from(args.next().ok_or("--spool needs a value")?),
            "--printer-name" => printer_name = args.next().ok_or("--printer-name needs a value")?,
            "--printer-name-file" => {
                printer_name_file = Some(PathBuf::from(
                    args.next().ok_or("--printer-name-file needs a value")?,
                ))
            }
            "--log" => log = PathBuf::from(args.next().ok_or("--log needs a value")?),
            "--help" | "-h" => {
                println!(
                    "usage: spike [--port N] [--formats a,b] [--spool DIR] [--log FILE] \
                     [--printer-name NAME] [--printer-name-file FILE]"
                );
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }

    let config = Arc::new(Config {
        port,
        formats,
        spool,
        printer_name,
        printer_name_file,
        log,
    });
    let state = AppState {
        config: Arc::clone(&config),
        job_counter: Arc::new(AtomicU64::new(0)),
        log: Arc::new(Mutex::new(None)),
    };

    if let Some(parent) = state.config.log.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::create_dir_all(&state.config.spool)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&state.config.log)?;
    *state.log.lock().expect("the log mutex is not poisoned") = Some(file);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let app = Router::new().fallback(handle_request).with_state(state);

    println!("spike listening on http://{addr}");
    println!("  spool: {}", config.spool.display());
    println!("  log:   {}", config.log.display());
    println!("  document-format-supported: {}", config.formats.join(", "));
    println!("  printer-name: {}", config.printer_name);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

/// Every path is handled the same way: Windows may POST to `/p/<id>` or to
/// `/`, and the spike must not care.
async fn handle_request(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let state = state.clone();
    match handle(&state, &peer, &method, &uri, &headers, &body).await {
        Ok(response) => response,
        Err(message) => {
            state.write_log(&format!("ERROR: {message}"));
            (
                StatusCode::BAD_REQUEST,
                [(
                    HeaderName::from_static("content-type"),
                    HeaderValue::from_static("text/plain; charset=utf-8"),
                )],
                message,
            )
                .into_response()
        }
    }
}

async fn handle(
    state: &AppState,
    peer: &SocketAddr,
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<axum::response::Response, String> {
    let mut log = String::new();
    log.push_str("\n================================================================\n");
    log.push_str(&format!("request from {peer}\n"));
    log.push_str(&format!("method: {method}\n"));
    log.push_str(&format!("uri: {}\n", uri.path()));
    log.push_str(&format!("query: {}\n", uri.query().unwrap_or("<none>")));
    log.push_str("headers:\n");
    for (name, value) in headers {
        log.push_str(&format!(
            "  {name}: {}\n",
            value.to_str().unwrap_or("<not utf-8>")
        ));
    }

    let (message, document) = match parse_request(body) {
        Ok(parsed) => parsed,
        Err(error) => {
            // The raw bytes go into the log: without them the next run has
            // nothing to work with.
            state.write_log(&format!(
                "ERROR: the request is not a valid IPP message: {error}\n\
                 the raw bytes of the request:\n{}",
                hex_dump(&body[..body.len().min(HEX_DUMP_BYTES)])
            ));
            return Err(format!("the request is not a valid IPP message: {error}"));
        }
    };

    let IppMessage::Request(request) = &message else {
        return Err("the message is not a request".to_string());
    };

    log.push_str(&format!("operation: 0x{:04x}\n", request.operation_id));
    log.push_str(&format!("request-id: {}\n", request.request_id));
    log.push_str("attributes:\n");
    for group in message.groups() {
        log.push_str(&format!("  group {:?}:\n", group.tag));
        for attribute in &group.attributes {
            log.push_str(&format!("    {}\n", attribute.name));
            for value in &attribute.values {
                log.push_str(&format!("      {value:?}\n"));
            }
        }
    }

    let document_format = message
        .attribute("document-format")
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .map(str::to_string);

    log.push_str(&format!(
        "document-format: {}\n",
        document_format.as_deref().unwrap_or("<none>")
    ));
    log.push_str("the raw bytes of the request:\n");
    log.push_str(&hex_dump(&body[..body.len().min(HEX_DUMP_BYTES)]));
    log.push_str(&format!("document length: {} bytes\n", document.len()));
    log.push_str("document head (hex):\n");
    log.push_str(&hex_dump(&document[..document.len().min(HEX_DUMP_BYTES)]));

    state.write_log(&log);

    // The printer-uri of the request is the identity of the printer, so the
    // answer must use the very same uri. Windows compares the two.
    let requested_uri = message
        .attribute("printer-uri")
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .map(str::to_string);

    // The version of the response has to be the version of the request, or a
    // client that asked in IPP 2.0 refuses the answer.
    let version = request.version;

    match request.operation_id {
        OP_GET_PRINTER_ATTRIBUTES => Ok(ipp_response(
            state,
            version,
            request.request_id,
            printer_attributes(state, requested_uri.as_deref()),
        )),
        OP_VALIDATE_JOB => {
            // The answer needs a job group with the job attributes, so the
            // client knows where the job is.
            let job_uri = format!("http://127.0.0.1:{}/jobs/1", state.config.port);
            let groups = vec![AttributeGroup::new(
                GroupTag::Job,
                vec![
                    Attribute::new("job-uri", Value::Uri(job_uri)),
                    Attribute::new("job-id", Value::Integer(1)),
                    Attribute::new("job-state", Value::Enum(3)),
                    Attribute::new("job-state-reasons", Value::Enum(0)),
                ],
            )];
            Ok(ipp_response(state, version, request.request_id, groups))
        }
        OP_PRINT_JOB => {
            // Windows may leave the document-format out. Then the default
            // format is the one that applies (RFC 8011 §4.2.5).
            let format = document_format.unwrap_or_else(|| state.default_format());
            if !state.config.formats.iter().any(|f| f == &format) {
                let response = error_response_with_version(
                    version,
                    request.request_id,
                    STATUS_DOCUMENT_FORMAT_NOT_SUPPORTED,
                    &format!("the document format {format} is not supported"),
                );
                return Ok(encode_logged_response(state, response));
            }

            let printer_uri = requested_uri
                .as_deref()
                .map(str::to_string)
                .unwrap_or_else(|| format!("http://127.0.0.1:{}/p/1", state.config.port));

            let job_id = state.job_counter.fetch_add(1, Ordering::SeqCst) + 1;
            let path = state.config.spool.join(format!("job-{job_id}.bin"));
            if let Err(error) = std::fs::write(&path, document) {
                return Err(format!("the document could not be saved: {error}"));
            }
            state.write_log(&format!("saved the document to {}\n", path.display()));

            let job_uri = format!("http://127.0.0.1:{}/jobs/{job_id}", state.config.port);
            let groups = vec![AttributeGroup::new(
                GroupTag::Job,
                vec![
                    Attribute::new("job-uri", Value::Uri(job_uri.clone())),
                    Attribute::new("job-id", Value::Integer(job_id as i32)),
                    Attribute::new("job-printer-uri", Value::Uri(printer_uri)),
                    // 3 is "processing", 9 is "completed". The job is already
                    // in the spool, so it is completed.
                    Attribute::new("job-state", Value::Enum(9)),
                    // RFC 8011 §5.3: job-state-reasons is an enum.
                    Attribute::new("job-state-reasons", Value::Enum(0)),
                    Attribute::new("job-k-octets", Value::Integer(1024)),
                ],
            )];
            Ok(ipp_response(state, version, request.request_id, groups))
        }
        other => {
            let response = error_response_with_version(
                version,
                request.request_id,
                0x0401,
                &format!("the operation 0x{other:04x} is not implemented in the spike"),
            );
            Ok(encode_logged_response(state, response))
        }
    }
}

/// The printer attributes of the spike.
///
/// The set is deliberately minimal. The spike answers the question "which
/// attributes does Windows need to accept the printer and to show the duplex,
/// paper and colour options", so the list must be short enough to read and
/// complete enough to be accepted.
fn printer_attributes(state: &AppState, requested_uri: Option<&str>) -> Vec<AttributeGroup> {
    let uri = requested_uri
        .map(str::to_string)
        .unwrap_or_else(|| format!("http://127.0.0.1:{}/p/1", state.config.port));

    vec![
        AttributeGroup::new(
            GroupTag::Printer,
            vec![
                Attribute::new("printer-name", Value::Name(state.printer_name())),
                Attribute::new("printer-uri", Value::Uri(uri.clone())),
                Attribute::new("uri-security-supported", Value::Keyword("none".into())),
                Attribute::new("printer-state", Value::Enum(3)),
                // RFC 8011: printer-state-reasons is an enum, not a keyword.
                Attribute::new("printer-state-reasons", Value::Enum(0)),
                Attribute::new("printer-is-accepting-jobs", Value::Boolean(true)),
                Attribute::new("printer-info", Value::Text(state.printer_name())),
                Attribute::many(
                    "operations-supported",
                    vec![
                        Value::Enum(OP_PRINT_JOB as i32),
                        Value::Enum(OP_VALIDATE_JOB as i32),
                        Value::Enum(OP_GET_PRINTER_ATTRIBUTES as i32),
                    ],
                ),
                Attribute::new("printer-uri-supported", Value::Uri(uri.clone())),
                Attribute::many(
                    "ipp-versions-supported",
                    vec![
                        Value::Keyword("1.0".into()),
                        Value::Keyword("1.1".into()),
                        Value::Keyword("2.0".into()),
                    ],
                ),
                Attribute::new("charset-configured", Value::Keyword("utf-8".into())),
                Attribute::many(
                    "charset-supported",
                    vec![
                        Value::Keyword("utf-8".into()),
                        Value::Keyword("us-ascii".into()),
                    ],
                ),
                Attribute::many(
                    "media-supported",
                    vec![
                        Value::Keyword("na_letter".into()),
                        Value::Keyword("na_a4".into()),
                        Value::Keyword("iso_a4".into()),
                    ],
                ),
                Attribute::new("media-default", Value::Keyword("na_letter".into())),
                Attribute::many(
                    "print-quality-supported",
                    vec![
                        Value::Keyword("default".into()),
                        Value::Keyword("draft".into()),
                        Value::Keyword("high".into()),
                    ],
                ),
                Attribute::new("print-quality-default", Value::Keyword("default".into())),
                Attribute::many(
                    "orientation-requested-supported",
                    vec![
                        Value::Keyword("portrait".into()),
                        Value::Keyword("landscape".into()),
                    ],
                ),
                Attribute::new("sides-supported", Value::Keyword("one-sided".into())),
                // RFC 8011 §5.4: printer-type is an enum, 3 is a plain printer.
                Attribute::new("printer-type", Value::Enum(3)),
                Attribute::new("color-supported", Value::Boolean(false)),
                Attribute::new("color-default", Value::Boolean(false)),
                Attribute::new("copies-supported", Value::Integer(99)),
                Attribute::new("copies-default", Value::Integer(1)),
                Attribute::many(
                    "number-up-supported",
                    vec![Value::Integer(1), Value::Integer(2)],
                ),
                Attribute::new("number-up-default", Value::Integer(1)),
                Attribute::new("printer-resolution-supported", Value::Integer(600)),
                Attribute::new("printer-resolution-default", Value::Integer(600)),
                Attribute::new(
                    "natural-language-configured",
                    Value::NaturalLanguage("en-us".into()),
                ),
                Attribute::many(
                    "generated-natural-language-supported",
                    vec![Value::NaturalLanguage("en-us".into())],
                ),
                Attribute::many(
                    "uri-authentication-supported",
                    vec![Value::Keyword("none".into())],
                ),
                Attribute::new("job-hold-until", Value::Keyword("none".into())),
                // These are the attributes the run 4 log shows in the
                // requested-attributes of the request of Windows. A missing one
                // makes Windows refuse the printer.
                Attribute::new(
                    "printer-uuid",
                    Value::Uri("urn:uuid:6b1b2c3d-4e5f-4a6b-8c9d-0e1f2a3b4c5d".into()),
                ),
                Attribute::new("printer-info", Value::Text("rusty-printer spike".into())),
                Attribute::new("printer-location", Value::Text("loopback".into())),
                Attribute::new(
                    "printer-make-and-model",
                    Value::Text("Rusty IPP Printer".into()),
                ),
                Attribute::new(
                    "document-format-preferred",
                    Value::MimeMediaType("application/pdf".into()),
                ),
                Attribute::new(
                    "document-format-default",
                    Value::MimeMediaType("application/pdf".into()),
                ),
                Attribute::new("mopria-certified", Value::Boolean(true)),
                Attribute::new("mopria_certified", Value::Boolean(true)),
                Attribute::new("printer-firmware-name", Value::Text("rusty-spike".into())),
                Attribute::new(
                    "printer-firmware-string-version",
                    Value::Text("0.1.0".into()),
                ),
                Attribute::many(
                    "media-type-supported",
                    vec![
                        Value::Keyword("stationery".into()),
                        Value::Keyword("continuous".into()),
                    ],
                ),
                Attribute::new(
                    "printer-device-id",
                    Value::Text("MFG:rusty;MDL:spike".into()),
                ),
                Attribute::many("finishings-supported", vec![Value::Keyword("none".into())]),
            ],
        ),
        AttributeGroup::new(
            GroupTag::Printer,
            vec![
                Attribute::new(
                    "document-format-default",
                    Value::MimeMediaType(state.default_format()),
                ),
                Attribute::many(
                    "document-format-supported",
                    state
                        .config
                        .formats
                        .iter()
                        .map(|f| Value::MimeMediaType(f.clone()))
                        .collect(),
                ),
            ],
        ),
        AttributeGroup::new(
            GroupTag::Job,
            vec![
                Attribute::many(
                    "job-attributes-supported",
                    vec![
                        Value::Keyword("copies".into()),
                        Value::Keyword("finishings".into()),
                        Value::Keyword("job-hold-until".into()),
                        Value::Keyword("media".into()),
                        Value::Keyword("number-up".into()),
                        Value::Keyword("orientation-requested".into()),
                        Value::Keyword("print-quality".into()),
                        Value::Keyword("sides".into()),
                    ],
                ),
                Attribute::many(
                    "job-template-supported",
                    vec![Value::Keyword("copies".into())],
                ),
            ],
        ),
        AttributeGroup::new(
            GroupTag::Printer,
            vec![
                Attribute::new("printer-up-time", Value::Integer(1)),
                Attribute::new("queued-job-count", Value::Integer(0)),
                Attribute::new("pdl-override-supported", Value::Keyword("attempt".into())),
            ],
        ),
    ]
}

/// Builds a successful response and encodes it.
fn ipp_response(
    state: &AppState,
    version: (u8, u8),
    request_id: i32,
    groups: Vec<AttributeGroup>,
) -> axum::response::Response {
    encode_logged_response(state, ok_response_with_version(version, request_id, groups))
}

/// Encodes an IPP message into an HTTP response with the right content type,
/// and puts the bytes of the answer into the log.
///
/// The bytes of the answer matter: when Windows refuses it, nothing says why
/// except the bytes.
fn encode_logged_response(state: &AppState, message: IppMessage) -> axum::response::Response {
    let bytes = encode(&message);
    state.write_log(&format!(
        "the answer:\n{}",
        hex_dump(&bytes[..bytes.len().min(HEX_DUMP_BYTES)])
    ));
    (
        StatusCode::OK,
        [(
            HeaderName::from_static("content-type"),
            HeaderValue::from_static("application/ipp"),
        )],
        bytes,
    )
        .into_response()
}

impl AppState {
    /// The name of the printer for the answer.
    ///
    /// The file wins over the value from the command line, because the runner
    /// writes the name of the printer there once it is installed.
    fn printer_name(&self) -> String {
        if let Some(path) = &self.config.printer_name_file {
            if let Ok(text) = std::fs::read_to_string(path) {
                let name = text.trim();
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
        self.config.printer_name.clone()
    }

    /// The format that applies when the client does not name one.
    fn default_format(&self) -> String {
        self.config
            .formats
            .first()
            .cloned()
            .unwrap_or_else(|| "application/pdf".to_string())
    }

    /// Appends a line to the log and to stdout.
    fn write_log(&self, text: &str) {
        let text = if text.len() > MAX_LOG_LINE {
            &text[..MAX_LOG_LINE]
        } else {
            text
        };
        println!("{text}");
        if let Ok(mut guard) = self.log.lock() {
            if let Some(file) = guard.as_mut() {
                use std::io::Write;
                let _ = file.write_all(text.as_bytes());
                let _ = file.flush();
            }
        }
    }
}

/// Formats bytes as a hex dump with an offset column.
fn hex_dump(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (index, chunk) in bytes.chunks(16).enumerate() {
        out.push_str(&format!("  {:08x}  ", index * 16));
        for byte in chunk {
            out.push_str(&format!("{byte:02x} "));
        }
        for _ in chunk.len()..16 {
            out.push_str("   ");
        }
        out.push(' ');
        for byte in chunk {
            let c = if byte.is_ascii_graphic() || *byte == b' ' {
                *byte as char
            } else {
                '.'
            };
            out.push(c);
        }
        out.push('\n');
    }
    out
}
