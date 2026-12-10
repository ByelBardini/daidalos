//! Pincel, Célula e Borracha na moldura: o arraste vira um passo de undo na
//! camada de Chão, com prévia, desistência e as teclas `[` e `]`.

use std::cell::Cell;
use std::rc::Rc;

use daidalos_core::document::{AreaFill, Color, DocumentName, FloorGeometry, MapDocument, Paint};
use daidalos_core::geometry::CellCoord;
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use super::super::EditorFrame;
use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::{press, settle};
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};

/// A moldura com a ferramenta do atalho `key` escolhida; sem arrastar a vista,
/// 70 px são uma célula a partir da origem.
struct Painter {
    dom: VirtualDom,
    viewport: ElementId,
    frame: ElementId,
    snapshot: Snapshot,
    bar: Listeners,
    layers: Listeners,
}

impl Painter {
    fn with(key: &str) -> Self {
        let (mut dom, layers, snapshot) = watched_frame();
        let viewport = layers.with_attr("aria-label", "Viewport do mapa");
        let frame = layers.of("keydown")[0];
        let bar = press(&mut dom, frame, key, Modifiers::empty());
        Self {
            dom,
            viewport,
            frame,
            snapshot,
            bar,
            layers,
        }
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) -> Listeners {
        press(&mut self.dom, self.frame, key, modifiers)
    }

