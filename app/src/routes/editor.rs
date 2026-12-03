//! A tela do editor: a grade da moldura (52 px | viewport | 272 px e
//! 48 px / 1fr / 32 px), a ferramenta ativa, os atalhos de teclado e a vista
//! do viewport (câmera, pan e zoom) e, com `--stress-scene`, a cena de carga
//! com o medidor de fps.

mod open_map;

use std::rc::Rc;

use daidalos_core::document::{Color, GridSettings, MAP_BACKGROUND_DEFAULT, MapDocument};
use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldPoint};
use dioxus::prelude::*;

use crate::editor::camera::{Camera, ScreenPoint, ViewportSize};
use crate::editor::fps_meter::{FrameMeter, FrameRateReadout, collect_frame_times};
use crate::editor::frame::{SidePanels, StatusBar, TitleBar, TitleBarAccount, TitleCrumb, ToolBar};
use crate::editor::pan_gesture::{PanGesture, is_pan_key, wheel_zoom_factor};
use crate::editor::stress_scene::{STRESS_SCENE_SEED, StressScene};
use crate::editor::tool::EditorTool;
use crate::editor::viewport::{
    Viewport, cell_under, screen_point_from, viewport_size_from, wheel_pixels,
};
use crate::i18n::use_translator;
use crate::launch_options::SceneMode;
use crate::state::{SessionDriver, SessionPhase};

pub use self::open_map::EditorRoute;

/// O que o viewport e o painel Grid desenham: o fundo e o grid do documento;
/// sem documento (a cena de carga), os padrões do core.
#[derive(Clone, Copy, PartialEq)]
struct MapLook {
    grid: GridSettings,
    background: Color,
}

impl MapLook {
    fn of(document: Option<&MapDocument>) -> Self {
        match document {
            Some(document) => Self {
                grid: document.grid(),
                background: document.background(),
            },
            None => Self {
                grid: GridSettings::default(),
                background: MAP_BACKGROUND_DEFAULT,
            },
        }
    }
}

/// O estado da vista do viewport. Os sinais são `Copy`: os handlers levam a
/// struct inteira.
#[derive(Clone, Copy, PartialEq)]
struct ViewState {
    camera: Signal<Camera>,
    size: Signal<ViewportSize>,
    pan: Signal<PanGesture>,
    cursor: Signal<Option<CellCoord>>,
}

impl ViewState {
    fn use_new(mode: SceneMode) -> Self {
        Self {
            camera: use_signal(move || start_camera(mode)),
            size: use_signal(empty_viewport),
            pan: use_signal(PanGesture::default),
            cursor: use_signal(|| None),
        }
    }

    /// O cursor foi a `at`: arrasta a vista, se há arraste, e anota a célula.
    fn track_cursor(mut self, at: ScreenPoint) {
        let moved = self.pan.write().move_to(at);
        match moved {
            Ok(Some(delta)) => warn_on_error(self.camera.write().pan_by(delta)),
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "pan delta out of range"),
        }
        self.cursor.set(cell_under((self.camera)(), at).ok());
    }

    fn zoom_wheel(mut self, at: ScreenPoint, delta_y: f32) {
        let factor = wheel_zoom_factor(delta_y);
        warn_on_error(self.camera.write().zoom_at(at, factor));
        self.cursor.set(cell_under((self.camera)(), at).ok());
    }

    fn resize(mut self, width: f64, height: f64) {
        match viewport_size_from(width, height) {
            Ok(size) => self.size.set(size),
            Err(error) => tracing::warn!(%error, "viewport size refused"),
        }
    }

    /// Classe do viewport: a mão aberta com o espaço, fechada no arraste.
    fn viewport_class(self) -> &'static str {
        let pan = (self.pan)();
        if pan.is_dragging() {
            return "editor-viewport editor-viewport--panning";
        }
        if pan.is_space_held() {
            return "editor-viewport editor-viewport--pan-ready";
        }
        "editor-viewport"
    }
}

