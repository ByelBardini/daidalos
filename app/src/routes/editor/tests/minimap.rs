//! O minimapa na moldura: M e o rodapé, o clique que centra a vista e o
//! desenho em segundo plano.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use daidalos_core::document::AreaFill;
use dioxus::core::{ElementId, ScopeId};
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, drag, pointer, watched_frame, watched_frame_with};
use super::map_editing::press;
use crate::routes::MinimapShown;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};
use crate::services::{InMemoryObjectStore, InMemoryTextureStore, ObjectStore, TextureStore};
use crate::state::ExportExecutor;

const MINIMAP: &str = "class=\"minimap\"";
const PRESSED: &str = "class=\"status-bar__minimap\" type=\"button\" aria-pressed=\"true\"";
const RELEASED: &str = "class=\"status-bar__minimap\" type=\"button\" aria-pressed=\"false\"";

/// Roda o desenho na hora e conta quantos foram pedidos.
#[derive(Default)]
struct CountingExecutor(AtomicUsize);

impl CountingExecutor {
    fn started(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl ExportExecutor for CountingExecutor {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        self.0.fetch_add(1, Ordering::SeqCst);
        job();
    }
}

struct Frame {
    dom: VirtualDom,
    listeners: Listeners,
    snapshot: Snapshot,
}

impl Frame {
    fn new() -> Self {
        Self::over(watched_frame())
    }

    fn over((dom, listeners, snapshot): (VirtualDom, Listeners, Snapshot)) -> Self {
        Self {
            dom,
            listeners,
            snapshot,
        }
    }

    /// Com as portas do desenho e a escolha da sessão em `shown`.
    fn drawing(shown: bool) -> (Self, Arc<CountingExecutor>) {
        let executor = Arc::new(CountingExecutor::default());
        let ports = executor.clone();
        let frame = Self::over(watched_frame_with(move |dom| {
            let textures: Arc<dyn TextureStore> = Arc::new(InMemoryTextureStore::default());
            let objects: Arc<dyn ObjectStore> = Arc::new(InMemoryObjectStore::default());
            let executor: Arc<dyn ExportExecutor> = ports;
            dom.provide_root_context(textures);
            dom.provide_root_context(objects);
            dom.provide_root_context(executor);
            provide_shown(dom, shown);
        }));
        (frame, executor)
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) -> Listeners {
        let frame = self.listeners.of("keydown")[0];
        press(&mut self.dom, frame, key, modifiers)
    }

    fn viewport(&self) -> ElementId {
        self.listeners.with_attr("aria-label", "Viewport do mapa")
    }

    /// De (1, 1) a (9, 7) no mundo, com o Retângulo.
    fn draw_room(&mut self) {
        self.key("r", Modifiers::empty());
        let viewport = self.viewport();
        drag(
            &mut self.dom,
            viewport,
            Hand::LEFT,
            [(70.0, 70.0), (630.0, 490.0)],
        );
    }

    fn shapes(&self) -> Vec<AreaFill> {
        self.snapshot.shapes()
    }

    /// Deixa as tarefas e os prazos correrem (relógio pausado do tokio).
    async fn settle(&mut self) {
        self.run_until_idle(Duration::from_secs(5)).await;
    }

