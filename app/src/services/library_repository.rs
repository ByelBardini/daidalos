//! A porta da biblioteca: mapas, pastas, tags e lixeira, e a porta que a abre.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use daidalos_api::folders::{
    CreateFolderRequest, FolderListResponse, FolderSummary, UpdateFolderRequest,
};
use daidalos_api::library::{FolderId, MapId, TagId};
use daidalos_api::maps::{
    CreateMapRequest, MapListQuery, MapListResponse, MapResponse, MapSummary, MoveMapRequest,
    RenameMapRequest, SaveMapDocumentRequest, SetMapTagsRequest,
};
use daidalos_api::tags::{CreateTagRequest, RenameTagRequest, TagListResponse, TagSummary};
use daidalos_api::trash::{RestoreResponse, TrashKind, TrashListResponse};

/// Por que uma chamada da biblioteca não deu certo, do jeito que a tela precisa saber.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::LibraryFailure;
///
/// assert_eq!(LibraryFailure::NotFound.to_string(), "item not found in the library");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LibraryFailure {
    /// O item não existe ou está na lixeira.
    #[error("item not found in the library")]
    NotFound,
    /// O `doc_version` enviado não é o atual.
    #[error("map changed elsewhere, doc_version is stale")]
    VersionConflict,
    /// Já existe uma tag com esse nome.
    #[error("a tag with this name already exists")]
    TagExists,
    /// Mover a pasta para ela mesma ou uma descendente.
    #[error("folder cannot move into itself or a descendant")]
    FolderIntoItself,
    /// A pasta passaria do limite de níveis.
    #[error("folder would pass the depth limit")]
    FolderTooDeep,
    /// O disco ou o banco não deixaram ler ou gravar.
    #[error("local library cannot be read or written")]
    Storage,
    /// Pedido que a biblioteca não sabe atender: erro do próprio app.
    #[error("library request could not be built")]
    Unexpected,
}

/// Futuro devolvido pelo [`LibraryRepository`]: `Send` e em caixa, para caber em
/// `Arc<dyn LibraryRepository>`.
pub type LibraryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, LibraryFailure>> + Send + 'a>>;

/// A biblioteca; o fake é o `ScriptedLibraryRepository` dos testes.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::LibraryRepository;
///
/// async fn count_maps_in_trash(library: &dyn LibraryRepository) -> usize {
///     library.list_trash().await.map_or(0, |trash| trash.items.len())
/// }
/// ```
pub trait LibraryRepository: Send + Sync {
    /// Um selo que só muda quando **outro** processo grava na biblioteca (o
    /// MCP, por exemplo); o que o app grava não o muda. O padrão, 0, é o de
    /// quem não tem escritor de fora.
    fn change_stamp(&self) -> LibraryFuture<'_, u64> {
        Box::pin(async { Ok(0) })
    }
    /// Os mapas vivos de um lugar, na ordem pedida.
    fn list_maps<'a>(&'a self, query: &'a MapListQuery) -> LibraryFuture<'a, MapListResponse>;
    /// Cria o mapa com o documento inicial.
    fn create_map<'a>(&'a self, request: &'a CreateMapRequest) -> LibraryFuture<'a, MapSummary>;
    /// O resumo e o documento.
    fn get_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, MapResponse>;
    /// Renomeia conferindo o `doc_version`.
    fn rename_map<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a RenameMapRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// Grava o documento conferindo o `doc_version`;
    /// o resumo volta com a versão nova.
    fn save_map_document<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a SaveMapDocumentRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// Move para outra pasta ou para a raiz.
    fn move_map<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a MoveMapRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// A cópia na mesma pasta.
    fn duplicate_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, MapSummary>;
    /// Manda o mapa para a lixeira.
    fn trash_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, ()>;
    /// As pastas vivas e a contagem da raiz.
    fn list_folders(&self) -> LibraryFuture<'_, FolderListResponse>;
    /// Cria a pasta.
    fn create_folder<'a>(
        &'a self,
        request: &'a CreateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary>;
    /// Renomeia e/ou move a pasta.
    fn update_folder<'a>(
        &'a self,
        id: &'a FolderId,
        request: &'a UpdateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary>;
    /// A pasta e o que tem dentro vão para a lixeira.
    fn trash_folder<'a>(&'a self, id: &'a FolderId) -> LibraryFuture<'a, ()>;
    /// As tags com a contagem de mapas.
    fn list_tags(&self) -> LibraryFuture<'_, TagListResponse>;
    /// Cria a tag.
    fn create_tag<'a>(&'a self, request: &'a CreateTagRequest) -> LibraryFuture<'a, TagSummary>;
    /// Renomeia a tag.
    fn rename_tag<'a>(
        &'a self,
        id: &'a TagId,
        request: &'a RenameTagRequest,
    ) -> LibraryFuture<'a, TagSummary>;
    /// Apaga a tag e a tira dos mapas.
    fn delete_tag<'a>(&'a self, id: &'a TagId) -> LibraryFuture<'a, ()>;
    /// Troca as tags do mapa.
    fn set_map_tags<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a SetMapTagsRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// Os itens apagados direto, o mais recente primeiro.
    fn list_trash(&self) -> LibraryFuture<'_, TrashListResponse>;
    /// Devolve o item e diz para onde voltou.
    fn restore<'a>(&'a self, kind: TrashKind, id: &'a str) -> LibraryFuture<'a, RestoreResponse>;
    /// Apaga o item de vez.
    fn purge<'a>(&'a self, kind: TrashKind, id: &'a str) -> LibraryFuture<'a, ()>;
    /// Esvazia a lixeira.
    fn empty_trash(&self) -> LibraryFuture<'_, ()>;
}

/// Abre a biblioteca na chegada do app (e no "Tentar de novo"). O adaptador é o
/// [`LocalLibraryOpener`](super::LocalLibraryOpener).
///
/// # Examples
///
/// ```
/// use daidalos_app::services::LibraryOpener;
///
/// async fn is_available(opener: &dyn LibraryOpener) -> bool {
///     opener.open().await.is_ok()
/// }
/// ```
pub trait LibraryOpener: Send + Sync {
    /// A biblioteca pronta; [`LibraryFailure::Storage`] quando o banco não abre.
    fn open(&self) -> LibraryFuture<'_, Arc<dyn LibraryRepository>>;
}
