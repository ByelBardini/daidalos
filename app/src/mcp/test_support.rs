//! Fábricas dos testes das ferramentas: servidor sobre um banco em arquivo numa
//! pasta temporária, stores reais nela, relógio parado e ids em sequência.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use daidalos_api::library::UnixMillis;
use rmcp::handler::server::wrapper::Parameters;
use serde::de::DeserializeOwned;

use super::server::DaidalosServer;
use super::{AssetStores, McpPorts};
use crate::services::{
    InMemoryAssetTagStore, InMemoryExportSink, InMemoryKitStore, InMemoryObjectStore,
    InMemoryScatterSetStore, InMemoryTextureStore, LibraryRepository, LocalAssetTagStore,
    LocalDatabase, LocalKitStore, LocalLibraryRepository, LocalObjectStore, LocalScatterSetStore,
    LocalTextureStore, library_path,
};
use crate::test_support::{FixedWallClock, SequentialIdSource};

const NOW: i64 = 1_767_225_600_000;

/// Uma pasta temporária, apagada no fim.
pub(crate) struct TempFolder(PathBuf);

impl TempFolder {
    pub(crate) fn new() -> Self {
        let path = std::env::temp_dir().join(format!("daidalos-mcp-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // O SQLite solta o arquivo numa thread própria, um instante depois.
        for _ in 0..50 {
            if std::fs::remove_dir_all(&self.0).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Stores só em memória.
pub(super) fn memory_stores() -> AssetStores {
    AssetStores {
        textures: Arc::new(InMemoryTextureStore::default()),
        objects: Arc::new(InMemoryObjectStore::default()),
        kits: Arc::new(InMemoryKitStore::default()),
        tags: Arc::new(InMemoryAssetTagStore::default()),
        scatter_sets: Arc::new(InMemoryScatterSetStore::default()),
    }
}

fn stores_under(root: &Path) -> AssetStores {
    AssetStores {
        textures: Arc::new(LocalTextureStore::at(root.join("textures"))),
        objects: Arc::new(LocalObjectStore::at(root.join("objects"))),
        kits: Arc::new(LocalKitStore::at(root.join("kits"))),
        tags: Arc::new(LocalAssetTagStore::at(root.join("objects"))),
        scatter_sets: Arc::new(LocalScatterSetStore::at(root.join("objects"))),
    }
}

/// Os parâmetros de uma ferramenta, lidos do JSON como o protocolo os lê.
pub(super) fn params<T: DeserializeOwned>(json: serde_json::Value) -> Parameters<T> {
    Parameters(serde_json::from_value(json).unwrap())
}

/// O servidor de teste e o que os testes conferem por fora dele.
#[allow(
    dead_code,
    reason = "relógio, sink e pasta servem às ferramentas de cada módulo"
)]
pub(super) struct TestMcp {
    pub(super) server: DaidalosServer,
    pub(super) ports: Arc<McpPorts>,
    pub(super) clock: Arc<FixedWallClock>,
    pub(super) sink: Arc<InMemoryExportSink>,
    // Por último: o banco é solto antes de a pasta ser apagada.
    pub(super) folder: TempFolder,
}

impl TestMcp {
    /// O mesmo servidor sobre outra biblioteca (o fake roteirizado).
    pub(super) async fn over(library: Arc<dyn LibraryRepository>) -> Self {
        let mut mcp = Self::new().await;
        let ports = McpPorts {
            library,
            ..(*mcp.ports).clone()
        };
        mcp.server = DaidalosServer::new(Arc::new(ports));
        mcp.ports = mcp.server.ports.clone();
        mcp
    }

    pub(super) async fn new() -> Self {
        let folder = TempFolder::new();
        let database = LocalDatabase::open(&library_path(folder.path()))
            .await
            .unwrap();
        let ids = Arc::new(SequentialIdSource::default());
        let clock = Arc::new(FixedWallClock::at(UnixMillis::new(NOW)));
        let sink = Arc::new(InMemoryExportSink::default());
        let app_dir = folder.path().join(".daidalos");
        let ports = McpPorts {
            library: Arc::new(LocalLibraryRepository::new(
                database,
                ids.clone(),
                clock.clone(),
            )),
            ids,
            clock: clock.clone(),
            stores: stores_under(&app_dir),
            export_sink: sink.clone(),
            export_dir: Some(folder.path().join("pictures")),
            app_dir,
        };
        let server = DaidalosServer::new(Arc::new(ports));
        Self {
            ports: server.ports.clone(),
            server,
            clock,
            sink,
            folder,
        }
    }
}
