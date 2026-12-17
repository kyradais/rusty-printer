//! The client of rusty-printer.
//!
//! The client talks to the servers over HTTPS and it trusts one certificate per server: the
//! one whose fingerprint was pinned when the client paired (BLUEPRINT §5.2).
//!
//! The pieces:
//!
//! - [`config`]: the list of the servers the client knows, in TOML.
//! - [`api_client`]: the HTTPS calls, with the pinning of the certificate.
//! - [`pairing`]: the pairing with a server and the pinning.
//! - [`discovery`]: the finding of the servers on the network.
//! - [`spool`]: the folder of the documents that wait to be printed.

pub mod api_client;
pub mod config;
pub mod discovery;
pub mod pairing;
pub mod spool;
