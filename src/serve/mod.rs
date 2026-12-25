//! `ontoform serve` (spec 04): the ontology over MCP on stdio.
//!
//! The tool logic in [`call_tool`] is synchronous and knows nothing of MCP; rmcp is used only
//! by the server.

mod error;
mod index;
mod paths;
mod search;
mod tools;

pub use error::{CallError, ServeError};
pub use index::Index;
pub use tools::{call_tool, tool_specs, ToolOutput, ToolSpec};
