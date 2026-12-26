//! Errors of `serve` (spec 04).

use thiserror::Error;

/// Why the server stopped with an error.
#[derive(Debug, Error)]
pub enum ServeError {
    /// The stdio transport or the MCP session failed.
    #[error("MCP transport: {0}")]
    Transport(String),
}

/// A `tools/call` that cannot be routed to a tool; the server answers it with a JSON-RPC
/// error (`-32602`). Every other failure of a call is an `isError: true` result.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CallError {
    /// No tool has this name.
    #[error("unknown tool `{0}`")]
    UnknownTool(String),
}
