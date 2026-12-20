//! Binário do app desktop do Daidalos: monta a janela e as portas e abre a
//! biblioteca local.

// Sem janela de console atrás do app instalado.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use daidalos_app::editor::clipboard::Clipboard;
use daidalos_app::editor::export_options::ExportMemory;
use daidalos_app::i18n::Translator;
use daidalos_app::launch_options::{LaunchOptions, SceneMode};
use daidalos_app::mcp::{self, AssetStores, McpError, McpPorts};
use daidalos_app::routes::library::UpdateHost;
use daidalos_app::routes::{EditorScreen, LibraryBoot, LibraryPorts, MinimapShown, Route};
use daidalos_app::services::{
    AssetTagStore, ExplorerFileRevealer, FileRevealer, IdSource, InMemoryAssetTagStore,
    InMemoryKitStore, InMemoryObjectStore, InMemoryScatterSetStore, InMemoryTextureStore,
    InMemoryThumbnailStore, KitStore, LocalAssetTagStore, LocalExportSink, LocalKitStore,
    LocalLibraryOpener, LocalObjectStore, LocalScatterSetStore, LocalTextureStore,
    LocalThumbnailStore, NativeFilePicker, NativeFolderPicker, NativeSavePicker, ObjectStore,
    ScatterSetStore, SystemWallClock, TextureFilePicker, TextureStore, ThumbnailStore,
    UuidV7IdSource, app_update_source, data_base, migrate_data_folder, use_desktop_window_chrome,
};
use daidalos_app::state::{
    ExportDriver, ExportPorts, ExportStatus, KitPorts, LocalKitFolderOpener, ThreadExecutor,
    use_kit_contexts,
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
    let options = launch_options();
    if options.mcp {
        serve_mcp();
        return;
    }
    let scene = options.scene;
    let data_base_folder = move_old_data();
    let (textures, objects) = (texture_store(), object_store());
    let kits = kit_ports(Arc::clone(&textures), Arc::clone(&objects));
    let launcher = dioxus::LaunchBuilder::desktop()
        .with_cfg(window_config())
        .with_context_provider(|| Box::new(pt_br_translator()))
        .with_context(scene)
        .with_context(id_source())
        .with_context(kits)
        .with_context(scatter_set_store())
        .with_context(asset_tag_store())
        // As telas pedem as portas sem `Send`; é a mesma instância que vai à thread dos kits.
        .with_context_provider(move || {
            let store: Arc<dyn TextureStore> = textures.clone();
            Box::new(store)
        })
        .with_context_provider(|| Box::new(texture_picker()))
        .with_context_provider(move || {
            let store: Arc<dyn ObjectStore> = objects.clone();
            Box::new(store)
        });
    // A cena de carga não usa a biblioteca: abre o editor direto.
    match scene {
        SceneMode::Stress => launcher.launch(StressApp),
        SceneMode::Normal => {
            let thumbnails = thumbnail_store();
            launcher
                .with_context(library_ports(data_base_folder, Arc::clone(&thumbnails)))
                .with_context(thumbnails)
                .with_context_provider(|| Box::new(app_update_source()))
                .launch(App);
        }
    }
}

/// Leva os dados do `AppData` para a pasta nova e devolve a base dela. Se a
/// cópia falha, devolve `None`: a biblioteca não abre (em vez de abrir vazia) e
/// a cópia é tentada de novo na próxima vez.
fn move_old_data() -> Option<std::path::PathBuf> {
    let base = data_base()?;
    let Some(old) = dirs::data_dir() else {
        return Some(base);
    };
    match migrate_data_folder(&old, &base) {
        Ok(_) => Some(base),
        Err(error) => {
            tracing::error!(%error, "old data was not copied");
            None
        }
    }
}

/// `--mcp`: sem janela, atende o Claude por stdio. O stdout é só do protocolo,
/// então o log vai para o stderr.
fn serve_mcp() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => exit_mcp(&error),
    };
    let served = runtime.block_on(async { mcp::run(McpPorts::local(asset_stores()).await?).await });
    // A leitura do stdin fica presa numa thread; esperar por ela não deixaria o
    // processo sair quando o instalador pede.
    runtime.shutdown_background();
    if let Err(error) = served {
        exit_mcp::<McpError>(&error);
    }
}

