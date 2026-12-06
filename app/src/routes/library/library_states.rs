//! Os estados da área da biblioteca fora da grade: carregando (esqueleto),
//! vazia, erro de carga, busca sem resultado e o aviso de uma ação.

use dioxus::prelude::*;

use crate::components::{
    FormMessage, FormMessageTone, IconName, PrimaryButton, PrimaryButtonKind, SecondaryButton,
};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::LibraryFailure;
use crate::state::{LibraryAction, LibraryNotice};

/// Quantos cartões de esqueleto a grade mostra carregando.
const SKELETON_TILES: usize = 8;

/// Carregando: o título de pé, "Abrindo a biblioteca…" em `role="status"` e a
/// grade em esqueleto, sem brilho que corre.
#[component]
pub(super) fn LibraryLoading(title: String) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "library-head",
            div {
                h1 { class: "library-head__title", {title} }
                p { class: "library-head__meta", role: "status", {translator.tr("library-loading")} }
            }
        }
        ul { class: "map-grid", "aria-hidden": "true",
            for index in 0..SKELETON_TILES {
                li { key: "{index}", class: "skeleton-tile",
                    div { class: "skeleton skeleton-tile__thumb" }
                    div { class: "skeleton skeleton-tile__line" }
                    div { class: "skeleton skeleton-tile__line skeleton-tile__line--short" }
                }
            }
        }
    }
}

/// A biblioteca sem mapa nem pasta: o convite e as duas ações.
#[component]
pub(super) fn EmptyLibrary(
    on_new_map: EventHandler<()>,
    on_new_folder: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "library-state",
            h2 { class: "library-state__title", {translator.tr("library-empty-title")} }
            p { class: "library-state__text", {translator.tr("library-empty-text")} }
            div { class: "library-state__actions",
                PrimaryButton {
                    label: translator.tr("library-new-map"),
                    kind: PrimaryButtonKind::Button,
                    inline: true,
                    onclick: move |_| on_new_map.call(()),
                }
                SecondaryButton {
                    label: translator.tr("library-new-folder"),
                    icon: IconName::Folder,
                    onclick: move |_| on_new_folder.call(()),
                }
            }
        }
    }
}

/// A leitura falhou: o aviso em linha com a falha e "Tentar de novo".
#[component]
pub(super) fn LoadFailed(failure: LibraryFailure, on_retry: EventHandler<()>) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "library-state",
            FormMessage { tone: FormMessageTone::Error, text: translator.tr(load_failure_key(failure)) }
            SecondaryButton {
                label: translator.tr("library-retry"),
                onclick: move |_| on_retry.call(()),
            }
        }
    }
}

/// O texto de uma leitura que falhou: só a falta de rede tem texto próprio.
fn load_failure_key(failure: LibraryFailure) -> &'static str {
    match failure {
        LibraryFailure::Offline => "library-load-offline",
        _ => "library-load-unexpected",
    }
}

/// A busca não achou nada: a frase com o texto e "Limpar busca".
#[component]
pub(super) fn SearchEmpty(text: String, on_clear: EventHandler<()>) -> Element {
    let translator = use_translator();
    let sentence = translator.tr_with("library-search-empty", &[("text", MessageArg::from(text))]);
    rsx! {
        div { class: "library-state",
            p { class: "library-state__text", {sentence} }
            SecondaryButton {
                label: translator.tr("library-search-clear"),
                onclick: move |_| on_clear.call(()),
            }
        }
    }
}

/// O aviso da última ação no topo da área.
#[component]
pub(super) fn NoticeMessage(notice: LibraryNotice) -> Element {
    let translator = use_translator();
    let (tone, text) = notice_text(&translator, &notice);
    rsx! { FormMessage { tone, text } }
}

