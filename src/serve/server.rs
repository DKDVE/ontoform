//! The MCP side of `serve` (spec 04, plan, Design, Server): rmcp's `ServerHandler`, written by
//! hand, over the stdio transport (04.2).
//!
//! No tracing subscriber is installed, so stdout carries only rmcp's JSON-RPC lines (AC1).

use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListResourcesResult, ListToolsResult, PaginatedRequestParams, ReadResourceRequestParams,
    ReadResourceResponse, ReadResourceResult, Resource, ResourceContents, ServerCapabilities,
    ServerConfig, Tool,
};
use rmcp::service::{QuitReason, RequestContext};
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Map, Value};

use super::error::{CallError, ServeError};
use super::index::Index;
use super::tools::{call_tool, tool_specs};

/// The URI of the one resource, the ontology file (D6). A `file://` URI would differ per
/// machine.
pub const RESOURCE_URI: &str = "ontoform://ontology";

/// The ontology file's MIME type.
const MIME_TYPE: &str = "application/toml";

/// The handler: shared, read-only state only, so every future is `Send` (D7).
#[derive(Debug, Clone)]
struct OntologyServer {
    index: Arc<Index>,
}

impl ServerHandler for OntologyServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_resources()
                .enable_tools()
                .build(),
        )
        .with_server_info(Implementation::new("ontoform", env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let tools = tool_specs()
            .into_iter()
            .map(|spec| {
                let schema = match spec.input_schema {
                    Value::Object(map) => map,
                    _ => Map::new(),
                };
                Tool::new(spec.name, spec.description, schema)
            })
            .collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        // A call without `arguments` is an empty map, so a missing field gets the usual text.
        let arguments = request.arguments.unwrap_or_default();
        match call_tool(&self.index, &request.name, &arguments) {
            Ok(output) => {
                let content = vec![ContentBlock::text(output.text)];
                Ok(if output.is_error {
                    CallToolResult::error(content)
                } else {
                    CallToolResult::success(content)
                }
                .into())
            }
            Err(error @ CallError::UnknownTool(_)) => {
                Err(ErrorData::invalid_params(error.to_string(), None))
            }
        }
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(vec![Resource::new(
            RESOURCE_URI,
            self.index.file_name(),
        )
        .with_mime_type(MIME_TYPE)]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        if request.uri != RESOURCE_URI {
            return Err(ErrorData::resource_not_found(
                format!("unknown resource `{}`", request.uri),
                None,
            ));
        }
        Ok(ReadResourceResult::new(vec![ResourceContents::text(
            self.index.source(),
            RESOURCE_URI,
        )
        .with_mime_type(MIME_TYPE)])
        .into())
    }
}

/// Serves `index` over MCP on stdin and stdout until stdin closes.
///
/// # Errors
///
/// [`ServeError::Transport`] if the session cannot start or ends abnormally.
pub async fn serve_stdio(index: Arc<Index>) -> Result<(), ServeError> {
    let service = OntologyServer { index }
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|e| ServeError::Transport(e.to_string()))?;
    match service.waiting().await {
        Ok(QuitReason::JoinError(e)) | Err(e) => Err(ServeError::Transport(e.to_string())),
        Ok(_) => Ok(()),
    }
}
