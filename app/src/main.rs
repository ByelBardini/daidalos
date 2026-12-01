//! Binário do app desktop do Daidalos: monta a janela e abre a primeira tela.

use daidalos_app::i18n::Translator;
use daidalos_app::launch_options::{LaunchOptions, SceneMode};
use daidalos_app::routes::EditorScreen;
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
    dioxus::LaunchBuilder::desktop()
        .with_cfg(window_config())
        .with_context_provider(|| Box::new(pt_br_translator()))
        .with_context(scene)
        .launch(App);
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
        .with_min_inner_size(LogicalSize::new(1024.0, 640.0));
    let config = Config::new().with_window(window).with_menu(None);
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

#[component]
fn App() -> Element {
    rsx! {
        document::Stylesheet { href: THEME_CSS }
        document::Link {
            rel: "preload",
            href: "{FONTS_DIR}/HankenGrotesk-Variable.woff2",
            r#as: "font",
            r#type: "font/woff2",
            crossorigin: "anonymous",
        }
        EditorScreen {}
    }
}
