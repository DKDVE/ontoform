//! `ontoform serve` (spec 04): the ontology over MCP on stdio.
//!
//! Four read-only tools — `search_concepts`, `get_concept`, `explain_metric`, `join_path` —
//! and the ontology file as the resource `ontoform://ontology` (04.1). The tool logic in
//! [`call_tool`] is synchronous and knows nothing of MCP; rmcp is used only by
//! [`serve_stdio`]. The server never changes the ontology, never queries a database and never
//! calls an LLM (04.3); it answers from the file as read at start (04.4).

mod error;
mod index;
mod paths;
mod search;
mod server;
mod tools;

pub use error::{CallError, ServeError};
pub use index::Index;
pub use server::{serve_stdio, RESOURCE_URI};
pub use tools::{call_tool, tool_specs, ToolOutput, ToolSpec};
