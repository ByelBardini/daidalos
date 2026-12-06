//! A rota `/maps/:id`: lê o mapa no server e abre a moldura do editor com o
//! caminho, o fundo e o grid do documento. Enquanto lê, "Abrindo o mapa…";
//! 404 (apagado, na lixeira ou de outro dono) mostra o "não encontrado"; um
//! 401 encerra a sessão. A moldura edita o documento recebido e o salva
//! sozinha (autosave com o `doc_version` lido); "Recarregar o mapa" lê de
//! novo depois de um conflito.

use std::sync::Arc;

use daidalos_api::library::{FolderId, MapId};
use daidalos_api::maps::MapResponse;
use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use super::{EditorScreen, MapSaveLink};
use crate::components::{FormMessage, FormMessageTone, SecondaryButton};
use crate::editor::frame::TitleCrumb;
use crate::i18n::{Translator, use_translator};
use crate::routes::Route;
use crate::services::{LibraryFailure, LibraryRepository};
use crate::state::{
    CrumbLabel, LibraryDriver, LibraryPlace, LibraryView, SessionDriver, folder_path,
};

/// Onde a leitura do mapa está.
#[derive(Debug, Clone, PartialEq)]
enum MapOpening {
    /// O `GET /maps/:id` ainda não respondeu.
    Opening,
    /// O mapa chegou.
    Open(Box<MapResponse>),
    /// 404: o mapa não existe para este dono.
    NotFound,
    /// Sem rede, resposta fora do contrato ou sessão encerrada.
    Failed(LibraryFailure),
}

/// Lê o mapa com o token da sessão; um 401 encerra a sessão (a guarda leva
/// ao login).
async fn read_map(
    repository: Arc<dyn LibraryRepository>,
    session: SessionDriver,
    id: MapId,
) -> MapOpening {
    let Some(token) = session.current_token() else {
        return MapOpening::Failed(LibraryFailure::Unauthenticated);
    };
    match repository.get_map(&token, &id).await {
        Ok(map) => MapOpening::Open(Box::new(map)),
        Err(LibraryFailure::NotFound) => MapOpening::NotFound,
        Err(LibraryFailure::Unauthenticated) => {
            session.expire();
            MapOpening::Failed(LibraryFailure::Unauthenticated)
        }
        Err(failure) => MapOpening::Failed(failure),
    }
}

/// A rota do editor: lê o mapa `id` e mostra a moldura em cada estado.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::{EditorRoute, Route};
/// use dioxus::prelude::*;
///
/// // `Route::Editor` mostra este componente; ele lê a sessão e a biblioteca do contexto.
/// assert_eq!(Route::Editor { id: "m1".to_owned() }.to_string(), "/maps/m1");
/// # let _ = EditorRoute;
/// ```
#[component]
pub fn EditorRoute(id: String) -> Element {
    let repository = use_context::<Arc<dyn LibraryRepository>>();
    let session = use_context::<SessionDriver>();
    let view = use_context::<Signal<LibraryView>>();
    let back_to = use_back_to_library();
    let mut opening = use_resource(use_reactive!(|id| read_map(
        repository.clone(),
        session.clone(),
        MapId::new(id)
    )));
    let state = opening.read().clone().unwrap_or(MapOpening::Opening);
    let translator = use_translator();
    let (folder, name) = map_location(&view.read(), &MapId::new(id), &state);
    let mut path = level_crumbs(&translator, &view.read(), folder.as_ref(), back_to);
    path.push(TitleCrumb {
        label: map_label(&translator, &state, &name),
        on_select: None,
    });
    let reload = use_callback(move |()| opening.restart());
    let back = use_callback(move |()| back_to.call(LibraryPlace::Folder(None)));
    let (document, overlay, save) = match state {
        MapOpening::Open(map) => {
            let link = MapSaveLink {
                map: map.summary.id.clone(),
                doc_version: map.summary.doc_version,
                on_reload: reload,
                on_back: back,
            };
            (Some(map.document), None, Some(link))
        }
        MapOpening::Opening => (None, Some(rsx! { MapOpeningStatus {} }), None),
        MapOpening::NotFound => (None, Some(rsx! { MapNotFound { back_to } }), None),
        MapOpening::Failed(failure) => (
            None,
            Some(rsx! { MapReadFailed { failure, on_retry: move |()| opening.restart() } }),
            None,
        ),
    };
    rsx! { EditorScreen { path, document, overlay, save } }
}

