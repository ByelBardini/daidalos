//! O [`LibraryRepository`] por HTTP: as rotas de `maps`, `folders`, `tags` e
//! `trash`, com o token em `Authorization: Bearer`.

use std::future::Future;

use daidalos_api::folders::{
    CreateFolderRequest, FolderListResponse, FolderSummary, UpdateFolderRequest,
};
use daidalos_api::library::{FolderId, LibraryErrorBody, LibraryErrorCode, MapId, TagId};
use daidalos_api::maps::{
    CreateMapRequest, MapListQuery, MapListResponse, MapResponse, MapSummary, MoveMapRequest,
    RenameMapRequest, SaveMapDocumentRequest, SetMapTagsRequest,
};
use daidalos_api::tags::{CreateTagRequest, RenameTagRequest, TagListResponse, TagSummary};
use daidalos_api::trash::{RestoreResponse, TrashKind, TrashListResponse};
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode};

use super::http_transport::{
    HttpClientBuildError, TransportFailure, body_failure, build_http_client, send_request,
    unexpected,
};
use super::{LibraryFailure, LibraryFuture, LibraryRepository, ServerUrl, SessionToken};

/// [`LibraryRepository`] por HTTP (`reqwest`), com tempo de 10 s por requisição.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{RemoteLibraryRepository, ServerUrl};
///
/// let url = ServerUrl::parse("http://127.0.0.1:8790").unwrap();
/// assert!(RemoteLibraryRepository::new(url).is_ok());
/// ```
#[derive(Debug, Clone)]
pub struct RemoteLibraryRepository {
    client: Client,
    server: ServerUrl,
}

impl RemoteLibraryRepository {
    /// Monta o cliente para o server do endereço dado.
    ///
    /// # Errors
    ///
    /// [`HttpClientBuildError`] quando o `reqwest` não consegue montar o cliente.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{RemoteLibraryRepository, ServerUrl};
    ///
    /// let repository = RemoteLibraryRepository::new(ServerUrl::from_build().unwrap());
    /// assert!(repository.is_ok());
    /// ```
    pub fn new(server: ServerUrl) -> Result<Self, HttpClientBuildError> {
        let client = build_http_client()?;
        Ok(Self { client, server })
    }

