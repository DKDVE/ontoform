//! `ontoform serve` (spec 04): the ontology over MCP on stdio.
//!
//! The tool logic is synchronous and knows nothing of MCP; rmcp is used only by the server.

#![allow(dead_code)] // Used by the tools, added in a later step of the plan.

mod error;
mod index;
mod paths;
mod search;

pub use error::{CallError, ServeError};
pub use index::Index;
