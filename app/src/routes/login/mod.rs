//! A tela de login e a moldura de duas colunas que ela divide com a abertura
//! (`routes::boot`): o trecho de mapa à esquerda, a coluna do formulário à
//! direita. Guiadas por props: quem decide o estado é a sessão (fase 10).

mod login_form;
mod map_art;

use daidalos_api::auth::LoginRequest;
use dioxus::prelude::*;

use crate::i18n::use_translator;
use crate::services::AuthFailure;
use crate::state::SignedOutNotice;
use login_form::LoginForm;
pub use map_art::MapArt;

/// A asa no disco. Fixa, do próprio repositório; a cor crua mora no arquivo
/// da marca, fora de `app/src/`.
const BRAND_ICON_SVG: &str = include_str!("../../../assets/brand/daidalos-icon.svg");

/// A assinatura: a asa + DAIDALOS em Cinzel, lida como uma imagem só.
#[component]
fn BrandLockup() -> Element {
    let name = use_translator().tr("auth-brand-name");
    rsx! {
        div { class: "brand-lockup", role: "img", "aria-label": "{name}",
            span { "aria-hidden": "true", dangerous_inner_html: BRAND_ICON_SVG }
            span { class: "brand-lockup__name", "aria-hidden": "true", "{name}" }
        }
    }
}

/// A coluna da esquerda: assinatura, o mapa sangrando nas laterais e a frase.
#[component]
fn AuthArt() -> Element {
    let translator = use_translator();
    rsx! {
        aside { class: "auth-art",
            div { class: "auth-art__head", BrandLockup {} }
            MapArt {}
            div { class: "auth-art__foot",
                p { class: "auth-art__motto", {translator.tr("auth-motto")} }
            }
        }
    }
}

/// A tela inteira antes do app (`div.auth-screen`): o mapa à esquerda e
/// `children` na coluna da direita.
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::routes::login::AuthFrame;
/// use dioxus::prelude::*;
///
/// fn frame() -> Element {
///     rsx! { AuthFrame { h1 { "Entrar" } } }
/// }
/// # let mut dom = VirtualDom::new(frame);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("auth-column__body"));
/// ```
#[component]
pub fn AuthFrame(children: Element) -> Element {
    rsx! {
        div { class: "auth-screen",
            AuthArt {}
            main { class: "auth-column",
                div { class: "auth-column__body", {children} }
            }
        }
    }
}

