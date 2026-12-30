//! Mixed search: several search engines asked at once, their results merged,
//! and the AI clients on this computer that it is put into.

pub mod clients;
pub mod config;
pub mod http;
pub mod mix;
pub mod page;
mod remote_mcp;
pub mod sources;
pub mod why;