/// A câmera ao abrir: a origem no canto a 100 %; na cena de carga, 25 %
/// com uma célula de margem (a tela `#moldura-carga`).
fn start_camera(mode: SceneMode) -> Camera {
    let (corner, zoom) = match mode {
        SceneMode::Normal => (0.0, PixelsPerCell::DEFAULT.get()),
        SceneMode::Stress => (-1.0, STRESS_START_ZOOM),
    };
    #[expect(clippy::expect_used, reason = "literais finitos e na faixa de zoom")]
    let camera = Camera::new(
        WorldPoint::new(corner, corner).expect("literal corner is finite"),
        PixelsPerCell::new(zoom).expect("literal zoom is in 10..=400"),
    );
    camera
}

/// 25 % de 70 px por célula.
const STRESS_START_ZOOM: f32 = 17.5;

/// A cena de carga e o medidor de fps; fora dela, nada roda.
#[derive(Clone, PartialEq)]
struct StressState {
    scene: Option<Rc<StressScene>>,
    meter: Signal<FrameMeter>,
}

impl StressState {
    fn use_new(mode: SceneMode) -> Self {
        let meter = use_signal(FrameMeter::default);
        use_future(move || async move {
            if mode == SceneMode::Stress {
                collect_frame_times(meter).await;
            }
        });
        let scene = use_hook(|| stress_scene_for(mode));
        Self { scene, meter }
    }

    fn readout(&self) -> FrameRateReadout {
        match self.scene {
            Some(_) => self.meter.read().readout(),
            None => FrameRateReadout::Off,
        }
    }
}

fn stress_scene_for(mode: SceneMode) -> Option<Rc<StressScene>> {
    (mode == SceneMode::Stress).then(|| Rc::new(StressScene::generate(STRESS_SCENE_SEED)))
}

/// O modo de cena que o `main.rs` pôs no contexto; sem ele, a cena normal.
fn use_scene_mode() -> SceneMode {
    use_hook(|| try_consume_context::<SceneMode>().unwrap_or_default())
}

/// A conta da barra de título, quando a guarda da sessão está no contexto e a
/// sessão está aberta; sem ela (a cena de carga, o mockup), nenhuma.
fn use_title_bar_account() -> Option<TitleBarAccount> {
    let phase = try_use_context::<Signal<SessionPhase>>();
    let driver = try_use_context::<SessionDriver>();
    let on_sign_out = use_callback(move |()| {
        let Some(driver) = driver.clone() else { return };
        spawn(async move { driver.sign_out().await });
    });
    let SessionPhase::SignedIn { user, .. } = phase?() else {
        return None;
    };
    Some(TitleBarAccount {
        username: user.username,
        on_sign_out,
    })
}

fn empty_viewport() -> ViewportSize {
    #[expect(clippy::expect_used, reason = "0 x 0 é um viewport válido")]
    let size = ViewportSize::new(0.0, 0.0).expect("0x0 is a valid viewport");
    size
}

fn warn_on_error<E: std::fmt::Display>(result: Result<(), E>) {
    if let Err(error) = result {
        tracing::warn!(%error, "camera kept as it was");
    }
}

/// O ponto do evento no viewport. O SVG não recebe ponteiro (`theme.css`),
/// então as coordenadas do elemento são sempre as do `main`.
fn pointer_at(event: &impl InteractionElementOffset) -> Option<ScreenPoint> {
    let point = event.element_coordinates();
    screen_point_from(point.x, point.y)
        .inspect_err(|error| tracing::warn!(%error, "pointer outside the screen"))
        .ok()
}