    fn mouse(&mut self, name: &str, at: (f64, f64)) {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, at));
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        drag(&mut self.dom, self.viewport, Hand::LEFT, [from, to]);
    }

    /// Digita `value` no número da barra `label` e confirma com Enter.
    fn type_number(&mut self, label: &str, value: &str) {
        let field = self.bar.with_attr("aria-label", &format!("{label}: valor"));
        type_text(&self.dom, field, value);
        press(&mut self.dom, field, "Enter", Modifiers::empty());
    }

    fn shapes(&self) -> Vec<AreaFill> {
        self.snapshot.shapes()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

fn brush_of(item: &AreaFill) -> (f32, f32) {
    let path = match item.geometry() {
        FloorGeometry::Brush(path) => Some(path),
        FloorGeometry::Shape(_) | FloorGeometry::Cells(_) => None,
    };
    let path = path.expect("a brush item");
    (path.width().get(), path.softness().get())
}

fn cells_of(item: &AreaFill) -> Vec<CellCoord> {
    let set = match item.geometry() {
        FloorGeometry::Cells(set) => Some(set),
        FloorGeometry::Shape(_) | FloorGeometry::Brush(_) => None,
    };
    set.expect("a cell item").cells().to_vec()
}

fn nothing() -> Vec<AreaFill> {
    Vec::new()
}

const INK: &str = "stroke=\"#8a8273\"";

#[test]
fn brush_drag_adds_one_stroke_with_the_paint_width_and_softness_of_the_bar() {
    let mut painter = Painter::with("b");
    let swatch = painter.bar.with_attr("aria-label", "Cor da tinta: #8a8273");
    painter.type_number("Largura", "1");
    painter.type_number("Desfoque", "60");
    mouse(&painter.dom, "click", swatch);
    let popover = rerender(&mut painter.dom);
    let hex = popover.with_attr("aria-label", "Cor em hexadecimal");
    type_text(&painter.dom, hex, "#4f6f7a");
    painter.dom.render_immediate_to_vec();

    painter.drag((70.0, 70.0), (280.0, 140.0));
    let shapes = painter.shapes();
    assert_eq!(shapes.len(), 1, "{shapes:?}");
    assert_eq!(brush_of(&shapes[0]), (1.0, 0.6));
    assert_eq!(
        shapes[0].fill(),
        Some(&Paint::Solid(Color::rgb(0x4f, 0x6f, 0x7a)))
    );
    let bounds = shapes[0].bounds();
    assert_eq!(
        (bounds.min(), bounds.max()),
        (point(0.5, 0.5), point(4.5, 2.5))
    );

    painter.key("z", Modifiers::CONTROL);
    assert_eq!(painter.shapes(), nothing());
}

#[test]
fn cell_drag_adds_one_item_with_every_cell_on_the_way() {
    let mut painter = Painter::with("c");
    painter.drag((35.0, 35.0), (175.0, 35.0));
    let shapes = painter.shapes();
    assert_eq!(shapes.len(), 1, "{shapes:?}");
    let row = [0, 1, 2].map(|x| CellCoord::new(x, 0));
    assert_eq!(cells_of(&shapes[0]), row);
    painter.key("z", Modifiers::CONTROL);
    assert_eq!(painter.shapes(), nothing());
}

#[test]
fn piece_eraser_cuts_what_it_passes_over_and_one_ctrl_z_gives_it_back() {
    let mut painter = Painter::with("b");
    painter.drag((0.0, 70.0), (280.0, 70.0));
    let before = painter.shapes();
    painter.key("e", Modifiers::empty());
    painter.drag((140.0, 0.0), (140.0, 140.0));
    let erased = painter.shapes();
    assert_eq!(erased.len(), 1, "{erased:?}");
    assert_eq!(erased[0].erasures().len(), 1, "{erased:?}");
    painter.key("z", Modifiers::CONTROL);
    assert_eq!(painter.shapes(), before);
}

#[test]
fn item_eraser_hides_the_item_while_held_and_removes_it_on_release() {
    let mut painter = Painter::with("b");
    painter.drag((0.0, 0.0), (140.0, 0.0));
    let before = painter.shapes();
    let bar = painter.key("e", Modifiers::empty());
    mouse(
        &painter.dom,
        "click",
        bar.with_attr("data-option", "eraser-item"),
    );
    rerender(&mut painter.dom);
    assert!(painter.html().contains(INK));

    painter.mouse("mousedown", (70.0, 0.0));
    assert_eq!(painter.shapes(), before);
    let held = painter.html();
    assert!(!held.contains(INK), "{held}");
    painter.mouse("mouseup", (70.0, 0.0));
    assert_eq!(painter.shapes(), nothing());
    painter.key("z", Modifiers::CONTROL);
    assert_eq!(painter.shapes(), before);
}

#[test]
fn the_stroke_and_the_cursor_show_while_dragging_and_the_cursor_goes_with_the_mouse() {
    let mut painter = Painter::with("b");
    painter.mouse("mousedown", (0.0, 0.0));
    painter.mouse("mousemove", (140.0, 0.0));
    let held = painter.html();
    assert!(held.contains(INK), "{held}");
    assert!(held.contains("draft-brush"), "{held}");
    assert_eq!(painter.shapes(), nothing());

    painter.mouse("mouseup", (140.0, 0.0));
    painter.mouse("mouseleave", (140.0, 0.0));
    let left = painter.html();
    assert!(!left.contains("draft-brush"), "{left}");
}

#[test]
fn escape_in_the_middle_of_a_stroke_records_nothing() {
    let mut painter = Painter::with("b");
    painter.mouse("mousedown", (0.0, 0.0));
    painter.mouse("mousemove", (140.0, 0.0));
    painter.key("Escape", Modifiers::empty());
    let html = painter.html();
    assert!(!html.contains(INK), "{html}");
    painter.mouse("mouseup", (140.0, 0.0));
    assert_eq!(painter.shapes(), nothing());
}

#[test]
fn ctrl_z_in_the_middle_of_a_stroke_gives_up_only_that_stroke() {
    let mut painter = Painter::with("b");
    painter.drag((0.0, 0.0), (140.0, 0.0));
    painter.mouse("mousedown", (0.0, 140.0));
    painter.key("z", Modifiers::CONTROL);
    painter.mouse("mouseup", (0.0, 140.0));
    assert_eq!(painter.shapes().len(), 1);
}

#[test]
fn leaving_the_viewport_records_the_stroke_once() {
    let mut painter = Painter::with("b");
    painter.mouse("mousedown", (0.0, 0.0));
    painter.mouse("mousemove", (140.0, 0.0));
    painter.mouse("mouseleave", (140.0, 0.0));
    assert_eq!(painter.shapes().len(), 1);
    painter.mouse("mouseup", (140.0, 0.0));
    assert_eq!(painter.shapes().len(), 1);
}

#[test]
fn space_right_and_middle_drags_move_the_view_without_painting() {
    let mut painter = Painter::with("b");
    pan_one_cell(&mut painter.dom, painter.viewport);
    let middle = Hand {
        button: MouseButton::Auxiliary,
        modifiers: Modifiers::empty(),
    };
    drag(
        &mut painter.dom,
        painter.viewport,
        middle,
        [(0.0, 0.0), (70.0, 0.0)],
    );
    painter.key(" ", Modifiers::empty());
    painter.drag((70.0, 70.0), (280.0, 70.0));
    assert_eq!(painter.shapes(), nothing());
}

#[test]
fn locked_layer_paints_nothing() {
    for key in ["b", "c"] {
        let mut painter = Painter::with(key);
        let lock = painter.layers.with_attr("aria-label", "Travar “Chão”");
        mouse(&painter.dom, "click", lock);
        painter.dom.render_immediate_to_vec();
        painter.drag((0.0, 0.0), (140.0, 0.0));
        assert_eq!(painter.shapes(), nothing(), "{key}");
        let html = painter.html();
        assert!(!html.contains("draft-brush"), "{html}");
    }
}

#[tokio::test]
async fn switching_the_tool_in_the_middle_of_a_stroke_gives_it_up() {
    let mut painter = Painter::with("b");
    settle(&mut painter.dom).await;
    painter.mouse("mousedown", (0.0, 0.0));
    painter.mouse("mousemove", (140.0, 0.0));
    painter.key("v", Modifiers::empty());
    settle(&mut painter.dom).await;
    painter.mouse("mouseup", (140.0, 0.0));
    painter.key("b", Modifiers::empty());
    settle(&mut painter.dom).await;
    assert_eq!(painter.shapes(), nothing());
    let html = painter.html();
    assert!(!html.contains(INK), "{html}");
}

#[test]
fn brackets_change_the_size_of_the_active_tool() {
    let mut painter = Painter::with("b");
    painter.key("]", Modifiers::empty());
    painter.key("]", Modifiers::CONTROL);
    click(&mut painter.dom, painter.viewport, (0.0, 0.0));
    assert_eq!(brush_of(&painter.shapes()[0]), (2.5, 0.0));

    painter.key("c", Modifiers::empty());
    painter.key("]", Modifiers::empty());
    painter.key("]", Modifiers::empty());
    painter.key("[", Modifiers::empty());
    click(&mut painter.dom, painter.viewport, (350.0, 350.0));
    assert_eq!(cells_of(&painter.shapes()[1]).len(), 4);
}

#[test]
fn brackets_typed_in_a_number_field_do_not_change_the_width() {
    let mut painter = Painter::with("b");
    let field = painter.bar.with_attr("aria-label", "Largura: valor");
    press(&mut painter.dom, field, "]", Modifiers::empty());
    click(&mut painter.dom, painter.viewport, (0.0, 0.0));
    assert_eq!(brush_of(&painter.shapes()[0]), (2.0, 0.0));
}

#[component]
fn RevisionFrame(revision: Revision) -> Element {
    let editing = use_signal(|| {
        let name = DocumentName::new("Cripta").expect("valid name");
        Some(MapEditing::new(MapDocument::new(name)))
    });
    let current = editing.read().as_ref().map_or(0, MapEditing::revision);
    revision.0.set(current);
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None } }
}

/// A revisão que o autosave vigia, lida a cada render.
#[derive(Clone, Default)]
struct Revision(Rc<Cell<u64>>);

impl PartialEq for Revision {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[test]
fn a_stroke_raises_the_revision_the_autosave_watches_only_on_release() {
    let revision = Revision::default();
    let props = RevisionFrameProps {
        revision: revision.clone(),
    };
    let mut dom = VirtualDom::new_with_props(RevisionFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let ids: std::sync::Arc<dyn crate::services::IdSource> =
        std::sync::Arc::new(crate::test_support::SequentialIdSource::default());
    dom.provide_root_context(ids);
    let listeners = mount(&mut dom);
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "b",
        Modifiers::empty(),
    );
    pointer(&mut dom, viewport, Hand::LEFT, ("mousedown", (0.0, 0.0)));
    assert_eq!(revision.0.get(), 0);
    pointer(&mut dom, viewport, Hand::LEFT, ("mouseup", (0.0, 0.0)));
    assert_eq!(revision.0.get(), 1);
}
