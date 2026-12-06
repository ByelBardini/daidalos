//! Barra de título da moldura: a marca, o caminho até o mapa, desfazer/refazer,
//! o estado do salvamento e, com sessão, a conta com o botão Sair.

use dioxus::prelude::*;

use crate::components::{
    IconButton, IconName, WindowControls, WindowDragRegion, use_window_control_labels,
};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::SaveStatus;

const BRAND_ICON: Asset = asset!("/assets/brand/daidalos-icon.svg");

/// A conta mostrada na barra de título: o nome e o que o "Sair" faz.
#[derive(Clone, PartialEq)]
pub struct TitleBarAccount {
    /// O nome de usuário da sessão.
    pub username: String,
    /// Chamado no clique do "Sair".
    pub on_sign_out: EventHandler<()>,
}

/// Um nível do caminho até o mapa. Com `on_select`, é um link que volta à
/// biblioteca; sem ele, o texto do mapa aberto.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::TitleCrumb;
///
/// let map = TitleCrumb { label: "Cripta".to_owned(), on_select: None };
/// assert!(map.on_select.is_none());
/// ```
#[derive(Clone, PartialEq)]
pub struct TitleCrumb {
    /// O texto do nível.
    pub label: String,
    /// O clique no nível; `None` no mapa aberto.
    pub on_select: Option<EventHandler<()>>,
}

/// Desfazer e refazer na barra de título: se há passo para cada lado e o
/// que o clique faz.
#[derive(Clone, PartialEq)]
pub struct TitleBarHistory {
    /// Há passo para desfazer.
    pub can_undo: bool,
    /// Há passo para refazer.
    pub can_redo: bool,
    /// Chamado no clique do "Desfazer".
    pub on_undo: EventHandler<()>,
    /// Chamado no clique do "Refazer".
    pub on_redo: EventHandler<()>,
}

/// Barra de título: a marca, o caminho, desfazer e refazer (com `history`,
/// habilitados conforme a pilha; sem ele, desabilitados). Com `path`, o caminho
/// "Biblioteca / pasta / mapa" com os níveis clicáveis; sem ele (a cena de
/// carga, o mockup), "Biblioteca / Mapa sem nome". Com `save`, o estado do
/// salvamento (`span.title-bar__save`, `role="status"`) depois de
/// desfazer/refazer. Com `account`, o nome do usuário e o "Sair" vêm depois.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::TitleBar;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn title() -> Element {
///     rsx! { TitleBar {} }
/// }
/// # let mut dom = VirtualDom::new(title);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Mapa sem nome"));
/// ```
#[component]
pub fn TitleBar(
    #[props(default)] account: Option<TitleBarAccount>,
    #[props(default)] path: Vec<TitleCrumb>,
    #[props(default)] history: Option<TitleBarHistory>,
    #[props(default)] save: Option<SaveStatus>,
) -> Element {
    let translator = use_translator();
    let window_labels = use_window_control_labels();
    let path = if path.is_empty() {
        untitled_path(&translator)
    } else {
        path
    };
    let last = path.len().saturating_sub(1);
    rsx! {
        header { class: "title-bar",
            img {
                class: "title-bar__brand",
                src: BRAND_ICON,
                alt: translator.tr("app-name"),
            }
            p { class: "title-bar__path",
                for (index, crumb) in path.into_iter().enumerate() {
                    TitlePathLevel { key: "{index}", crumb, last: index == last }
                }
            }
            WindowDragRegion {}
            HistoryButtons { history, save }
            if let Some(account) = account {
                AccountBadge { account }
            }
            WindowControls { labels: window_labels }
        }
    }
}

/// O caminho sem documento: "Biblioteca / Mapa sem nome", nenhum clicável.
fn untitled_path(translator: &Translator) -> Vec<TitleCrumb> {
    let library = TitleCrumb {
        label: translator.tr("editor-breadcrumb-library"),
        on_select: None,
    };
    let map = TitleCrumb {
        label: translator.tr("editor-untitled-map"),
        on_select: None,
    };
    vec![library, map]
}

/// Um nível: o último é o mapa (`span.title-bar__map`); os outros, a
/// biblioteca e as pastas (`span.title-bar__library`), com link quando voltam
/// a algum lugar.
#[component]
fn TitlePathLevel(crumb: TitleCrumb, last: bool) -> Element {
    let TitleCrumb { label, on_select } = crumb;
    if last {
        return rsx! {
            span { class: "title-bar__map", {label} }
        };
    }
    let Some(on_select) = on_select else {
        return rsx! {
            span { class: "title-bar__library", {label} }
        };
    };
    rsx! {
        span { class: "title-bar__library",
            a {
                href: "#",
                onclick: move |event: MouseEvent| {
                    event.prevent_default();
                    on_select.call(());
                },
                {label}
            }
        }
    }
}

/// Desfazer e refazer (sem `history`, os dois desabilitados) e o estado do
/// salvamento.
#[component]
fn HistoryButtons(history: Option<TitleBarHistory>, save: Option<SaveStatus>) -> Element {
    let translator = use_translator();
    let (can_undo, can_redo) = history.as_ref().map_or((false, false), |history| {
        (history.can_undo, history.can_redo)
    });
    let on_undo = history.as_ref().map(|history| history.on_undo);
    let on_redo = history.as_ref().map(|history| history.on_redo);
    rsx! {
        div { class: "title-bar__actions",
            IconButton {
                icon: IconName::Undo,
                aria_label: translator.tr("editor-undo"),
                disabled: !can_undo,
                onclick: move |_| call_history_step(on_undo),
            }
            IconButton {
                icon: IconName::Redo,
                aria_label: translator.tr("editor-redo"),
                disabled: !can_redo,
                onclick: move |_| call_history_step(on_redo),
            }
            if let Some(save) = save {
                span { class: save_class(save), role: "status", {translator.tr(save_key(save))} }
            }
        }
    }
}

/// A chave do texto de cada estado: "Salvo", "Salvando…" (esperando o prazo
/// também), "Não salvo", "Salvamento parado".
const fn save_key(save: SaveStatus) -> &'static str {
    match save {
        SaveStatus::Saved => "editor-save-saved",
        SaveStatus::Pending | SaveStatus::Saving => "editor-save-saving",
        SaveStatus::Failed { .. } => "editor-save-failed",
        SaveStatus::Stopped(_) => "editor-save-stopped",
    }
}

/// A classe do estado: falha e parada em vermelho (`--error`).
const fn save_class(save: SaveStatus) -> &'static str {
    match save {
        SaveStatus::Failed { .. } | SaveStatus::Stopped(_) => {
            "title-bar__save title-bar__save--error"
        }
        SaveStatus::Saved | SaveStatus::Pending | SaveStatus::Saving => "title-bar__save",
    }
}

fn call_history_step(step: Option<EventHandler<()>>) {
    if let Some(step) = step {
        step.call(());
    }
}

/// O nome da conta e o botão de ícone "Sair da conta <usuário>".
#[component]
fn AccountBadge(account: TitleBarAccount) -> Element {
    let translator = use_translator();
    let label = translator.tr_with(
        "editor-sign-out",
        &[("username", MessageArg::from(account.username.as_str()))],
    );
    let on_sign_out = account.on_sign_out;
    rsx! {
        div { class: "title-bar__account",
            span { class: "title-bar__user", {account.username} }
            IconButton {
                icon: IconName::LogOut,
                aria_label: label,
                onclick: move |_| on_sign_out.call(()),
            }
        }
    }
}

#[cfg(test)]
mod tests;