/// A moldura do editor. Com `document`, o viewport e o painel Grid usam o fundo
/// e o grid dele; `path` vai para a barra de título; `overlay` toma o lugar do
/// mapa no viewport (abrindo, não encontrado, erro). Sem nada disso, a moldura
/// sem documento da cena de carga. Clique escolhe a ferramenta; a tecla do
/// atalho também, e deixa o tooltip dela aberto até o próximo clique ou tecla.
/// O viewport arrasta com o botão do meio ou espaço + esquerdo e aproxima na
/// roda, mantendo o ponto sob o cursor. Com [`SceneMode::Stress`] no contexto
/// (a flag `--stress-scene`), desenha a cena de carga a 25 % e mostra o fps
/// no rodapé.
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::routes::EditorScreen;
/// use dioxus::prelude::*;
///
/// let mut dom = VirtualDom::new(|| rsx! { EditorScreen {} });
/// dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// dom.rebuild_in_place();
/// assert!(dioxus_ssr::render(&dom).contains("class=\"editor-frame\""));
/// ```
#[component]
pub fn EditorScreen(
    #[props(default)] path: Vec<TitleCrumb>,
    #[props(default)] document: Option<MapDocument>,
    #[props(default)] overlay: Option<Element>,
) -> Element {
    let look = MapLook::of(document.as_ref());
    let mut active = use_signal(EditorTool::default);
    let mut tip_shown = use_signal(|| false);
    let mode = use_scene_mode();
    let view = ViewState::use_new(mode);
    let stress = StressState::use_new(mode);
    let account = use_title_bar_account();
    rsx! {
        div {
            class: "editor-frame",
            // Sem foco nada recebe o keydown: a moldura pega o foco ao montar e
            // em qualquer clique dentro dela (tabindex -1 fica fora do Tab).
            tabindex: "-1",
            onmounted: |event| async move {
                if let Err(error) = event.set_focus(true).await {
                    tracing::warn!(?error, "editor frame did not take the focus");
                }
            },
            onkeydown: move |event| {
                if is_pan_key(&event.key()) {
                    // O espaço não pode apertar o botão de ferramenta em foco.
                    event.prevent_default();
                    let mut pan = view.pan;
                    pan.write().press_space();
                    return;
                }
                let picked = EditorTool::from_key_press(&event.key(), event.modifiers());
                // Outra tecla (Tab, Esc) fecha o tooltip aberto pelo atalho.
                tip_shown.set(picked.is_some());
                if let Some(tool) = picked {
                    active.set(tool);
                }
            },
            onkeyup: move |event| {
                if is_pan_key(&event.key()) {
                    let mut pan = view.pan;
                    pan.write().release_space();
                }
            },
            TitleBar { account, path }
            ToolBar {
                active: active(),
                show_tip: tip_shown(),
                on_select: move |tool| {
                    active.set(tool);
                    tip_shown.set(false);
                },
            }
            ViewportPane { view, scene: stress.scene.clone(), look, overlay }
            SidePanels { grid: look.grid }
            StatusBar {
                tool: active(),
                cursor: (view.cursor)(),
                zoom_percent: (view.camera)().zoom_percent(),
                frame_rate: stress.readout(),
            }
        }
    }
}

