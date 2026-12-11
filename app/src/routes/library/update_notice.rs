//! O aviso de atualização na área da biblioteca, entre o cabeçalho e a busca:
//! o que o [`AppUpdate`] diz e os botões "Atualizar agora", "Depois" e
//! "Tentar de novo". Baixado e instalando não têm aviso: o app fecha.

use dioxus::prelude::*;

use super::update_host::UpdateActions;
use crate::components::{
    PrimaryButton, PrimaryButtonKind, SecondaryButton, SecondaryButtonSize, TextButton,
};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::UpdateVersion;
use crate::state::AppUpdate;

/// O aviso do contexto do [`UpdateHost`](super::UpdateHost); sem ele (a tela
/// montada sozinha), nada.
#[component]
pub(super) fn LibraryUpdateNotice() -> Element {
    let state = try_use_context::<Signal<AppUpdate>>();
    let actions = try_use_context::<UpdateActions>();
    let (Some(state), Some(actions)) = (state, actions) else {
        return rsx! {};
    };
    rsx! {
        UpdateNotice { update: state(), on_download: actions.download, on_later: actions.postpone }
    }
}

/// O aviso de um estado.
#[component]
fn UpdateNotice(
    update: AppUpdate,
    on_download: EventHandler<()>,
    on_later: EventHandler<()>,
) -> Element {
    match update {
        AppUpdate::Available(version) => {
            rsx! { AvailableNotice { version, on_download, on_later } }
        }
        AppUpdate::Downloading { ref version, .. } => rsx! {
            DownloadingNotice { version: version.clone(), percent: update.percent() }
        },
        AppUpdate::Failed(_) => rsx! { FailedNotice { on_download, on_later } },
        AppUpdate::Idle
        | AppUpdate::Downloaded(_)
        | AppUpdate::Installing(_)
        | AppUpdate::Postponed(_) => rsx! {},
    }
}

/// A mensagem com a versão que vem.
fn with_version(translator: &Translator, key: &str, version: &UpdateVersion) -> String {
    translator.tr_with(key, &[("version", MessageArg::from(version.to_string()))])
}

#[component]
fn AvailableNotice(
    version: UpdateVersion,
    on_download: EventHandler<()>,
    on_later: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "update-notice", role: "status",
            p { class: "update-notice__text",
                {with_version(&translator, "library-update-available", &version)}
                span { class: "update-notice__detail", {translator.tr("library-update-available-detail")} }
            }
            TextButton { label: translator.tr("library-update-later"), onclick: move |_| on_later.call(()) }
            PrimaryButton {
                label: translator.tr("library-update-now"),
                kind: PrimaryButtonKind::Button,
                inline: true,
                onclick: move |_| on_download.call(()),
            }
        }
    }
}

/// `percent` é `None` quando o servidor não disse o tamanho: a barra fica
/// indeterminada.
#[component]
fn DownloadingNotice(version: UpdateVersion, percent: Option<u8>) -> Element {
    let translator = use_translator();
    let percent_text = percent.map(|done| {
        let args = [("percent", MessageArg::from(u32::from(done)))];
        translator.tr_with("library-update-percent", &args)
    });
    rsx! {
        div { class: "update-notice", role: "status",
            p { class: "update-notice__text",
                {with_version(&translator, "library-update-downloading", &version)}
            }
            progress {
                max: "100",
                value: percent.map(|done| done.to_string()),
                "aria-label": translator.tr("library-update-progress-label"),
            }
            if let Some(text) = percent_text {
                span { class: "update-notice__percent", {text} }
            }
        }
    }
}

