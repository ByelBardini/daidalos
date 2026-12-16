//! A tela Kits (`#kits-biblioteca`, `-vazio`, `-erro` e `#kits-remover`): a
//! moldura da biblioteca com os kits na área. Lê o catálogo e o andamento do
//! contexto do `KitHost`; sem ele, a área fica como a de quem não tem kits.

use dioxus::prelude::*;

use super::kit_rows::KitList;
use crate::components::{
    ExportStrip, KitJob, KitRemoveDialog, PrimaryButton, PrimaryButtonKind, SecondaryButton,
    WindowControls, WindowDragRegion, use_window_control_labels,
};
use crate::i18n::{MessageArg, use_translator};
use crate::state::{KitCatalog, KitDriver, KitImportStatus, KitRevision};

const BRAND_ICON: Asset = asset!("/assets/brand/daidalos-icon.svg");
const LIBRARY_CRUMB_ID: &str = "kits-crumb-library";

/// `div.library-frame` com a barra, o painel `side` e os kits. `on_library` é o
/// "Biblioteca" do caminho.
#[component]
pub(super) fn KitsScreen(side: Element, on_library: EventHandler<()>) -> Element {
    let mut removing = use_signal(|| None::<String>);
    let catalog = try_use_context::<Signal<KitCatalog>>()
        .map_or(KitCatalog::Ready(Vec::new()), |catalog| catalog());
    rsx! {
        div { class: "library-frame",
            KitsBar { on_library }
            {side}
            main { class: "kit-page",
                KitsHead { count: catalog.kits().len() }
                KitJob {}
                KitsBody { catalog, on_remove: move |name| removing.set(Some(name)) }
            }
            ExportStrip {}
            if let Some(name) = removing() {
                KitRemoveDialog {
                    name,
                    on_cancel: move |()| removing.set(None),
                    on_removed: move |()| removing.set(None),
                }
            }
        }
    }
}

/// A `title-bar` da biblioteca com o caminho "Biblioteca / Kits".
#[component]
fn KitsBar(on_library: EventHandler<()>) -> Element {
    let translator = use_translator();
    let window_labels = use_window_control_labels();
    let version = translator.tr_with(
        "library-version",
        &[("version", MessageArg::from(env!("CARGO_PKG_VERSION")))],
    );
    rsx! {
        header { class: "title-bar",
            img { class: "title-bar__brand", src: BRAND_ICON, alt: translator.tr("app-name") }
            p { class: "title-bar__path",
                span { class: "title-bar__library",
                    a {
                        id: "{LIBRARY_CRUMB_ID}",
                        href: "#",
                        onclick: move |event: MouseEvent| {
                            event.prevent_default();
                            on_library.call(());
                        },
                        {translator.tr("library-crumb-library")}
                    }
                }
                span { class: "title-bar__map", {translator.tr("kits-title")} }
            }
            WindowDragRegion {}
            span { class: "title-bar__version", {version} }
            WindowControls { labels: window_labels }
        }
    }
}

/// O título, a contagem (só com kits) e o "Importar kit…", parado enquanto uma
/// importação roda.
#[component]
fn KitsHead(count: usize) -> Element {
    let translator = use_translator();
    let driver = try_use_context::<KitDriver>();
    let status = try_use_context::<Signal<KitImportStatus>>();
    let running = status.is_some_and(|status| status.read().is_running());
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    let meta =
        (count > 0).then(|| translator.tr_with("kits-meta", &[("count", MessageArg::from(count))]));
    rsx! {
        div { class: "library-head",
            div {
                h1 { class: "library-head__title", {translator.tr("kits-title")} }
                p { class: "library-head__meta", {meta} }
            }
            div { class: "library-head__actions",
                PrimaryButton {
                    label: translator.tr("kits-import"),
                    kind: PrimaryButtonKind::Button,
                    inline: true,
                    busy: running,
                    onclick: move |_| {
                        if let Some(driver) = &driver {
                            driver.start();
                        }
                    },
                }
            }
        }
    }
}

/// O que vem abaixo do cabeçalho: a lista, o convite ou o erro de leitura.
#[component]
fn KitsBody(catalog: KitCatalog, on_remove: EventHandler<String>) -> Element {
    let translator = use_translator();
    let driver = try_use_context::<KitDriver>();
    let revision = try_use_context::<Signal<KitRevision>>().map_or_default(|revision| revision());
    match catalog {
        KitCatalog::Unreadable => rsx! {
            div { class: "library-state",
                p { class: "library-state__text", role: "alert", {translator.tr("kits-unreadable")} }
                div {
                    SecondaryButton {
                        label: translator.tr("kits-retry"),
                        onclick: move |_| {
                            if let Some(driver) = &driver {
                                driver.retry();
                            }
                        },
                    }
                }
            }
        },
        KitCatalog::Ready(kits) if kits.is_empty() => rsx! {
            div { class: "library-state",
                h2 { class: "library-state__title", {translator.tr("kits-empty-title")} }
                p { class: "library-state__text", {translator.tr("kits-empty-text")} }
            }
        },
        KitCatalog::Ready(kits) => rsx! {
            KitList { kits, revision, on_remove }
        },
    }
}
