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
//! - [`installer`]: the local Windows printers, one per profile.
//! - [`uploader`]: the sending of the documents to the server.
//! - [`service`]: the watcher and the uploader, working together.
//! - [`spool_watcher`]: the loop that watches the ports and sends the documents.
//! - [`print_watcher`]: the same loop, running next to the dashboard.
//! - [`installed`]: the list of the printers that are on this machine.
//! - [`windows_service`]: the service of Windows that watches the ports.
//! - [`commands_s07`]: the commands of the service.
//! - [`control_api`]: the dashboard of the client and the API it uses.
//! - [`tray`]: the icon in the corner of the screen and its menu.

pub mod api_client;
pub mod commands_s07;
pub mod control_api;
pub mod tray;
pub mod config;
pub mod discovery;
pub mod installed;
pub mod installer;
pub mod pairing;
pub mod print_watcher;
pub mod service;
pub mod spool;
pub mod spool_watcher;
pub mod uploader;
pub mod windows_service;
