//! Executa a máquina da biblioteca contra o `LibraryRepository` e publica cada
//! vista no `Signal<LibraryView>` que a tela lê.

use std::collections::VecDeque;
use std::sync::Arc;

use daidalos_api::folders::{CreateFolderRequest, UpdateFolderRequest};
use daidalos_api::library::{FolderId, MapId, TagId};
use daidalos_api::maps::{
    CreateMapRequest, MapSort, MoveMapRequest, RenameMapRequest, SetMapTagsRequest,
};
use daidalos_api::tags::{CreateTagRequest, RenameTagRequest, TagSummary};
use daidalos_api::trash::{RestoredTo, TrashItem};
use daidalos_core::library::{FolderName, MapName, TagName};
use dioxus::prelude::{ReadableExt, Signal, WritableExt};

use super::library::{
    ActionOutcome, FetchRequest, LibraryAction, LibraryContents, LibraryEffect, LibraryItem,
    LibraryListing, LibraryPlace, LibraryTransition, LibraryView,
};
use super::session_driver::SessionDriver;
use crate::services::{LibraryFailure, LibraryRepository, SessionToken};

/// Dono das ações da biblioteca: chama o server com o token da sessão, aplica a
/// transição e escreve a vista no `Signal`. Uma ação que falha vira aviso; um
/// 401 em qualquer chamada encerra a sessão ([`SessionDriver::expire`]).
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_app::services::{
///     HttpAuthApi, KeyringCredentialStore, RemoteLibraryRepository, ServerUrl,
/// };
/// use daidalos_app::state::{LibraryDriver, LibraryView, SessionDriver, SessionPhase};
/// use dioxus::prelude::Signal;
///
/// let url = ServerUrl::from_build()?;
/// let session = SessionDriver::new(
///     Arc::new(HttpAuthApi::new(url.clone())?),
///     Arc::new(KeyringCredentialStore::open()?),
///     Signal::new(SessionPhase::Checking),
/// );
/// let library = Arc::new(RemoteLibraryRepository::new(url)?);
/// let driver = LibraryDriver::new(library, session, Signal::new(LibraryView::default()));
/// # drop(driver);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct LibraryDriver {
    repository: Arc<dyn LibraryRepository>,
    session: SessionDriver,
    view: Signal<LibraryView>,
}

impl LibraryDriver {
    /// Liga o driver à porta, à sessão e ao `Signal` da vista.
    ///
    /// # Examples
    ///
    /// Ver [`LibraryDriver`].
    #[must_use]
    pub fn new(
        repository: Arc<dyn LibraryRepository>,
        session: SessionDriver,
        view: Signal<LibraryView>,
    ) -> Self {
        Self {
            repository,
            session,
            view,
        }
    }

    /// Abre um lugar e lê o painel e a lista dele.
    pub async fn open(&self, place: LibraryPlace) {
        self.run(self.current().go_to(place)).await;
    }

    /// Troca a ordem dos mapas.
    pub async fn set_sort(&self, sort: MapSort) {
        self.run(self.current().set_sort(sort)).await;
    }

    /// Busca na biblioteca toda; em branco volta ao lugar de antes.
    pub async fn search(&self, text: &str) {
        self.run(self.current().search(text)).await;
    }

    /// "Tentar de novo": relê o lugar aberto.
    pub async fn retry(&self) {
        self.run(self.current().retry()).await;
    }

    /// Cria o mapa na pasta aberta; o id volta para a tela abrir o editor.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `POST /maps`, já posto no aviso.
    pub async fn create_map(&self, name: MapName) -> Result<MapId, LibraryFailure> {
        let token = self.token()?;
        let request = CreateMapRequest {
            name,
            folder_id: self.current().current_folder(),
        };
        let created = self.repository.create_map(&token, &request).await;
        let created = created.map(|summary| summary.id);
        self.settle(LibraryAction::CreateMap, created).await
    }