    fn authorized(&self, method: Method, path: &str, token: &SessionToken) -> RequestBuilder {
        self.client
            .request(method, self.server.endpoint(path))
            .bearer_auth(token.as_str())
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response, LibraryFailure> {
        let response = send_request(request).await?;
        if response.status().is_success() {
            return Ok(response);
        }
        Err(refusal_failure(response).await)
    }

    async fn execute(&self, request: RequestBuilder) -> Result<(), LibraryFailure> {
        self.send(request).await.map(drop)
    }
}

impl LibraryRepository for RemoteLibraryRepository {
    fn list_maps<'a>(
        &'a self,
        token: &'a SessionToken,
        query: &'a MapListQuery,
    ) -> LibraryFuture<'a, MapListResponse> {
        let path = format!("/maps?{}", query.to_query_string());
        let request = self.authorized(Method::GET, &path, token);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn create_map<'a>(
        &'a self,
        token: &'a SessionToken,
        request: &'a CreateMapRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let request = self.authorized(Method::POST, "/maps", token).json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn get_map<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
    ) -> LibraryFuture<'a, MapResponse> {
        let request = self.authorized(Method::GET, &format!("/maps/{id}"), token);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn rename_map<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
        request: &'a RenameMapRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let path = format!("/maps/{id}");
        let request = self.authorized(Method::PATCH, &path, token).json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn save_map_document<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
        request: &'a SaveMapDocumentRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let path = format!("/maps/{id}/document");
        let request = self.authorized(Method::PUT, &path, token).json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn move_map<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
        request: &'a MoveMapRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let path = format!("/maps/{id}/folder");
        let request = self.authorized(Method::PUT, &path, token).json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn duplicate_map<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
    ) -> LibraryFuture<'a, MapSummary> {
        let path = format!("/maps/{id}/duplicate");
        let request = self.authorized(Method::POST, &path, token);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn trash_map<'a>(&'a self, token: &'a SessionToken, id: &'a MapId) -> LibraryFuture<'a, ()> {
        let request = self.authorized(Method::DELETE, &format!("/maps/{id}"), token);
        Box::pin(self.execute(request))
    }

    fn list_folders<'a>(
        &'a self,
        token: &'a SessionToken,
    ) -> LibraryFuture<'a, FolderListResponse> {
        let request = self.authorized(Method::GET, "/folders", token);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn create_folder<'a>(
        &'a self,
        token: &'a SessionToken,
        request: &'a CreateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary> {
        let request = self
            .authorized(Method::POST, "/folders", token)
            .json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn update_folder<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a FolderId,
        request: &'a UpdateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary> {
        let path = format!("/folders/{id}");
        let request = self.authorized(Method::PATCH, &path, token).json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn trash_folder<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a FolderId,
    ) -> LibraryFuture<'a, ()> {
        let request = self.authorized(Method::DELETE, &format!("/folders/{id}"), token);
        Box::pin(self.execute(request))
    }

    fn list_tags<'a>(&'a self, token: &'a SessionToken) -> LibraryFuture<'a, TagListResponse> {
        let request = self.authorized(Method::GET, "/tags", token);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn create_tag<'a>(
        &'a self,
        token: &'a SessionToken,
        request: &'a CreateTagRequest,
    ) -> LibraryFuture<'a, TagSummary> {
        let request = self.authorized(Method::POST, "/tags", token).json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn rename_tag<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a TagId,
        request: &'a RenameTagRequest,
    ) -> LibraryFuture<'a, TagSummary> {
        let path = format!("/tags/{id}");
        let request = self.authorized(Method::PATCH, &path, token).json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn delete_tag<'a>(&'a self, token: &'a SessionToken, id: &'a TagId) -> LibraryFuture<'a, ()> {
        let request = self.authorized(Method::DELETE, &format!("/tags/{id}"), token);
        Box::pin(self.execute(request))
    }

    fn set_map_tags<'a>(
        &'a self,
        token: &'a SessionToken,
        id: &'a MapId,
        request: &'a SetMapTagsRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let path = format!("/maps/{id}/tags");
        let request = self.authorized(Method::PUT, &path, token).json(request);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn list_trash<'a>(&'a self, token: &'a SessionToken) -> LibraryFuture<'a, TrashListResponse> {
        let request = self.authorized(Method::GET, "/trash", token);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn restore<'a>(
        &'a self,
        token: &'a SessionToken,
        kind: TrashKind,
        id: &'a str,
    ) -> LibraryFuture<'a, RestoreResponse> {
        let path = format!("/trash/{}/{id}/restore", kind.as_str());
        let request = self.authorized(Method::POST, &path, token);
        Box::pin(async move { read_json(self.send(request).await?.json()).await })
    }

    fn purge<'a>(
        &'a self,
        token: &'a SessionToken,
        kind: TrashKind,
        id: &'a str,
    ) -> LibraryFuture<'a, ()> {
        let path = format!("/trash/{}/{id}", kind.as_str());
        Box::pin(self.execute(self.authorized(Method::DELETE, &path, token)))
    }

    fn empty_trash<'a>(&'a self, token: &'a SessionToken) -> LibraryFuture<'a, ()> {
        Box::pin(self.execute(self.authorized(Method::DELETE, "/trash", token)))
    }
}

impl From<TransportFailure> for LibraryFailure {
    fn from(failure: TransportFailure) -> Self {
        match failure {
            TransportFailure::Offline => Self::Offline,
            TransportFailure::Unexpected => Self::Unexpected,
        }
    }
}

// Recebe o futuro do `Response::json` (o tipo vem da assinatura de quem chama), e
// assim o app não precisa depender do `serde` só para nomear o `DeserializeOwned`.
async fn read_json<T>(body: impl Future<Output = reqwest::Result<T>>) -> Result<T, LibraryFailure> {
    body.await.map_err(|error| body_failure(&error).into())
}

async fn refusal_failure(response: Response) -> LibraryFailure {
    let status = response.status();
    match status {
        StatusCode::UNAUTHORIZED => return LibraryFailure::Unauthenticated,
        StatusCode::NOT_FOUND => return LibraryFailure::NotFound,
        _ => {}
    }
    let Ok(body) = response.json::<LibraryErrorBody>().await else {
        return unexpected("library answered an unexpected status", &status).into();
    };
    failure_for_code(body.code)
        .unwrap_or_else(|| unexpected("library refused with an unhandled code", &status).into())
}

fn failure_for_code(code: LibraryErrorCode) -> Option<LibraryFailure> {
    match code {
        LibraryErrorCode::DocVersionConflict => Some(LibraryFailure::VersionConflict),
        LibraryErrorCode::DocumentTooLarge => Some(LibraryFailure::DocumentTooLarge),
        LibraryErrorCode::TagExists => Some(LibraryFailure::TagExists),
        LibraryErrorCode::FolderIntoItself => Some(LibraryFailure::FolderIntoItself),
        LibraryErrorCode::FolderTooDeep => Some(LibraryFailure::FolderTooDeep),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
