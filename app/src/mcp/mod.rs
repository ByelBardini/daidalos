//! O servidor MCP (`daidalos-app --mcp`): uma IA instalada no computador opera a
//! biblioteca local e o mapa por stdio, sem janela. O stdout é só do protocolo;
//! o log vai ao stderr.

mod catalog;
mod edit_session;
mod export;
mod failure;
mod floor;
mod imports;
mod layers;
mod library_tools;
mod lifetime;
mod lights;
mod map_read;
mod objects;
mod ports;
mod reply;
mod schema;
mod serve;
mod server;
mod view;
mod walls;

#[cfg(test)]
pub(crate) mod test_support;

pub use ports::{AssetStores, McpPorts};
pub use serve::{McpError, run, serve};