/// O tom e o texto de cada aviso: falha e conflito são erro; o restaurar
/// órfão é neutro.
fn notice_text(translator: &Translator, notice: &LibraryNotice) -> (FormMessageTone, String) {
    match notice {
        LibraryNotice::VersionConflict => (
            FormMessageTone::Error,
            translator.tr("library-notice-version-conflict"),
        ),
        LibraryNotice::ActionFailed { action, failure } => {
            let args = [
                ("action", MessageArg::from(action_id(*action))),
                ("failure", MessageArg::from(failure_id(*failure))),
            ];
            let text = translator.tr_with("library-notice-failed", &args);
            (FormMessageTone::Error, text)
        }
        LibraryNotice::RestoredToRoot { name, origin } => (
            FormMessageTone::Neutral,
            restored_text(translator, name, origin.as_deref()),
        ),
    }
}

fn restored_text(translator: &Translator, name: &str, origin: Option<&str>) -> String {
    let name = ("name", MessageArg::from(name));
    let Some(origin) = origin else {
        return translator.tr_with("library-notice-restored-to-root-plain", &[name]);
    };
    let origin = ("origin", MessageArg::from(origin));
    translator.tr_with("library-notice-restored-to-root", &[name, origin])
}

/// O nome da ação no seletor `$action` do `library-notice-failed`.
fn action_id(action: LibraryAction) -> &'static str {
    match action {
        LibraryAction::CreateMap => "create-map",
        LibraryAction::RenameMap => "rename-map",
        LibraryAction::MoveItem => "move-item",
        LibraryAction::DuplicateMap => "duplicate-map",
        LibraryAction::TrashItem => "trash-item",
        LibraryAction::CreateFolder => "create-folder",
        LibraryAction::RenameFolder => "rename-folder",
        LibraryAction::SetTags => "set-tags",
        LibraryAction::RenameTag => "rename-tag",
        LibraryAction::DeleteTag => "delete-tag",
        LibraryAction::Restore => "restore",
        LibraryAction::Purge => "purge",
        LibraryAction::EmptyTrash => "empty-trash",
    }
}

/// O nome da falha no seletor `$failure`; o que a tela não explica vira
/// "algo deu errado".
fn failure_id(failure: LibraryFailure) -> &'static str {
    match failure {
        LibraryFailure::Offline => "offline",
        LibraryFailure::NotFound => "not-found",
        LibraryFailure::TagExists => "tag-exists",
        LibraryFailure::FolderIntoItself => "folder-into-itself",
        LibraryFailure::FolderTooDeep => "folder-too-deep",
        LibraryFailure::Unauthenticated
        | LibraryFailure::VersionConflict
        | LibraryFailure::DocumentTooLarge
        | LibraryFailure::Unexpected => "unexpected",
    }
}

#[cfg(test)]
mod tests {
    use daidalos_api::maps::SearchText;

    use super::*;
    use crate::routes::library::fixtures::{ravenloft_view, render_screen};
    use crate::state::{LibraryPlace, LibraryView, LoadState};

    fn translator() -> Translator {
        Translator::pt_br().expect("the embedded pt-BR files load")
    }

    #[test]
    fn empty_library_invites_the_first_map() {
        let view = LibraryView {
            load: LoadState::Ready,
            ..LibraryView::default()
        };
        let html = render_screen(view);
        assert!(html.contains("Nenhum mapa ainda"), "{html}");
        assert!(
            html.contains("Crie o primeiro mapa ou uma pasta para a campanha."),
            "{html}"
        );
        assert!(
            html.contains("As tags aparecem aqui quando você marcar um mapa."),
            "{html}"
        );
    }

    #[test]
    fn loading_is_busy_and_says_it_is_opening() {
        let html = render_screen(LibraryView::default());
        assert!(html.contains("aria-busy=\"true\""), "{html}");
        assert!(
            html.contains("role=\"status\">Abrindo a biblioteca…</p>"),
            "{html}"
        );
        assert_eq!(html.matches("skeleton-tile\"").count(), SKELETON_TILES);
    }

