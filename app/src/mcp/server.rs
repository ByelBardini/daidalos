//! O handler MCP: soma as ferramentas de cada módulo e diz ao modelo como o mapa
//! funciona.

use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, Implementation, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, ServerHandler, tool_handler};
use tokio::sync::RwLock;

use super::McpPorts;
use super::edit_session::EditSessions;
use super::schema::publish_portable_schemas;

const INSTRUCTIONS: &str = "\
Daidalos is a local editor of RPG battle maps. These tools read and write the same library as \
the desktop app.

Coordinates: 1 unit = 1 grid cell, x grows to the right, y grows DOWN. Fractions are allowed \
(x = 2.5 is the middle of the third column).

A map is a stack of layers, drawn from first to last. Layer types: floor (painted shapes, \
brush strokes and cells), walls (walls with doors and windows), objects (furniture, scenery), \
lighting (point lights and light areas) and notes (game master only, never exported in the \
players' image). A new map already has one layer of each type. A locked layer refuses edits.

Workflow: list_catalog to find textures and objects -> create_map -> edit (floor, walls, \
openings, objects, lights) -> view_map to look at the result, with rulers that show cell \
coordinates -> fix what is wrong (undo_edit reverts your last edit) -> export_map when the \
user wants the file. Deleting a map or a folder only moves it to the trash.";

/// O servidor. Cada módulo acrescenta um `impl` com o próprio roteador.
#[derive(Clone)]
pub(super) struct DaidalosServer {
    pub(super) ports: Arc<McpPorts>,
    #[allow(dead_code, reason = "lido pelas ferramentas de edição")]
    pub(super) sessions: Arc<EditSessions>,
    pub(super) tools: Arc<ToolRouter<Self>>,
    running: Arc<RwLock<()>>,
}

impl DaidalosServer {
    pub(super) fn new(ports: Arc<McpPorts>) -> Self {
        Self {
            sessions: Arc::new(EditSessions::new(ports.clone())),
            ports,
            tools: Arc::new(Self::all_tools()),
            running: Arc::default(),
        }
    }

    /// Cada chamada segura uma leitura enquanto roda; quem pega a escrita sabe
    /// que nenhuma está em andamento.
    pub(super) fn running_calls(&self) -> Arc<RwLock<()>> {
        self.running.clone()
    }

    fn all_tools() -> ToolRouter<Self> {
        let mut tools = Self::every_router();
        publish_portable_schemas(&mut tools);
        tools
    }

    fn every_router() -> ToolRouter<Self> {
        Self::library_router()
            + Self::edit_session_router()
            + Self::map_read_router()
            + Self::layers_router()
            + Self::floor_router()
            + Self::walls_router()
            + Self::objects_router()
            + Self::lights_router()
            + Self::catalog_router()
            + Self::imports_router()
            + Self::view_router()
            + Self::export_router()
    }
}

#[tool_handler(router = self.tools)]
#[expect(
    clippy::unused_async_trait_impl,
    reason = "o `list_tools` gerado pelo `tool_handler` não espera nada"
)]
impl ServerHandler for DaidalosServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("daidalos", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let _running = self.running.read().await;
        let call = ToolCallContext::new(self, request, context);
        self.tools.call(call).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::test_support::TestMcp;

    #[tokio::test]
    async fn the_server_names_itself_and_explains_the_units() {
        let mcp = TestMcp::new().await;
        let info = mcp.server.get_info();
        assert_eq!(info.server_info.name, "daidalos");
        let instructions = info.instructions.unwrap();
        for expected in ["1 grid cell", "y grows DOWN", "lighting", "view_map"] {
            assert!(instructions.contains(expected), "{expected}");
        }
        assert!(!instructions.contains("Claude"), "{instructions}");
    }
}
