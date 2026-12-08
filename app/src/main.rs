//! Binário do app desktop do Daidalos: monta a janela, as portas da sessão e
//! abre a primeira tela pela guarda da sessão.

use std::sync::Arc;

use daidalos_app::i18n::Translator;
use daidalos_app::launch_options::{LaunchOptions, SceneMode};
use daidalos_app::routes::{EditorScreen, Route, SessionPorts, use_session_root};
use daidalos_app::services::{
    CredentialStore, HttpAuthApi, IdSource, InMemoryObjectStore, InMemoryTextureStore,
    KeyringCredentialStore, LocalObjectStore, LocalTextureStore, NativeFilePicker, ObjectStore,
    RemoteLibraryRepository, ServerUrl, SystemWallClock, TextureFilePicker, TextureStore,
    UuidV7IdSource, use_desktop_window_chrome,
};
use dioxus::desktop::{Config, LogicalSize, WindowBuilder, icon_from_memory};
use dioxus::prelude::*;

const WINDOW_TITLE: &str = "Daidalos";
const WINDOW_ICON: &[u8] = include_bytes!("../assets/brand/daidalos.ico");
/// O tema referencia as fontes por caminho relativo (`fonts/…`): a pasta vai
/// sem hash para o `url()` do CSS achar os arquivos ao lado do tema.
const THEME_CSS: Asset = asset!("/assets/theme.css");
const FONTS_DIR: Asset = asset!("/assets/fonts", AssetOptions::folder());

fn main() {
    let scene = launch_scene();
    let launcher = dioxus::LaunchBuilder::desktop()
        .with_cfg(window_config())
        .with_context_provider(|| Box::new(pt_br_translator()))
        .with_context(scene)
        .with_context(id_source())
        .with_context_provider(|| Box::new(texture_store()))
        .with_context_provider(|| Box::new(texture_picker()))
        .with_context_provider(|| Box::new(object_store()));
    // A cena de carga não fala com o server: abre o editor sem a guarda.
    match scene {
        SceneMode::Stress => launcher.launch(StressApp),
        SceneMode::Normal => launcher.with_context(session_ports()).launch(App),
    }
}

/// Os ids novos de camada e forma do editor, nas duas cenas.
fn id_source() -> Arc<dyn IdSource> {
    Arc::new(UuidV7IdSource)
}

/// O cache das texturas enviadas, nas duas cenas. Sem pasta de dados o app
/// segue com um cache vazio: o pacote inicial não depende dele e as enviadas
/// aparecem na cor de reserva.
fn texture_store() -> Arc<dyn TextureStore> {
    match LocalTextureStore::in_data_dir() {
        Ok(store) => Arc::new(store),
        Err(error) => {
            tracing::warn!(%error, "texture cache unavailable; uploads draw the fallback color");
            Arc::new(InMemoryTextureStore::default())
        }
    }
}

/// O cache dos objetos importados, nas duas cenas. Sem pasta de dados o app
/// segue com um cache vazio: o set inicial não depende dele.
fn object_store() -> Arc<dyn ObjectStore> {
    match LocalObjectStore::in_data_dir() {
        Ok(store) => Arc::new(store),
        Err(error) => {
            tracing::warn!(%error, "object cache unavailable; imports last only this run");
            Arc::new(InMemoryObjectStore::default())
        }
    }
}

/// O diálogo "Importar textura…", nas duas cenas.
fn texture_picker() -> Arc<dyn TextureFilePicker> {
    Arc::new(NativeFilePicker)
}

/// O cliente do server (auth e biblioteca), o cofre, o token guardado e o
/// relógio, antes da janela. Sem eles o
/// app não tem como abrir sessão: sai citando o erro (o endereço do server vai
/// só para o terminal, nunca para a interface).
#[expect(
    clippy::print_stderr,
    reason = "saída de CLI antes da janela; o logger do Dioxus ainda não existe"
)]
fn session_ports() -> SessionPorts {
    match build_session_ports() {
        Ok(ports) => ports,
        Err(error) => {
            eprintln!("daidalos-app: {error}");
            std::process::exit(1);
        }
    }
}

fn build_session_ports() -> Result<SessionPorts, Box<dyn std::error::Error>> {
    let server_url = ServerUrl::from_build()?;
    let api = HttpAuthApi::new(server_url.clone())?;
    let library = RemoteLibraryRepository::new(server_url)?;
    let store = KeyringCredentialStore::open()?;
    // Cofre ilegível abre o login; o `launch()` do driver lê de novo e registra o erro.
    let stored = store.load().unwrap_or_default();
    Ok(SessionPorts {
        api: Arc::new(api),
        store: Arc::new(store),
        stored,
        library: Arc::new(library),
        clock: Arc::new(SystemWallClock),
    })
}

/// `--stress-scene` abre a cena de carga (spec §9); argumento desconhecido
/// encerra antes da janela, citando o argumento e a lista aceita.
#[expect(
    clippy::print_stderr,
    reason = "saída de CLI antes da janela; o logger do Dioxus ainda não existe"
)]
fn launch_scene() -> SceneMode {
    match LaunchOptions::parse(std::env::args()) {
        Ok(options) => options.scene,
        Err(error) => {
            eprintln!("daidalos-app: {error}");
            std::process::exit(2);
        }
    }
}

fn window_config() -> Config {
    let window = WindowBuilder::new()
        .with_title(WINDOW_TITLE)
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(1024.0, 640.0))
        // Sem a moldura do Windows: a barra é do app (services::window_chrome).
        .with_decorations(false);
    // O menu de contexto do navegador (Voltar, Recarregar, Inspecionar) só no
    // debug, para inspecionar; no release o app não pode parecer uma página.
    // No Windows o WebView2 engole o `drop` do HTML (o arrastar da biblioteca)
    // enquanto o tratador de arquivos soltos do Dioxus estiver ligado.
    let config = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_disable_context_menu(!cfg!(debug_assertions))
        .with_disable_drag_drop_handler(true);
    // Sem o ícone a janela ainda abre, com o ícone padrão do Dioxus.
    match icon_from_memory(WINDOW_ICON) {
        Ok(icon) => config.with_icon(icon),
        Err(_) => config,
    }
}

#[expect(
    clippy::expect_used,
    reason = "roda antes da primeira tela; os .ftl são embutidos e i18n::tests os carrega"
)]
fn pt_br_translator() -> Translator {
    Translator::pt_br().expect("the embedded pt-BR .ftl files load (checked by i18n::tests)")
}

/// O app de verdade: a sessão no contexto e as rotas sob a guarda.
#[component]
fn App() -> Element {
    let _ = use_desktop_window_chrome();
    use_session_root(use_context::<SessionPorts>());
    rsx! {
        ThemeHead {}
        Router::<Route> {}
    }
}

/// A cena de carga (`--stress-scene`): o editor direto, sem sessão.
#[component]
fn StressApp() -> Element {
    let _ = use_desktop_window_chrome();
    rsx! {
        ThemeHead {}
        EditorScreen {}
    }
}

/// O tema e a fonte da interface pré-carregada.
#[component]
fn ThemeHead() -> Element {
    rsx! {
        document::Stylesheet { href: THEME_CSS }
        document::Link {
            rel: "preload",
            href: "{FONTS_DIR}/HankenGrotesk-Variable.woff2",
            r#as: "font",
            r#type: "font/woff2",
            crossorigin: "anonymous",
        }
    }
}