    #[test]
    fn offline_load_says_so_without_the_server_address() {
        let view = LibraryView {
            load: LoadState::Failed(LibraryFailure::Offline),
            ..LibraryView::default()
        };
        let html = render_screen(view);
        assert!(
            html.contains("Sem conexão com o servidor. Confira sua internet e tente de novo."),
            "{html}"
        );
        assert!(html.contains("Tentar de novo"), "{html}");
        assert!(
            !html.contains("127.0.0.1") && !html.contains("http"),
            "{html}"
        );
    }

    #[test]
    fn unexpected_load_failure_blames_our_side() {
        let view = LibraryView {
            load: LoadState::Failed(LibraryFailure::Unexpected),
            ..LibraryView::default()
        };
        let html = render_screen(view);
        assert!(
            html.contains("Algo deu errado do nosso lado. Tente de novo em instantes."),
            "{html}"
        );
    }

    #[test]
    fn search_without_results_quotes_the_text() {
        let text = SearchText::new("minotauro").expect("valid search");
        let view = LibraryView {
            place: LibraryPlace::Search(text),
            load: LoadState::Ready,
            ..LibraryView::default()
        };
        let html = render_screen(view);
        assert!(
            html.contains("Nenhum mapa com “minotauro” no nome ou nas tags."),
            "{html}"
        );
        assert!(html.contains("Limpar busca"), "{html}");
    }

    #[test]
    fn version_conflict_notice_sits_above_the_grid() {
        let view = LibraryView {
            notice: Some(LibraryNotice::VersionConflict),
            ..ravenloft_view()
        };
        let html = render_screen(view);
        let notice = html
            .find("Este mapa mudou em outro computador.")
            .expect("the notice is shown");
        let grid = html.find("class=\"map-grid\"").expect("the grid is shown");
        assert!(notice < grid, "{html}");
        assert!(html.contains("role=\"alert\""), "{html}");
    }

    #[test]
    fn failed_action_names_the_action_and_the_failure() {
        let notice = LibraryNotice::ActionFailed {
            action: LibraryAction::DuplicateMap,
            failure: LibraryFailure::Offline,
        };
        let (tone, text) = notice_text(&translator(), &notice);
        assert_eq!(tone, FormMessageTone::Error);
        assert_eq!(
            text,
            "Não deu para duplicar o mapa. Sem conexão com o servidor. Confira sua internet e tente de novo."
        );
    }

    #[test]
    fn restored_orphan_is_a_neutral_notice_naming_the_folder() {
        let notice = LibraryNotice::RestoredToRoot {
            name: "Ponte de Tser".to_owned(),
            origin: Some("Estradas".to_owned()),
        };
        let (tone, text) = notice_text(&translator(), &notice);
        assert_eq!(tone, FormMessageTone::Neutral);
        assert_eq!(
            text,
            "“Ponte de Tser” voltou para Biblioteca: a pasta “Estradas” está na lixeira."
        );
    }

    #[test]
    fn every_action_and_failure_has_its_own_text() {
        let translator = translator();
        let actions = [
            LibraryAction::CreateMap,
            LibraryAction::RenameMap,
            LibraryAction::MoveItem,
            LibraryAction::DuplicateMap,
            LibraryAction::TrashItem,
            LibraryAction::CreateFolder,
            LibraryAction::RenameFolder,
            LibraryAction::SetTags,
            LibraryAction::RenameTag,
            LibraryAction::DeleteTag,
            LibraryAction::Restore,
            LibraryAction::Purge,
            LibraryAction::EmptyTrash,
        ];
        let texts: std::collections::HashSet<String> = actions
            .into_iter()
            .map(|action| {
                let notice = LibraryNotice::ActionFailed {
                    action,
                    failure: LibraryFailure::NotFound,
                };
                notice_text(&translator, &notice).1
            })
            .collect();
        assert_eq!(texts.len(), actions.len(), "{texts:?}");
    }
}