/// A tela de login. `notice` diz por que caiu aqui ("Sua sessão terminou"),
/// `failure` é a falha do último envio e `busy` trava o botão em "Entrando…".
/// `on_submit` recebe o pedido já validado pelo `LoginRequest::new`.
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::routes::login::LoginScreen;
/// use dioxus::prelude::*;
///
/// fn login() -> Element {
///     rsx! { LoginScreen { on_submit: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(login);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Manter conectado"));
/// ```
#[component]
pub fn LoginScreen(
    #[props(default)] notice: Option<SignedOutNotice>,
    on_submit: EventHandler<LoginRequest>,
    #[props(default)] failure: Option<AuthFailure>,
    #[props(default)] busy: bool,
) -> Element {
    let translator = use_translator();
    rsx! {
        AuthFrame {
            header {
                h1 { class: "auth-column__title", {translator.tr("auth-login-title")} }
                p { class: "auth-column__lead", {translator.tr("auth-login-lead")} }
            }
            LoginForm { notice, failure, busy, on_submit }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::i18n::Translator;
    use crate::i18n::recording::RecordingSubscriber;
    use crate::services::ServerUrl;

    /// Monta o DOM com o `Translator` pt-BR, renderiza e confere o que vale
    /// para toda tela antes do app: nenhuma chave faltando no `.ftl`, nenhum
    /// endereço do servidor e o mapa fora da árvore de acessibilidade.
    pub(crate) fn render_auth_screen(build: impl FnOnce() -> VirtualDom) -> String {
        let (html, events) = RecordingSubscriber::capture(|| {
            let mut dom = build();
            dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        });
        let warnings: Vec<&String> = events
            .iter()
            .filter(|line| line.starts_with("WARN") || line.starts_with("ERROR"))
            .collect();
        assert_eq!(
            warnings,
            Vec::<&String>::new(),
            "missing Fluent keys in {html}"
        );
        assert_never_shows_the_server(&html);
        assert!(
            html.contains("<div class=\"auth-art__window\" aria-hidden=\"true\"><svg"),
            "the map must be hidden from screen readers: {html}"
        );
        html
    }

    fn assert_never_shows_the_server(html: &str) {
        let server = ServerUrl::from_build()
            .expect("the build url is valid")
            .to_string();
        for forbidden in ["127.0.0.1", "http://", "https://", server.as_str()] {
            assert!(
                !visible_markup(html).contains(forbidden),
                "{forbidden} in {html}"
            );
        }
    }

    /// O HTML sem o SVG do mapa e da marca, cujo `xmlns` é um `http://` que
    /// nunca chega à tela.
    fn visible_markup(html: &str) -> String {
        html.replace("xmlns=\"http://www.w3.org/2000/svg\"", "")
    }

    /// Os estados da tela, sem o `on_submit` (que só nasce dentro do runtime).
    #[derive(Clone, Copy, Default)]
    struct LoginState {
        notice: Option<SignedOutNotice>,
        failure: Option<AuthFailure>,
        busy: bool,
    }

    #[component]
    fn LoginRoot(
        notice: Option<SignedOutNotice>,
        failure: Option<AuthFailure>,
        busy: bool,
    ) -> Element {
        rsx! { LoginScreen { notice, failure, busy, on_submit: |_| {} } }
    }

    fn render_login(state: LoginState) -> String {
        let props = LoginRootProps {
            notice: state.notice,
            failure: state.failure,
            busy: state.busy,
        };
        render_auth_screen(|| VirtualDom::new_with_props(LoginRoot, props))
    }

    fn login_props() -> LoginState {
        LoginState::default()
    }

    fn login_failing_with(failure: AuthFailure) -> String {
        render_login(LoginState {
            failure: Some(failure),
            ..login_props()
        })
    }

    /// O texto do aviso em linha (`p.form-message`), sem o ícone.
    fn form_message_text(html: &str) -> &str {
        let start = html
            .find("class=\"form-message")
            .expect("a form message is shown");
        let text_start = html[start..].find("<span>").expect("message text") + start + 6;
        let text_end = html[text_start..].find("</span>").expect("text closes") + text_start;
        &html[text_start..text_end]
    }

    #[test]
    fn default_login_shows_the_approved_form() {
        let html = render_login(login_props());
        assert!(
            html.contains("role=\"img\" aria-label=\"DAIDALOS\""),
            "{html}"
        );
        assert!(html.contains(">Entrar</h1>"), "{html}");
        assert!(html.contains(">Usuário</label>"), "{html}");
        assert!(html.contains(">Senha</label>"), "{html}");
        assert!(
            html.contains(" checked"),
            "Manter conectado starts checked: {html}"
        );
        assert!(html.contains("Manter conectado"), "{html}");
        assert!(html.contains("aria-label=\"Mostrar senha\""), "{html}");
        assert!(html.contains(">Entrar</button>"), "{html}");
        assert!(
            !html.contains("form-message"),
            "no notice by default: {html}"
        );
    }

    #[test]
    fn busy_login_disables_the_button_and_marks_the_form() {
        let html = render_login(LoginState {
            busy: true,
            ..login_props()
        });
        assert!(html.contains("aria-busy=\"true\""), "{html}");
        assert!(html.contains(" disabled"), "{html}");
        assert!(html.contains(">Entrando…</button>"), "{html}");
    }

    #[test]
    fn wrong_credentials_are_an_alert() {
        let html = login_failing_with(AuthFailure::InvalidCredentials);
        assert!(html.contains("role=\"alert\""), "{html}");
        assert_eq!(form_message_text(&html), "Usuário ou senha incorretos.");
    }

    #[test]
    fn rate_limit_never_says_how_long_to_wait() {
        let html = login_failing_with(AuthFailure::RateLimited);
        let message = form_message_text(&html);
        assert_eq!(
            message,
            "Muitas tentativas seguidas. Espere um pouco e tente de novo."
        );
        assert!(
            !message.contains(|character: char| character.is_ascii_digit()),
            "{message}"
        );
    }

    #[test]
    fn offline_login_says_there_is_no_connection() {
        let html = login_failing_with(AuthFailure::Offline);
        assert_eq!(
            form_message_text(&html),
            "Sem conexão com o servidor. Confira sua internet e tente de novo."
        );
    }

    #[test]
    fn server_side_failures_show_the_generic_message() {
        for failure in [AuthFailure::Unauthenticated, AuthFailure::Unexpected] {
            let html = login_failing_with(failure);
            assert_eq!(
                form_message_text(&html),
                "Algo deu errado do nosso lado. Tente de novo em instantes."
            );
        }
    }

    #[test]
    fn ended_session_is_a_neutral_status() {
        let html = render_login(LoginState {
            notice: Some(SignedOutNotice::SessionEnded),
            ..login_props()
        });
        assert!(html.contains("role=\"status\""), "{html}");
        assert!(
            form_message_text(&html).starts_with("Sua sessão terminou."),
            "{html}"
        );
    }

    #[test]
    fn a_failure_replaces_the_ended_session_notice() {
        let html = render_login(LoginState {
            notice: Some(SignedOutNotice::SessionEnded),
            failure: Some(AuthFailure::InvalidCredentials),
            ..login_props()
        });
        assert!(!html.contains("Sua sessão terminou."), "{html}");
        assert_eq!(html.matches("class=\"form-message").count(), 1, "{html}");
    }
}
