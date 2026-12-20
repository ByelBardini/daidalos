//! O que as ferramentas usam de fora: biblioteca, ids, relógio, stores e pastas.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::McpError;
use crate::services::{
    AssetTagStore, ExportSink, IdSource, KitStore, LibraryRepository, LocalDatabase,
    LocalExportSink, LocalLibraryRepository, ObjectStore, ScatterSetStore, SystemWallClock,
    TextureStore, UuidV7IdSource, WallClock, awaits_migration, data_base, library_path,
};

/// Os stores de arquivos que o binário já monta para a janela.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use daidalos_app::mcp::AssetStores;
/// use daidalos_app::services::{
///     InMemoryAssetTagStore, InMemoryKitStore, InMemoryObjectStore, InMemoryScatterSetStore,
///     InMemoryTextureStore,
/// };
///
/// let stores = AssetStores {
///     textures: Arc::new(InMemoryTextureStore::default()),
///     objects: Arc::new(InMemoryObjectStore::default()),
///     kits: Arc::new(InMemoryKitStore::default()),
///     tags: Arc::new(InMemoryAssetTagStore::default()),
///     scatter_sets: Arc::new(InMemoryScatterSetStore::default()),
/// };
/// ```
#[derive(Clone)]
pub struct AssetStores {
    /// Texturas enviadas, por hash.
    pub textures: Arc<dyn TextureStore + Send + Sync>,
    /// Objetos importados.
    pub objects: Arc<dyn ObjectStore + Send + Sync>,
    /// Índice dos kits.
    pub kits: Arc<dyn KitStore>,
    /// Tags dos objetos.
    pub tags: Arc<dyn AssetTagStore>,
    /// Conjuntos salvos da Dispersão.
    pub scatter_sets: Arc<dyn ScatterSetStore>,
}

/// As portas do servidor MCP.
///
/// # Examples
///
/// ```no_run
/// # async fn open(stores: daidalos_app::mcp::AssetStores) -> Result<(), daidalos_app::mcp::McpError> {
/// let ports = daidalos_app::mcp::McpPorts::local(stores).await?;
/// daidalos_app::mcp::run(ports).await?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct McpPorts {
    /// Mapas, pastas, tags e lixeira.
    pub library: Arc<dyn LibraryRepository>,
    /// Os ids novos do documento e da biblioteca.
    pub ids: Arc<dyn IdSource>,
    /// O relógio de parede.
    pub clock: Arc<dyn WallClock>,
    /// Os stores de arquivos.
    pub stores: AssetStores,
    /// Onde a exportação grava os bytes.
    pub export_sink: Arc<dyn ExportSink>,
    /// `<perfil>/.daidalos`: prévias da vista e o `mcp.stop` do instalador.
    pub app_dir: PathBuf,
    /// `<Imagens>/Daidalos`; `None` quando o sistema não tem pasta de imagens.
    pub export_dir: Option<PathBuf>,
}

impl McpPorts {
    /// As portas de verdade: o banco local do app (sem expurgo da lixeira e sem
    /// limpar miniaturas, que são do app), o relógio e os ids do sistema.
    ///
    /// # Errors
    ///
    /// [`McpError`] sem pasta de dados ou se o banco não abrir.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn open(stores: daidalos_app::mcp::AssetStores) -> Result<(), daidalos_app::mcp::McpError> {
    /// let ports = daidalos_app::mcp::McpPorts::local(stores).await?;
    /// assert!(ports.app_dir.ends_with(".daidalos"));
    /// # Ok(())
    /// # }
    /// ```
    pub async fn local(stores: AssetStores) -> Result<Self, McpError> {
        let data_dir = data_base().ok_or(McpError::NoDataDir)?;
        if let Some(old) = dirs::data_dir() {
            refuse_unmoved_library(&old, &data_dir)?;
        }
        let export_dir = dirs::picture_dir().map(|pictures| pictures.join("Daidalos"));
        Self::under(&data_dir, export_dir, stores).await
    }

    async fn under(
        data_dir: &Path,
        export_dir: Option<PathBuf>,
        stores: AssetStores,
    ) -> Result<Self, McpError> {
        let database = LocalDatabase::open(&library_path(data_dir)).await?;
        let ids: Arc<dyn IdSource> = Arc::new(UuidV7IdSource);
        let clock: Arc<dyn WallClock> = Arc::new(SystemWallClock);
        let library = LocalLibraryRepository::new(database, ids.clone(), clock.clone());
        Ok(Self {
            library: Arc::new(library),
            ids,
            clock,
            stores,
            export_sink: Arc::new(LocalExportSink),
            app_dir: data_dir.join(crate::services::APP_FOLDER),
            export_dir,
        })
    }
}

/// Quem copia os dados antigos é o app com janela: o `--mcp` pode estar vendo a
/// cópia privada do `AppData` e criaria ali uma biblioteca errada.
fn refuse_unmoved_library(old_base: &Path, base: &Path) -> Result<(), McpError> {
    if awaits_migration(old_base, base) {
        return Err(McpError::LibraryNotMoved);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::test_support::{TempFolder, memory_stores};

    #[tokio::test]
    async fn the_ports_open_the_app_database_under_the_data_folder() {
        let folder = TempFolder::new();
        let ports = McpPorts::under(folder.path(), None, memory_stores())
            .await
            .unwrap();
        assert!(library_path(folder.path()).is_file());
        assert_eq!(ports.app_dir, folder.path().join(".daidalos"));
        assert_eq!(ports.export_dir, None);
    }

    #[test]
    fn an_old_library_not_yet_moved_stops_the_server_with_what_to_do() {
        let (old, new) = (TempFolder::new(), TempFolder::new());
        assert!(refuse_unmoved_library(old.path(), new.path()).is_ok());
        std::fs::create_dir_all(old.path().join("daidalos")).unwrap();
        std::fs::write(old.path().join("daidalos").join("library.db"), "").unwrap();
        let error = refuse_unmoved_library(old.path(), new.path()).expect_err("refused");
        assert!(
            error.to_string().contains("open the Daidalos app once"),
            "{error}"
        );
    }
}
