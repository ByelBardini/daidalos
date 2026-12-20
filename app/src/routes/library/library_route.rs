//! A rota `/`: liga a [`LibraryScreen`] ao [`LibraryDriver`]. Cada evento da
//! tela vira uma chamada do driver numa tarefa do Dioxus; o mapa aberto ou
//! criado leva ao editor.

use std::future::Future;
use std::sync::Arc;

use daidalos_api::library::MapId;
use dioxus::prelude::*;

use super::side_panel::{ConnectHost, use_connect_link, use_kits_link};
use super::update_host::{tracked, use_install_when_ready};
use super::{LibraryEvents, LibraryScreen, NewItemName, NewItemRequest, RenameRequest};
use crate::i18n::relative_time::LocalNow;
use crate::routes::Route;
use crate::services::{LibraryFailure, WallClock};
use crate::state::{LibraryDriver, LibraryView, LoadState, ThumbnailDriver};

/// A biblioteca. Na chegada relê o lugar aberto (na
/// primeira vez, a raiz); o "agora" da data relativa é relido a cada vista
/// nova, sem relógio correndo na tela.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::{LibraryRoute, Route};
/// use dioxus::prelude::*;
///
/// // `Route::Library` mostra este componente; ele lê a biblioteca do contexto.
/// assert_eq!(Route::Library {}.to_string(), "/");
/// # let _: fn() -> Element = LibraryRoute;
/// ```
#[component]
pub fn LibraryRoute() -> Element {
    let view = use_context::<Signal<LibraryView>>();
    let driver = use_context::<LibraryDriver>();
    let clock = use_context::<Arc<dyn WallClock>>();
    use_hook(|| open_on_arrival(driver.clone(), view));
    let writing = use_signal(|| 0_u32);
    use_install_when_ready(writing);
    use_kits_link();
    let connecting = use_connect_link();
    use_thumbnail_requests(view);
    let now = use_memo(move || {
        // Ler a vista inscreve o memo: cada leitura nova relê o relógio.
        let _ = view.read();
        LocalNow {
            at: clock.now(),
            offset: clock.offset(),
        }
    });
    let on = use_hook(|| library_events(&driver, writing));
    let LocalNow { at, offset } = now();
    rsx! {
        LibraryScreen { view: view(), now: at, offset, on }
        ConnectHost { open: connecting }
    }
}

/// Relê o lugar da vista na hora em que a tarefa roda: o caminho do editor
/// pode ter acabado de trocar a pasta (o último `open` vence de todo jeito).
fn open_on_arrival(driver: LibraryDriver, view: Signal<LibraryView>) {
    spawn(async move {
        let place = view.peek().place.clone();
        driver.open(place).await;
    });
}

/// Pede as miniaturas dos mapas a cada vista pronta; sem o `ThumbnailDriver`
/// no contexto, nada acontece.
fn use_thumbnail_requests(view: Signal<LibraryView>) {
    let thumbnails = try_use_context::<ThumbnailDriver>();
    use_effect(move || {
        let view = view.read();
        if let (LoadState::Ready, Some(thumbnails)) = (&view.load, &thumbnails) {
            thumbnails.request(&view.maps);
        }
    });
}

/// Um evento que roda `act` com o driver numa tarefa do Dioxus.
fn driver_event<T, Fut>(
    driver: &LibraryDriver,
    act: impl Fn(LibraryDriver, T) -> Fut + 'static,
) -> EventHandler<T>
where
    T: 'static,
    Fut: Future<Output = ()> + 'static,
{
    let driver = driver.clone();
    EventHandler::new(move |value: T| {
        spawn(act(driver.clone(), value));
    })
}

/// Um evento de ação: a falha já vira o aviso no topo da área (o driver a
/// publica), então o resultado não volta para a tela. Enquanto roda, conta em
/// `writing` (a atualização espera).
fn action_event<T, Fut>(
    driver: &LibraryDriver,
    writing: Signal<u32>,
    act: impl Fn(LibraryDriver, T) -> Fut + 'static,
) -> EventHandler<T>
where
    T: 'static,
    Fut: Future<Output = Result<(), LibraryFailure>> + 'static,
{
    driver_event(driver, move |driver, value| {
        let action = tracked(writing, act(driver, value));
        async move {
            let _ = action.await;
        }
    })
}

/// Abre o editor do mapa.
fn open_editor(id: &MapId) {
    navigator().push(Route::Editor {
        id: id.as_str().to_owned(),
    });
}

/// Cada evento da tela ligado ao driver.
fn library_events(driver: &LibraryDriver, writing: Signal<u32>) -> LibraryEvents {
    LibraryEvents {
        open_place: driver_event(
            driver,
            |driver, place| async move { driver.open(place).await },
        ),
        search: driver_event(driver, |driver, text: String| async move {
            driver.search(&text).await;
        }),
        sort: driver_event(
            driver,
            |driver, sort| async move { driver.set_sort(sort).await },
        ),
        open_map: EventHandler::new(|id: MapId| open_editor(&id)),
        create: driver_event(driver, move |driver, request| {
            tracked(writing, create_item(driver, request))
        }),
        rename: action_event(driver, writing, rename_item),
        move_item: action_event(
            driver,
            writing,
            |driver, request: super::MoveRequest| async move {
                driver.move_item(&request.item, request.to).await
            },
        ),
        duplicate_map: action_event(driver, writing, |driver, id: MapId| async move {
            driver.duplicate(&id).await
        }),
        trash_item: action_event(driver, writing, |driver, item| async move {
            driver.trash_item(&item).await
        }),
        set_tags: action_event(
            driver,
            writing,
            |driver, request: super::SetTagsRequest| async move {
                driver.set_tags(&request.map, &request.names).await
            },
        ),
        rename_tag: action_event(
            driver,
            writing,
            |driver, request: super::RenameTagRequest| async move {
                driver.rename_tag(&request.id, request.name).await
            },
        ),
        delete_tag: action_event(driver, writing, |driver, id| async move {
            driver.delete_tag(&id).await
        }),
        restore: action_event(driver, writing, |driver, item| async move {
            driver.restore(&item).await
        }),
        purge: action_event(driver, writing, |driver, item| async move {
            driver.purge(&item).await
        }),
        empty_trash: action_event(driver, writing, |driver, ()| async move {
            driver.empty_trash().await
        }),
        retry: driver_event(driver, |driver, ()| async move { driver.retry().await }),
    }
}

/// "Criar e abrir": o mapa criado abre o editor (o diálogo some com a rota);
/// a pasta criada, ou qualquer falha, fecha o diálogo.
async fn create_item(driver: LibraryDriver, request: NewItemRequest) {
    let NewItemRequest { name, settled } = request;
    match name {
        NewItemName::Map(name) => match driver.create_map(name).await {
            Ok(id) => open_editor(&id),
            Err(_) => settled.call(()),
        },
        NewItemName::Folder(name) => {
            let _ = driver.create_folder(name).await;
            settled.call(());
        }
    }
}

/// Renomear no lugar: o mapa confere a versão; a pasta, última escrita vence.
async fn rename_item(driver: LibraryDriver, request: RenameRequest) -> Result<(), LibraryFailure> {
    match request {
        RenameRequest::Map {
            id,
            doc_version,
            name,
        } => driver.rename_map(&id, doc_version, name).await,
        RenameRequest::Folder { id, name } => driver.rename_folder(&id, name).await,
    }
}

#[cfg(test)]
mod tests;