    /// Roda até passar `idle` sem trabalho: os prazos maiores ficam pendentes.
    async fn run_until_idle(&mut self, idle: Duration) {
        while tokio::time::timeout(idle, self.dom.wait_for_work())
            .await
            .is_ok()
        {
            self.dom.render_immediate_to_vec();
        }
    }
}

fn provide_shown(dom: &mut VirtualDom, shown: bool) -> Signal<bool> {
    let signal = dom.in_scope(ScopeId::ROOT, || Signal::new(shown));
    dom.provide_root_context(MinimapShown(signal));
    signal
}

/// O pedaço do HTML com o retângulo da vista.
fn view_rect(html: &str) -> String {
    let start = html.find("class=\"minimap__view\"").expect("view rect");
    let rect = html[start..].split('>').next();
    rect.expect("a closed tag").to_owned()
}

#[test]
fn starts_shown_with_the_footer_button_pressed() {
    let html = Frame::new().html();
    assert!(html.contains(MINIMAP), "{html}");
    assert!(html.contains(PRESSED), "{html}");
}

#[test]
fn m_hides_and_shows_the_minimap() {
    let mut frame = Frame::new();
    frame.key("m", Modifiers::empty());
    let hidden = frame.html();
    assert!(!hidden.contains(MINIMAP), "{hidden}");
    assert!(hidden.contains(RELEASED), "{hidden}");
    frame.key("M", Modifiers::SHIFT);
    let shown = frame.html();
    assert!(shown.contains(MINIMAP), "{shown}");
}

#[test]
fn footer_button_hides_and_shows_the_minimap() {
    let mut frame = Frame::new();
    let button = frame.listeners.with_attr("title", "Minimapa (M)");
    mouse(&frame.dom, "click", button);
    rerender(&mut frame.dom);
    assert!(!frame.html().contains(MINIMAP));
    mouse(&frame.dom, "click", button);
    rerender(&mut frame.dom);
    assert!(frame.html().contains(MINIMAP));
}

#[test]
fn m_with_control_alt_or_meta_keeps_the_minimap() {
    let mut frame = Frame::new();
    for modifiers in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::META] {
        frame.key("m", modifiers);
        assert!(frame.html().contains(MINIMAP), "{modifiers:?}");
    }
}

#[test]
fn choice_of_the_session_holds_in_the_next_map() {
    let mut session = None;
    let mut frame = Frame::over(watched_frame_with(|dom| {
        session = Some(provide_shown(dom, false));
    }));
    let session = session.expect("provided before mount");
    let html = frame.html();
    assert!(!html.contains(MINIMAP), "{html}");
    frame.key("m", Modifiers::empty());
    assert!(frame.dom.in_scope(ScopeId::ROOT, || *session.peek()));
}

#[test]
fn pressing_the_minimap_moves_the_view_and_draws_nothing() {
    let mut frame = Frame::new();
    frame.draw_room();
    let before = view_rect(&frame.html());
    let map = frame.listeners.with_attr(
        "aria-label",
        "Minimapa: clique ou arraste para mover a vista",
    );
    pointer(
        &mut frame.dom,
        map,
        Hand::LEFT,
        ("mousedown", (200.0, 150.0)),
    );
    let after = view_rect(&frame.html());
    // Se o aperto chegasse ao viewport, o Retângulo fecharia uma segunda forma.
    let viewport = frame.viewport();
    for name in ["mousemove", "mouseup"] {
        pointer(&mut frame.dom, viewport, Hand::LEFT, (name, (400.0, 300.0)));
    }
    assert_ne!(before, after);
    assert_eq!(frame.shapes().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn open_map_is_drawn_and_drawn_again_after_an_edit() {
    let (mut frame, executor) = Frame::drawing(true);
    frame.settle().await;
    assert_eq!(executor.started(), 1);
    frame.draw_room();
    frame.settle().await;
    assert_eq!(executor.started(), 2);
    let html = frame.html();
    assert!(
        html.contains("<image href=\"data:image/png;base64,"),
        "{html}"
    );
}

#[tokio::test(start_paused = true)]
async fn hidden_minimap_asks_for_no_drawing_until_shown() {
    let (mut frame, executor) = Frame::drawing(false);
    frame.draw_room();
    frame.settle().await;
    assert_eq!(executor.started(), 0);
    frame.key("m", Modifiers::empty());
    frame.settle().await;
    assert_eq!(executor.started(), 1);
}

#[tokio::test(start_paused = true)]
async fn hiding_stops_the_drawing_already_waiting() {
    let (mut frame, executor) = Frame::drawing(true);
    frame.settle().await;
    frame.draw_room();
    // A edição chega ao desenho, mas o prazo de 1 s ainda não venceu.
    frame.run_until_idle(Duration::from_millis(100)).await;
    frame.key("m", Modifiers::empty());
    frame.settle().await;
    assert_eq!(executor.started(), 1);
}
