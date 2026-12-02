//! A abertura com um token guardado: espera o `GET /me` antes de decidir entre
//! o editor e o login. O editor nunca aparece antes da resposta, e a tela
//! nunca mostra o endereço do servidor nem a contagem até a próxima tentativa.

use dioxus::prelude::*;

use crate::components::{PrimaryButton, PrimaryButtonKind};
use crate::i18n::use_translator;
use crate::routes::login::AuthFrame;

/// Em que pé está a abertura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootPhase {
    /// Esperando a primeira resposta do `GET /me`: "Abrindo sua sessão".
    Checking,
    /// O server não respondeu; o app tenta de novo sozinho.
    Offline,
}

/// "Abrindo sua sessão": um `role="status"` que o leitor de tela anuncia.
#[component]
fn CheckingStatus() -> Element {
    let translator = use_translator();
    rsx! {
        section { class: "boot-status", role: "status", "aria-live": "polite",
            h1 { class: "auth-column__title", {translator.tr("auth-boot-checking-title")} }
            p { class: "boot-status__line", {translator.tr("auth-boot-checking-line")} }
            p { class: "boot-status__detail", {translator.tr("auth-boot-checking-detail")} }
        }
    }
}

/// "Sem conexão com o servidor" e o botão que adianta a próxima tentativa.
#[component]
fn OfflineStatus(on_retry: EventHandler<()>) -> Element {
    let translator = use_translator();
    rsx! {
        section { class: "boot-status", role: "alert",
            h1 { class: "auth-column__title", {translator.tr("auth-boot-offline-title")} }
            p { class: "boot-status__detail", {translator.tr("auth-boot-offline-detail")} }
            PrimaryButton {
                label: translator.tr("auth-boot-retry"),
                kind: PrimaryButtonKind::Button,
                inline: true,
                onclick: move |_| on_retry.call(()),
            }
        }
    }
}

/// A tela da abertura na moldura do login. `on_retry` é o "Tentar agora".
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::routes::boot::{BootPhase, BootScreen};
/// use dioxus::prelude::*;
///
/// fn opening() -> Element {
///     rsx! { BootScreen { phase: BootPhase::Checking, on_retry: |()| {} } }
/// }
/// # let mut dom = VirtualDom::new(opening);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Abrindo sua sessão"));
/// ```
#[component]
pub fn BootScreen(phase: BootPhase, on_retry: EventHandler<()>) -> Element {
    rsx! {
        AuthFrame {
            match phase {
                BootPhase::Checking => rsx! { CheckingStatus {} },
                BootPhase::Offline => rsx! { OfflineStatus { on_retry } },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::login::tests::render_auth_screen;

    /// O texto que a tela mostra, sem as tags (onde `h1` tem dígito).
    fn text_outside_tags(html: &str) -> String {
        html.split('<')
            .filter_map(|piece| piece.split_once('>').map(|(_, text)| text))
            .collect()
    }

    #[component]
    fn BootRoot(phase: BootPhase) -> Element {
        rsx! { BootScreen { phase, on_retry: |()| {} } }
    }

    fn render_boot(phase: BootPhase) -> String {
        render_auth_screen(|| VirtualDom::new_with_props(BootRoot, BootRootProps { phase }))
    }

    #[test]
    fn checking_announces_the_connection_as_a_status() {
        let html = render_boot(BootPhase::Checking);
        assert!(html.contains("role=\"status\""), "{html}");
        assert!(html.contains(">Abrindo sua sessão</h1>"), "{html}");
        assert!(html.contains(">Conectando ao servidor…</p>"), "{html}");
        assert!(!html.contains("<button"), "{html}");
    }

    #[test]
    fn offline_offers_to_retry_without_a_countdown() {
        let html = render_boot(BootPhase::Offline);
        assert!(html.contains("role=\"alert\""), "{html}");
        assert!(html.contains(">Sem conexão com o servidor</h1>"), "{html}");
        assert!(html.contains("type=\"button\""), "{html}");
        assert!(html.contains(">Tentar agora</button>"), "{html}");
        let status = &html[html.find("boot-status").expect("status section")..];
        assert!(
            !text_outside_tags(status).contains(|character: char| character.is_ascii_digit()),
            "{status}"
        );
    }
}