    /// Renomeia o mapa conferindo a versão; versão velha relê a biblioteca.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `PATCH /maps/{id}`, já posto no aviso.
    pub async fn rename_map(
        &self,
        id: &MapId,
        doc_version: u64,
        name: MapName,
    ) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let request = RenameMapRequest { doc_version, name };
        let renamed = self.repository.rename_map(&token, id, &request).await;
        self.settle(LibraryAction::RenameMap, renamed.map(drop))
            .await
    }

    /// Move um mapa ou uma pasta para `target` (`None` é a raiz).
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do mover, já posto no aviso.
    pub async fn move_item(
        &self,
        item: &LibraryItem,
        target: Option<FolderId>,
    ) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let moved = match item {
            LibraryItem::Map(id) => self.move_map(&token, id, target).await,
            LibraryItem::Folder(id) => self.move_folder(&token, id, target).await,
        };
        self.settle(LibraryAction::MoveItem, moved).await
    }

    /// Duplica o mapa como modelo, na mesma pasta.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `POST /maps/{id}/duplicate`, já posto no aviso.
    pub async fn duplicate(&self, id: &MapId) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let copied = self.repository.duplicate_map(&token, id).await;
        self.settle(LibraryAction::DuplicateMap, copied.map(drop))
            .await
    }

    /// Manda o mapa ou a pasta (com o que tem dentro) para a lixeira.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `DELETE`, já posto no aviso.
    pub async fn trash_item(&self, item: &LibraryItem) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let (trashed, place) = match item {
            LibraryItem::Map(id) => (self.repository.trash_map(&token, id).await, None),
            LibraryItem::Folder(id) => {
                let trashed = self.repository.trash_folder(&token, id).await;
                (trashed, Some(LibraryPlace::Folder(Some(id.clone()))))
            }
        };
        self.settle_removal(LibraryAction::TrashItem, trashed, place)
            .await
    }

    /// Cria a pasta dentro da pasta aberta.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `POST /folders`, já posto no aviso.
    pub async fn create_folder(&self, name: FolderName) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let request = CreateFolderRequest {
            name,
            parent_id: self.current().current_folder(),
        };
        let created = self.repository.create_folder(&token, &request).await;
        self.settle(LibraryAction::CreateFolder, created.map(drop))
            .await
    }

    /// Renomeia a pasta.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `PATCH /folders/{id}`, já posto no aviso.
    pub async fn rename_folder(
        &self,
        id: &FolderId,
        name: FolderName,
    ) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let renamed = match UpdateFolderRequest::new(Some(name), None) {
            Ok(request) => self
                .repository
                .update_folder(&token, id, &request)
                .await
                .map(drop),
            Err(_) => Err(LibraryFailure::Unexpected),
        };
        self.settle(LibraryAction::RenameFolder, renamed).await
    }

    /// Troca as tags do mapa pelos nomes dados, criando antes as que não existem.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] da primeira chamada que falhou, já posto no aviso.
    pub async fn set_tags(&self, map: &MapId, names: &[TagName]) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let tagged = self.tag_map(&token, map, names).await;
        self.settle(LibraryAction::SetTags, tagged).await
    }

    /// Renomeia a tag.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `PATCH /tags/{id}`, já posto no aviso.
    pub async fn rename_tag(&self, id: &TagId, name: TagName) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let request = RenameTagRequest { name };
        let renamed = self.repository.rename_tag(&token, id, &request).await;
        self.settle(LibraryAction::RenameTag, renamed.map(drop))
            .await
    }

    /// Apaga a tag (os mapas ficam); na vista dela, volta à raiz.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `DELETE /tags/{id}`, já posto no aviso.
    pub async fn delete_tag(&self, id: &TagId) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let deleted = self.repository.delete_tag(&token, id).await;
        let place = Some(LibraryPlace::Tag(id.clone()));
        self.settle_removal(LibraryAction::DeleteTag, deleted, place)
            .await
    }

    /// Restaura o item da lixeira; o que volta para a raiz vira aviso.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `POST /trash/{kind}/{id}/restore`, já posto no aviso.
    pub async fn restore(&self, item: &TrashItem) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let restored = self.repository.restore(&token, item.kind, &item.id).await;
        let outcome = restored.map(|response| restore_outcome(item, response.restored_to));
        let answer = outcome.as_ref().map(drop).map_err(|failure| *failure);
        self.conclude(LibraryAction::Restore, outcome).await;
        answer
    }

    /// Apaga de vez um item da lixeira.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `DELETE /trash/{kind}/{id}`, já posto no aviso.
    pub async fn purge(&self, item: &TrashItem) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let purged = self.repository.purge(&token, item.kind, &item.id).await;
        self.settle(LibraryAction::Purge, purged).await
    }

    /// Esvazia a lixeira.
    ///
    /// # Errors
    ///
    /// O [`LibraryFailure`] do `DELETE /trash`, já posto no aviso.
    pub async fn empty_trash(&self) -> Result<(), LibraryFailure> {
        let token = self.token()?;
        let emptied = self.repository.empty_trash(&token).await;
        self.settle(LibraryAction::EmptyTrash, emptied).await
    }

    async fn move_map(
        &self,
        token: &SessionToken,
        id: &MapId,
        target: Option<FolderId>,
    ) -> Result<(), LibraryFailure> {
        let request = MoveMapRequest { folder_id: target };
        self.repository
            .move_map(token, id, &request)
            .await
            .map(drop)
    }

    async fn move_folder(
        &self,
        token: &SessionToken,
        id: &FolderId,
        target: Option<FolderId>,
    ) -> Result<(), LibraryFailure> {
        // Com o destino dado o pedido sempre muda algo; o erro não acontece.
        let request =
            UpdateFolderRequest::new(None, Some(target)).map_err(|_| LibraryFailure::Unexpected)?;
        self.repository
            .update_folder(token, id, &request)
            .await
            .map(drop)
    }

    async fn tag_map(
        &self,
        token: &SessionToken,
        map: &MapId,
        names: &[TagName],
    ) -> Result<(), LibraryFailure> {
        let mut ids: Vec<TagId> = Vec::new();
        for name in distinct_by_fold(names) {
            ids.push(self.tag_id(token, name).await?);
        }
        let request = SetMapTagsRequest::new(ids).map_err(|_| LibraryFailure::Unexpected)?;
        self.repository
            .set_map_tags(token, map, &request)
            .await
            .map(drop)
    }

    async fn tag_id(&self, token: &SessionToken, name: &TagName) -> Result<TagId, LibraryFailure> {
        let known = find_tag(&self.view.peek().tags, name);
        if let Some(id) = known {
            return Ok(id);
        }
        let request = CreateTagRequest { name: name.clone() };
        match self.repository.create_tag(token, &request).await {
            Ok(created) => Ok(created.id),
            // Outra janela criou a mesma tag antes: usa a que existe.
            Err(LibraryFailure::TagExists) => self.listed_tag(token, name).await,
            Err(failure) => Err(failure),
        }
    }

    async fn listed_tag(
        &self,
        token: &SessionToken,
        name: &TagName,
    ) -> Result<TagId, LibraryFailure> {
        let listed = self.repository.list_tags(token).await?;
        find_tag(&listed.tags, name).ok_or(LibraryFailure::Unexpected)
    }

    /// Fecha a ação e devolve o resultado para a tela.
    async fn settle<T>(
        &self,
        action: LibraryAction,
        result: Result<T, LibraryFailure>,
    ) -> Result<T, LibraryFailure> {
        let outcome = result
            .as_ref()
            .map(|_| ActionOutcome::Done)
            .map_err(|failure| *failure);
        self.conclude(action, outcome).await;
        result
    }

    /// Como o [`Self::settle`], mas sai do lugar que a ação apagou (a pasta ou a
    /// tag abertas), que não teria mais o que ler.
    async fn settle_removal(
        &self,
        action: LibraryAction,
        result: Result<(), LibraryFailure>,
        removed: Option<LibraryPlace>,
    ) -> Result<(), LibraryFailure> {
        let leaving = result.is_ok() && removed.is_some_and(|place| self.current().place == place);
        if leaving {
            self.open(LibraryPlace::default()).await;
            return result;
        }
        self.settle(action, result).await
    }

    async fn conclude(
        &self,
        action: LibraryAction,
        outcome: Result<ActionOutcome, LibraryFailure>,
    ) {
        if outcome == Err(LibraryFailure::Unauthenticated) {
            self.session.expire();
            return;
        }
        self.run(self.current().on_action_done(action, outcome))
            .await;
    }

    async fn run(&self, (view, effects): LibraryTransition) {
        self.show(view);
        let mut pending: VecDeque<LibraryEffect> = effects.into();
        while let Some(LibraryEffect::Fetch(request)) = pending.pop_front() {
            let result = self.fetch(&request).await;
            if result == Err(LibraryFailure::Unauthenticated) {
                self.session.expire();
            }
            let (view, more) = self.current().on_fetched(&request, result);
            self.show(view);
            pending.extend(more);
        }
    }

    async fn fetch(&self, request: &FetchRequest) -> Result<LibraryContents, LibraryFailure> {
        let token = self.token()?;
        let folders = self.repository.list_folders(&token).await?;
        let tags = self.repository.list_tags(&token).await?.tags;
        let listing = match request.place.map_query(request.sort) {
            Some(query) => {
                LibraryListing::Maps(self.repository.list_maps(&token, &query).await?.maps)
            }
            None => LibraryListing::Trash(self.repository.list_trash(&token).await?.items),
        };
        Ok(LibraryContents {
            folders,
            tags,
            listing,
        })
    }

    fn token(&self) -> Result<SessionToken, LibraryFailure> {
        self.session
            .current_token()
            .ok_or(LibraryFailure::Unauthenticated)
    }

    fn current(&self) -> LibraryView {
        self.view.peek().clone()
    }

    fn show(&self, view: LibraryView) {
        let mut signal = self.view;
        signal.set(view);
    }
}

fn restore_outcome(item: &TrashItem, restored_to: RestoredTo) -> ActionOutcome {
    match restored_to {
        RestoredTo::Original => ActionOutcome::Done,
        RestoredTo::Root => ActionOutcome::RestoredToRoot {
            name: item.name.clone(),
            origin: item.origin.clone(),
        },
    }
}

fn find_tag(tags: &[TagSummary], name: &TagName) -> Option<TagId> {
    let folded = name.folded();
    let found = tags
        .iter()
        .find(|summary| summary.name.folded() == folded)?;
    Some(found.id.clone())
}

/// Os nomes sem repetir, comparando sem maiúsculas (a tag é única assim).
fn distinct_by_fold(names: &[TagName]) -> Vec<&TagName> {
    let mut seen: Vec<String> = Vec::new();
    let mut distinct = Vec::new();
    for name in names {
        let folded = name.folded();
        if seen.contains(&folded) {
            continue;
        }
        seen.push(folded);
        distinct.push(name);
    }
    distinct
}

#[cfg(test)]
mod tests;