fn exit_mcp<E: std::fmt::Display>(error: &E) -> ! {
    tracing::error!(%error, "MCP server stopped");
    std::process::exit(1);
}

fn asset_stores() -> AssetStores {
    AssetStores {
        textures: texture_store(),
        objects: object_store(),
        kits: kit_store(),
        tags: asset_tag_store(),
        scatter_sets: scatter_set_store(),
    }
}

/// Os ids novos de camada e forma do editor, nas duas cenas.
fn id_source() -> Arc<dyn IdSource> {
    Arc::new(UuidV7IdSource)
}

/// O cache das texturas enviadas, nas duas cenas. Sem pasta de dados o app
/// segue com um cache vazio: o pacote inicial não depende dele e as enviadas
/// aparecem na cor de reserva.
fn texture_store() -> Arc<dyn TextureStore + Send + Sync> {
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
fn object_store() -> Arc<dyn ObjectStore + Send + Sync> {
    match LocalObjectStore::in_data_dir() {
        Ok(store) => Arc::new(store),
        Err(error) => {
            tracing::warn!(%error, "object cache unavailable; imports last only this run");
            Arc::new(InMemoryObjectStore::default())
        }
    }
}

/// Os conjuntos da Dispersão, nas duas cenas. Sem pasta de dados eles duram só
/// esta execução.
fn scatter_set_store() -> Arc<dyn ScatterSetStore> {
    match LocalScatterSetStore::in_data_dir() {
        Ok(store) => Arc::new(store),
        Err(error) => {
            tracing::warn!(%error, "scatter sets unavailable; sets last only this run");
            Arc::new(InMemoryScatterSetStore::default())
        }
    }
}

/// As tags dos objetos, nas duas cenas. Sem pasta de dados elas duram só esta
/// execução.
fn asset_tag_store() -> Arc<dyn AssetTagStore> {
    match LocalAssetTagStore::in_data_dir() {
        Ok(store) => Arc::new(store),
        Err(error) => {
            tracing::warn!(%error, "asset tags unavailable; tags last only this run");
            Arc::new(InMemoryAssetTagStore::default())
        }
    }
}

/// O cache das miniaturas da biblioteca. Sem pasta de dados elas são refeitas
/// a cada execução.
fn thumbnail_store() -> Arc<dyn ThumbnailStore> {
    match LocalThumbnailStore::in_data_dir() {
        Ok(store) => Arc::new(store),
        Err(error) => {
            tracing::warn!(%error, "thumbnail cache unavailable; thumbnails last only this run");
            Arc::new(InMemoryThumbnailStore::default())
        }
    }
}

/// O índice dos kits. Sem pasta de dados os kits duram só esta execução, como
/// os objetos importados.
fn kit_store() -> Arc<dyn KitStore> {
    match LocalKitStore::in_data_dir() {
        Ok(store) => Arc::new(store),
        Err(error) => {
            tracing::warn!(%error, "kit index unavailable; kits last only this run");
            Arc::new(InMemoryKitStore::default())
        }
    }
}

/// O diálogo de pasta e o disco de verdade, cada importação numa thread.
fn kit_ports(
    textures: Arc<dyn TextureStore + Send + Sync>,
    objects: Arc<dyn ObjectStore + Send + Sync>,
) -> SharedKitPorts {
    SharedKitPorts {
        kits: kit_store(),
        textures,
        objects,
    }
}

/// A parte das portas dos kits que o `LaunchBuilder` pode levar ao contexto
/// (`Send + Sync`); o resto o `KitHost` monta.
#[derive(Clone)]
struct SharedKitPorts {
    kits: Arc<dyn KitStore>,
    textures: Arc<dyn TextureStore + Send + Sync>,
    objects: Arc<dyn ObjectStore + Send + Sync>,
}

impl SharedKitPorts {
    fn ports(self) -> KitPorts {
        KitPorts {
            picker: Arc::new(NativeFolderPicker),
            folders: Arc::new(LocalKitFolderOpener),
            kits: self.kits,
            objects: self.objects,
            textures: self.textures,
            executor: Arc::new(ThreadExecutor),
        }
    }
}

/// O diálogo "Importar textura…", nas duas cenas.
fn texture_picker() -> Arc<dyn TextureFilePicker> {
    Arc::new(NativeFilePicker)
}

/// A biblioteca local (que abre já com a tela de pé) e o relógio.
fn library_ports(
    base: Option<std::path::PathBuf>,
    thumbnails: Arc<dyn ThumbnailStore>,
) -> LibraryPorts {
    let clock = Arc::new(SystemWallClock);
    let opener = LocalLibraryOpener::under(base, id_source(), clock.clone(), thumbnails);
    LibraryPorts {
        opener: Arc::new(opener),
        clock,
    }
}

/// `--stress-scene` abre a cena de carga (spec §9) e `--mcp` sobe o servidor;
/// argumento desconhecido encerra antes da janela, citando o argumento e a lista aceita.
#[expect(
    clippy::print_stderr,
    reason = "saída de CLI antes da janela; o logger do Dioxus ainda não existe"
)]
fn launch_options() -> LaunchOptions {
    match LaunchOptions::parse(std::env::args()) {
        Ok(options) => options,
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

/// O app de verdade: as rotas depois que a biblioteca abre, com a atualização
/// acima delas.
#[component]
fn App() -> Element {
    let _ = use_desktop_window_chrome();
    // Na raiz: o copiado sobrevive à troca de mapa.
    use_context_provider(|| Signal::new(Clipboard::default()));
    use_minimap_choice();
    rsx! {
        ThemeHead {}
        UpdateHost {
            ExportHost {
                KitHost {
                    LibraryBoot { Router::<Route> {} }
                }
            }
        }
    }
}

/// A exportação em imagem, acima das rotas: o trabalho segue quando a tela
/// troca. Põe no contexto o `Signal<ExportStatus>` da faixa, o
/// `Signal<ExportMemory>` das escolhas, o `ExportDriver` e o `FileRevealer`.
#[component]
fn ExportHost(children: Element) -> Element {
    let textures = use_context::<Arc<dyn TextureStore>>();
    let objects = use_context::<Arc<dyn ObjectStore>>();
    let status = use_context_provider(|| Signal::new(ExportStatus::default()));
    let memory = use_context_provider(|| Signal::new(ExportMemory::default()));
    use_context_provider::<Arc<dyn FileRevealer>>(|| Arc::new(ExplorerFileRevealer));
    let driver =
        use_context_provider(|| ExportDriver::new(export_ports(textures, objects), status, memory));
    use_hook(move || {
        spawn(async move { driver.run().await });
    });
    children
}

/// O "Salvar como" e o disco de verdade, cada exportação numa thread.
fn export_ports(textures: Arc<dyn TextureStore>, objects: Arc<dyn ObjectStore>) -> ExportPorts {
    ExportPorts {
        picker: Arc::new(NativeSavePicker),
        sink: Arc::new(LocalExportSink),
        textures,
        objects,
        executor: Arc::new(ThreadExecutor),
    }
}

/// Os kits de assets, acima das rotas: a importação segue quando a tela troca.
/// O que vai ao contexto está em [`use_kit_contexts`].
#[component]
fn KitHost(children: Element) -> Element {
    let shared = use_context::<SharedKitPorts>();
    use_kit_contexts(move || shared.ports());
    children
}

/// O minimapa nasce ligado e a escolha vale até fechar o app.
fn use_minimap_choice() {
    use_context_provider(|| MinimapShown(Signal::new(true)));
}

/// A cena de carga (`--stress-scene`): o editor direto, sem biblioteca.
#[component]
fn StressApp() -> Element {
    let _ = use_desktop_window_chrome();
    use_minimap_choice();
    rsx! {
        ThemeHead {}
        ExportHost {
            KitHost { EditorScreen {} }
        }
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
