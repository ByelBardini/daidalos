//! A porta da biblioteca: mapas, pastas, tags e lixeira do dono da sessão.

use std::future::Future;
use std::pin::Pin;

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

use super::SessionToken;

/// Por que uma chamada da biblioteca não deu certo, do jeito que a tela precisa saber.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::LibraryFailure;
///
/// assert_eq!(LibraryFailure::NotFound.to_string(), "item not found for this owner");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LibraryFailure {
    /// O token não vale mais (401): a sessão termina.
    #[error("session token refused by the server")]
    Unauthenticated,
    /// O item não existe, é de outro dono ou está na lixeira (404).
    #[error("item not found for this owner")]
    NotFound,
    /// O `doc_version` enviado não é o atual (409 `DOC_VERSION_CONFLICT`).
    #[error("map changed elsewhere, doc_version is stale")]
    VersionConflict,
    /// O documento passa do teto do server (413 `DOCUMENT_TOO_LARGE`).
    #[error("map document is larger than the server accepts")]
    DocumentTooLarge,
    /// Já existe uma tag com esse nome (409 `TAG_EXISTS`).
    #[error("a tag with this name already exists")]
    TagExists,
    /// Mover a pasta para ela mesma ou uma descendente (422 `FOLDER_INTO_ITSELF`).
    #[error("folder cannot move into itself or a descendant")]
    FolderIntoItself,
    /// A pasta passaria do limite de níveis (422 `FOLDER_TOO_DEEP`).
    #[error("folder would pass the depth limit")]
    FolderTooDeep,
    /// O server não respondeu: conexão recusada, DNS ou tempo esgotado.
    #[error("server unreachable")]
    Offline,
    /// Qualquer outra resposta ou corpo fora do contrato.
    #[error("unexpected answer from the server")]
    Unexpected,
}

/// Futuro devolvido pelo [`LibraryRepository`]: `Send` e em caixa, para caber em
/// `Arc<dyn LibraryRepository>`.
pub type LibraryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, LibraryFailure>> + Send + 'a>>;

/// As rotas da biblioteca; o fake é o `ScriptedLibraryRepository` dos testes.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use daidalos_app::services::{LibraryRepository, RemoteLibraryRepository, ServerUrl};
///
/// let url = ServerUrl::parse("http://127.0.0.1:8790").unwrap();
/// let repository: Arc<dyn LibraryRepository> =
///     Arc::new(RemoteLibraryRepository::new(url).unwrap());
/// # drop(repository);
/// ```
pub trait LibraryRepository: Send + Sync {
    /// `GET /maps?…`: os mapas vivos de um lugar, na ordem pedida.
    fn list_maps<'a>(
        &'a self,
        token: &'a SessionToken,
        query: &'a MapListQuery,
    ) -> LibraryFuture<'a, MapListResponse>;
    /// `POST /maps`: cria o mapa com o documento inicial.
    fn create_map<'a>(
        &'a self,
        token: &'a SessionToken,
        request: &'a CreateMapRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// `GET /maps/{id}`: o resumo e o documento.
    fn get_map<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
    ) -> LibraryFuture<'a, MapResponse>;
    /// `PATCH /maps/{id}`: renomeia conferindo o `doc_version`.
    fn rename_map<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
        request: &'a RenameMapRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// `PUT /maps/{id}/document`: grava o documento conferindo o `doc_version`;
    /// o resumo volta com a versão nova.
    fn save_map_document<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
        request: &'a SaveMapDocumentRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// `PUT /maps/{id}/folder`: move para outra pasta ou para a raiz.
    fn move_map<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
        request: &'a MoveMapRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// `POST /maps/{id}/duplicate`: a cópia na mesma pasta.
    fn duplicate_map<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
    ) -> LibraryFuture<'a, MapSummary>;
    /// `DELETE /maps/{id}`: manda o mapa para a lixeira.
    fn trash_map<'a>(&'a self, token: &'a SessionToken, id: &'a MapId) -> LibraryFuture<'a, ()>;
    /// `GET /folders`: as pastas vivas e a contagem da raiz.
    fn list_folders<'a>(&'a self, token: &'a SessionToken)
    -> LibraryFuture<'a, FolderListResponse>;
    /// `POST /folders`: cria a pasta.
    fn create_folder<'a>(
        &'a self,
        token: &'a SessionToken,
        request: &'a CreateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary>;
    /// `PATCH /folders/{id}`: renomeia e/ou move a pasta.
    fn update_folder<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a FolderId,
        request: &'a UpdateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary>;
    /// `DELETE /folders/{id}`: a pasta e o que tem dentro vão para a lixeira.
    fn trash_folder<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a FolderId,
    ) -> LibraryFuture<'a, ()>;
    /// `GET /tags`: as tags do dono com a contagem de mapas.
    fn list_tags<'a>(&'a self, token: &'a SessionToken) -> LibraryFuture<'a, TagListResponse>;
    /// `POST /tags`: cria a tag.
    fn create_tag<'a>(
        &'a self,
        token: &'a SessionToken,
        request: &'a CreateTagRequest,
    ) -> LibraryFuture<'a, TagSummary>;
    /// `PATCH /tags/{id}`: renomeia a tag.
    fn rename_tag<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a TagId,
        request: &'a RenameTagRequest,
    ) -> LibraryFuture<'a, TagSummary>;
    /// `DELETE /tags/{id}`: apaga a tag e a tira dos mapas.
    fn delete_tag<'a>(&'a self, token: &'a SessionToken, id: &'a TagId) -> LibraryFuture<'a, ()>;
    /// `PUT /maps/{id}/tags`: troca as tags do mapa.
    fn set_map_tags<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
        request: &'a SetMapTagsRequest,
    ) -> LibraryFuture<'a, MapSummary>;
    /// `GET /trash`: os itens apagados direto, o mais recente primeiro.
    fn list_trash<'a>(&'a self, token: &'a SessionToken) -> LibraryFuture<'a, TrashListResponse>;
    /// `POST /trash/{kind}/{id}/restore`: devolve o item e diz para onde voltou.
    fn restore<'a>(
        &'a self,
        token: &'a SessionToken,
        kind: TrashKind,
        id: &'a str,
    ) -> LibraryFuture<'a, RestoreResponse>;
    /// `DELETE /trash/{kind}/{id}`: apaga o item de vez.
    fn purge<'a>(
        &'a self,
        token: &'a SessionToken,
        kind: TrashKind,
        id: &'a str,
    ) -> LibraryFuture<'a, ()>;
    /// `DELETE /trash`: esvazia a lixeira.
    fn empty_trash<'a>(&'a self, token: &'a SessionToken) -> LibraryFuture<'a, ()>;
}