/// Volta à biblioteca abrindo `place`. A leitura roda na raiz: o editor
/// desmonta com a troca de rota e levaria a tarefa junto.
fn use_back_to_library() -> Callback<LibraryPlace> {
    let driver = use_context::<LibraryDriver>();
    use_callback(move |place: LibraryPlace| {
        let driver = driver.clone();
        spawn_forever(async move { driver.open(place).await });
        navigator().push(Route::Library {});
    })
}

/// A pasta e o nome do mapa para o caminho "Biblioteca / pasta / mapa": da
/// resposta ou, enquanto ela não chega, do mapa na lista já lida.
fn map_location(view: &LibraryView, id: &MapId, state: &MapOpening) -> (Option<FolderId>, String) {
    let listed = view.maps.iter().find(|summary| summary.id == *id);
    let summary = match (state, listed) {
        (MapOpening::Open(map), _) => &map.summary,
        (MapOpening::NotFound, _) | (_, None) => return (None, String::new()),
        (_, Some(summary)) => summary,
    };
    (summary.folder_id.clone(), summary.name.as_str().to_owned())
}

/// Os níveis antes do mapa, cada um voltando ao seu lugar na biblioteca.
fn level_crumbs(
    translator: &Translator,
    view: &LibraryView,
    folder: Option<&FolderId>,
    back_to: Callback<LibraryPlace>,
) -> Vec<TitleCrumb> {
    folder_path(view, folder)
        .into_iter()
        .map(|crumb| TitleCrumb {
            label: level_label(translator, &crumb.label),
            on_select: Some(EventHandler::new(move |()| {
                back_to.call(crumb.place.clone());
            })),
        })
        .collect()
}

fn level_label(translator: &Translator, label: &CrumbLabel) -> String {
    match label {
        CrumbLabel::Folder(name) => name.as_str().to_owned(),
        // O caminho de uma pasta só tem a raiz e pastas.
        _ => translator.tr("editor-breadcrumb-library"),
    }
}

/// O último nível: o nome do mapa; sem nome, o estado da leitura.
fn map_label(translator: &Translator, state: &MapOpening, name: &str) -> String {
    match state {
        MapOpening::NotFound => translator.tr("editor-crumb-not-found"),
        _ if !name.is_empty() => name.to_owned(),
        MapOpening::Opening => translator.tr("editor-crumb-opening"),
        _ => translator.tr("editor-crumb-unavailable"),
    }
}

/// "Abrindo o mapa…" no meio do viewport.
#[component]
fn MapOpeningStatus() -> Element {
    let translator = use_translator();
    rsx! {
        p { class: "library-state__text", role: "status", {translator.tr("editor-map-opening")} }
    }
}

/// O 404: o mapa sumiu (ou é de outro dono, que responde igual).
#[component]
fn MapNotFound(back_to: Callback<LibraryPlace>) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "library-state",
            h2 { class: "library-state__title", {translator.tr("editor-map-not-found-title")} }
            p { class: "library-state__text", {translator.tr("editor-map-not-found-text")} }
            SecondaryButton {
                label: translator.tr("editor-back-to-library"),
                onclick: move |_| back_to.call(LibraryPlace::Folder(None)),
            }
        }
    }
}

/// A leitura falhou: o aviso em linha e "Tentar de novo".
#[component]
fn MapReadFailed(failure: LibraryFailure, on_retry: EventHandler<()>) -> Element {
    let translator = use_translator();
    let key = match failure {
        LibraryFailure::Offline => "editor-map-offline",
        _ => "editor-map-unexpected",
    };
    rsx! {
        div { class: "library-state",
            FormMessage { tone: FormMessageTone::Error, text: translator.tr(key) }
            SecondaryButton {
                label: translator.tr("editor-map-retry"),
                onclick: move |_| on_retry.call(()),
            }
        }
    }
}

#[cfg(test)]
mod tests;