/// O `main` do viewport com os eventos de pan, zoom e cursor; com `overlay`,
/// o estado da leitura no lugar do mapa.
#[component]
fn ViewportPane(
    view: ViewState,
    scene: Option<Rc<StressScene>>,
    look: MapLook,
    overlay: Option<Element>,
) -> Element {
    let translator = use_translator();
    let mut pan = view.pan;
    let mut cursor = view.cursor;
    rsx! {
        main {
            class: view.viewport_class(),
            aria_label: translator.tr("editor-viewport"),
            onresize: move |event| {
                if let Ok(content) = event.get_content_box_size() {
                    view.resize(content.width, content.height);
                }
            },
            onmousedown: move |event| {
                let (Some(button), Some(at)) = (event.trigger_button(), pointer_at(&**event)) else {
                    return;
                };
                if pan.write().press_button(button, at) {
                    // O botão do meio abriria a rolagem automática do webview.
                    event.prevent_default();
                }
            },
            onmousemove: move |event| {
                if let Some(at) = pointer_at(&**event) {
                    view.track_cursor(at);
                }
            },
            onmouseup: move |event| {
                if let Some(button) = event.trigger_button() {
                    pan.write().release_button(button);
                }
            },
            onmouseleave: move |_| {
                pan.write().cancel_drag();
                cursor.set(None);
            },
            onwheel: move |event| {
                if let Some(at) = pointer_at(&**event) {
                    view.zoom_wheel(at, wheel_pixels(event.delta()));
                }
            },
            if let Some(overlay) = overlay {
                div { class: "editor-state", {overlay} }
            } else {
                Viewport {
                    camera: (view.camera)(),
                    size: (view.size)(),
                    grid: look.grid,
                    background: look.background,
                    scene,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    fn render_screen() -> String {
        render_screen_in(None)
    }

    fn render_screen_in(mode: Option<SceneMode>) -> String {
        let mut dom = VirtualDom::new(|| rsx! { EditorScreen {} });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        if let Some(mode) = mode {
            dom.provide_root_context(mode);
        }
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn opens_with_select_active_and_its_hint() {
        let html = render_screen();
        assert!(
            html.contains("aria-label=\"Selecionar (V)\" aria-pressed=\"true\""),
            "{html}"
        );
        assert!(
            html.contains("Clique para selecionar; arraste para selecionar em caixa"),
            "{html}"
        );
        assert!(!html.contains("tool-tip--shown"), "{html}");
    }

    #[test]
    fn frame_parts_come_in_grid_order() {
        let html = render_screen();
        let positions: Vec<Option<usize>> = [
            "class=\"title-bar\"",
            "class=\"tool-bar\"",
            "class=\"editor-viewport\"",
            "class=\"side-panels\"",
            "class=\"status-bar\"",
        ]
        .iter()
        .map(|part| html.find(part))
        .collect();
        assert!(
            positions.iter().all(Option::is_some),
            "{positions:?}: {html}"
        );
        assert!(positions.is_sorted(), "{positions:?}: {html}");
    }

    #[test]
    fn viewport_is_named_for_screen_readers() {
        let html = render_screen();
        assert!(
            html.contains("class=\"editor-viewport\" aria-label=\"Viewport do mapa\""),
            "{html}"
        );
    }

    #[test]
    fn viewport_holds_the_map_svg() {
        let html = render_screen();
        let viewport = html.find("class=\"editor-viewport\"").expect("viewport");
        let svg = html.find("class=\"viewport-canvas\"").expect("map svg");
        let panels = html.find("class=\"side-panels\"").expect("panels");
        assert!(viewport < svg && svg < panels, "{html}");
    }

    #[test]
    fn opens_at_100_percent_with_no_cell_under_the_cursor() {
        let html = render_screen();
        assert!(html.contains("<span>100 %</span>"), "{html}");
        assert!(
            html.contains("<span class=\"status-bar__cell\"></span>"),
            "{html}"
        );
    }

    #[test]
    fn start_camera_is_at_the_origin_and_100_percent() {
        let camera = start_camera(SceneMode::Normal);
        assert_eq!(camera.origin(), WorldPoint::new(0.0, 0.0).expect("finite"));
        assert!((camera.zoom_percent() - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn stress_camera_opens_at_25_percent_one_cell_in() {
        let camera = start_camera(SceneMode::Stress);
        assert_eq!(
            camera.origin(),
            WorldPoint::new(-1.0, -1.0).expect("finite")
        );
        assert!((camera.zoom_percent() - 25.0).abs() < 1e-4);
    }

    #[test]
    fn stress_mode_draws_the_scene_and_waits_for_frames() {
        let html = render_screen_in(Some(SceneMode::Stress));
        assert!(html.contains("class=\"stress-scene\""), "{html}");
        assert!(html.contains("<span>25 %</span>"), "{html}");
        assert!(html.contains("status-bar__fps\">— fps"), "{html}");
    }

    #[test]
    fn normal_mode_has_no_scene_and_no_fps() {
        for html in [render_screen(), render_screen_in(Some(SceneMode::Normal))] {
            assert!(!html.contains("stress-scene"), "{html}");
            assert!(!html.contains("fps"), "{html}");
        }
    }
}