#[component]
fn FailedNotice(on_download: EventHandler<()>, on_later: EventHandler<()>) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "update-notice update-notice--error", role: "alert",
            p { class: "update-notice__text", {translator.tr("library-update-failed")} }
            TextButton { label: translator.tr("library-update-later"), onclick: move |_| on_later.call(()) }
            SecondaryButton {
                label: translator.tr("library-retry"),
                size: SecondaryButtonSize::Small,
                onclick: move |_| on_download.call(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::{EventLog, ravenloft_view, screen_dom};
    use crate::services::{DownloadChunk, UpdateVersion};

    fn version() -> UpdateVersion {
        UpdateVersion::new("0.2.0")
    }

    fn notice_of(update: AppUpdate) -> String {
        #[component]
        fn UnderTest(update: AppUpdate) -> Element {
            rsx! { UpdateNotice { update, on_download: |()| {}, on_later: |()| {} } }
        }
        let mut dom = VirtualDom::new_with_props(UnderTest, UnderTestProps { update });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn downloading(received: u64, total: Option<u64>) -> AppUpdate {
        AppUpdate::Available(version())
            .start_download()
            .on_chunk(DownloadChunk {
                bytes: received,
                total,
            })
    }

    #[test]
    fn nothing_found_and_postponed_show_no_notice() {
        for update in [AppUpdate::Idle, AppUpdate::Postponed(version())] {
            let html = notice_of(update.clone());
            assert!(!html.contains("update-notice"), "{update:?}: {html}");
        }
    }

    #[test]
    fn downloaded_and_installing_have_no_approved_screen() {
        for update in [
            AppUpdate::Downloaded(version()),
            AppUpdate::Installing(version()),
        ] {
            let html = notice_of(update.clone());
            assert!(!html.contains("update-notice"), "{update:?}: {html}");
        }
    }

    #[test]
    fn an_available_version_offers_now_or_later() {
        let html = notice_of(AppUpdate::Available(version()));
        assert!(
            html.contains("<div class=\"update-notice\" role=\"status\">"),
            "{html}"
        );
        for text in [
            "A versão 0.2.0 está disponível.",
            "O app fecha, instala e abre de novo. Seus mapas ficam como estão.",
            ">Depois</button>",
            ">Atualizar agora</button>",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        assert!(
            html.find(">Depois<") < html.find(">Atualizar agora<"),
            "{html}"
        );
    }

    #[test]
    fn downloading_shows_the_progress_and_the_percentage() {
        let html = notice_of(downloading(84, Some(200)));
        assert!(html.contains("Baixando a versão 0.2.0…"), "{html}");
        assert!(
            html.contains("aria-label=\"Download da atualização\""),
            "{html}"
        );
        assert!(html.contains("max=\"100\" value=\"42\""), "{html}");
        assert!(html.contains(">42%</span>"), "{html}");
        assert!(!html.contains("<button"), "{html}");
    }

    #[test]
    fn downloading_without_a_size_has_no_percentage() {
        let html = notice_of(downloading(84, None));
        assert!(html.contains("<progress"), "{html}");
        assert!(!html.contains("value="), "{html}");
        assert!(!html.contains('%'), "{html}");
    }

    #[test]
    fn a_failure_is_an_alert_with_try_again() {
        let html = notice_of(AppUpdate::Failed(version()));
        assert!(
            html.contains("<div class=\"update-notice update-notice--error\" role=\"alert\">"),
            "{html}"
        );
        for text in [
            "Não deu para baixar a atualização. Confira sua internet e tente de novo.",
            ">Depois</button>",
            ">Tentar de novo</button>",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
    }

    #[test]
    fn the_library_puts_the_notice_between_the_header_and_the_search() {
        let mut dom = screen_dom(ravenloft_view(), &EventLog::default());
        let state = dom.in_scope(dioxus::core::ScopeId::ROOT, || {
            Signal::new(AppUpdate::Available(version()))
        });
        let actions = dom.in_scope(dioxus::core::ScopeId::ROOT, || UpdateActions {
            download: Callback::new(|()| {}),
            postpone: Callback::new(|()| {}),
            install: Callback::new(|()| {}),
        });
        dom.provide_root_context(state);
        dom.provide_root_context(actions);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let notice = html.find("update-notice").expect("the notice is shown");
        assert!(html.find("library-head__title") < Some(notice), "{html}");
        assert!(Some(notice) < html.find("library-tools"), "{html}");
    }
}
