//! A chegada ao app: abre a biblioteca antes das rotas e, enquanto ela não
//! abre (ou se não abrir), mostra o estado com os controles da janela.

use std::sync::Arc;

use dioxus::prelude::*;

use crate::components::{
    FormMessage, FormMessageTone, SecondaryButton, WindowControls, WindowDragRegion,
    use_window_control_labels,
};
use crate::i18n::use_translator;
use crate::services::{
    LibraryOpener, LibraryRepository, ObjectStore, TextureStore, ThumbnailStore, WallClock,
    WindowChromeHandle,
};
use crate::state::{
    ExternalChanges, KitDriver, LibraryDriver, LibraryView, LibraryWatch, ThreadExecutor,
    ThumbnailDriver, ThumbnailPorts, Thumbnails,
};

/// A asa no disco. Fixa, do próprio repositório; a cor crua mora no arquivo
/// da marca, fora de `app/src/`.
const BRAND_ICON_SVG: &str = include_str!("../../assets/brand/daidalos-icon.svg");

/// As portas que a raiz de composição monta antes da janela.
#[derive(Clone)]
pub struct LibraryPorts {
    /// Quem abre a biblioteca.
    pub opener: Arc<dyn LibraryOpener>,
    /// O "agora" e o fuso da data relativa.
    pub clock: Arc<dyn WallClock>,
}

/// A biblioteca já aberta, comparável para virar prop.
#[derive(Clone)]
struct OpenedPort(Arc<dyn LibraryRepository>);

impl PartialEq for OpenedPort {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Abre a biblioteca com as [`LibraryPorts`] do contexto e só então mostra
/// `children`, já com o repositório, os drivers, o `Signal<Thumbnails>` e o
/// relógio no contexto, e passa a vigiar o que outro processo grava
/// (`PRAGMA data_version`). Se não abre, "Tentar de novo" pede outra vez; nada é
/// apagado. Também pede do contexto os `Arc` de `ThumbnailStore`,
/// `TextureStore` e `ObjectStore`, com que desenha as miniaturas.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::{LibraryBoot, Route};
/// use dioxus::prelude::*;
///
/// fn app() -> Element {
///     rsx! { LibraryBoot { Router::<Route> {} } }
/// }
/// # let _ = app;
/// ```
#[component]
pub fn LibraryBoot(children: Element) -> Element {
    let ports = use_context::<LibraryPorts>();
    let opener = Arc::clone(&ports.opener);
    let mut opened = use_resource(move || {
        let opener = Arc::clone(&opener);
        async move { opener.open().await.map(OpenedPort) }
    });
    let state = opened.read().clone();
    match state {
        None => rsx! { BootFrame { OpeningStatus {} } },
        Some(Ok(library)) => rsx! { OpenedLibrary { library, {children} } },
        Some(Err(_)) => rsx! {
            BootFrame {
                UnavailableStatus {
                    on_retry: move |()| {
                        opened.clear();
                        opened.restart();
                    },
                }
            }
        },
    }
}

/// A biblioteca aberta: o que as rotas leem do contexto.
#[component]
fn OpenedLibrary(library: OpenedPort, children: Element) -> Element {
    let clock = use_context::<LibraryPorts>().clock;
    let view = use_context_provider(|| Signal::new(LibraryView::default()));
    let repository = library.0;
    let driven = Arc::clone(&repository);
    let driver = use_context_provider(move || LibraryDriver::new(driven, view));
    use_external_changes(Arc::clone(&repository), driver);
    use_thumbnails(Arc::clone(&repository));
    use_context_provider(move || repository);
    use_context_provider(move || clock);
    children
}

/// Vigia o que outro processo grava: avisa as telas pelo [`ExternalChanges`],
/// relê o catálogo de kits (quando há um) e o lugar aberto na biblioteca.
fn use_external_changes(repository: Arc<dyn LibraryRepository>, driver: LibraryDriver) {
    let changes = use_context_provider(|| ExternalChanges(Signal::new(0)));
    let kits = use_hook(try_consume_context::<KitDriver>);
    use_hook(move || {
        let ExternalChanges(mut changes) = changes;
        let on_change = async move || {
            changes += 1;
            if let Some(kits) = &kits {
                kits.retry();
            }
            driver.refresh().await;
        };
        spawn(LibraryWatch::new(repository).run(on_change));
    });
}

/// Põe no contexto o `Signal<Thumbnails>`, que a grade lê, e o
/// `ThumbnailDriver`, com o laço de desenho vivo enquanto a biblioteca vive.
fn use_thumbnails(repository: Arc<dyn LibraryRepository>) {
    let store = use_context::<Arc<dyn ThumbnailStore>>();
    let textures = use_context::<Arc<dyn TextureStore>>();
    let objects = use_context::<Arc<dyn ObjectStore>>();
    let thumbnails = use_context_provider(|| Signal::new(Thumbnails::default()));
    let driver = use_context_provider(move || {
        let ports = ThumbnailPorts {
            repository,
            store,
            textures,
            objects,
            executor: Arc::new(ThreadExecutor),
        };
        ThumbnailDriver::new(ports, thumbnails)
    });
    use_hook(move || {
        spawn(async move { driver.run().await });
    });
}

/// A tela antes da biblioteca: com a janela sem moldura, a barra com a marca,
/// a área que arrasta e os controles.
#[component]
fn BootFrame(children: Element) -> Element {
    rsx! {
        div { class: "boot-window",
            BootBar {}
            main { class: "boot-status", {children} }
        }
    }
}

#[component]
fn BootBar() -> Element {
    let window = try_use_context::<WindowChromeHandle>();
    let labels = use_window_control_labels();
    let app_name = use_translator().tr("app-name");
    if window.is_none() {
        return rsx! { div {} };
    }
    rsx! {
        header { class: "window-bar",
            span { class: "window-bar__brand", "aria-hidden": "true", dangerous_inner_html: BRAND_ICON_SVG }
            p { class: "window-bar__title", "{app_name}" }
            WindowDragRegion {}
            WindowControls { labels }
        }
    }
}

#[component]
fn OpeningStatus() -> Element {
    let translator = use_translator();
    rsx! {
        p { class: "boot-status__line", role: "status", {translator.tr("library-loading")} }
    }
}

/// O banco não abriu: o texto e "Tentar de novo".
#[component]
fn UnavailableStatus(on_retry: EventHandler<()>) -> Element {
    let translator = use_translator();
    rsx! {
        FormMessage { tone: FormMessageTone::Error, text: translator.tr("library-load-failed") }
        SecondaryButton {
            label: translator.tr("library-retry"),
            onclick: move |_| on_retry.call(()),
        }
    }
}

#[cfg(test)]
mod tests;
