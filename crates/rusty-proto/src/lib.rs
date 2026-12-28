//! Shared types for rusty-printer: API DTOs, job states, error codes, constants.

pub mod api;
pub mod options;
pub mod runlog;

pub const DEFAULT_API_PORT: u16 = 47631;
pub const DEFAULT_DISCOVERY_PORT: u16 = 47632;
pub const DEFAULT_CLIENT_IPP_PORT: u16 = 47633;
