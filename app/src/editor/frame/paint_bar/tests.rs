use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::document::{
    Color, Paint, Rotation, TextureId, TextureOffset, TextureRef, TextureScale,
};

use super::*;
use crate::editor::map_editing::LayerKind;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};

/// Os valores emitidos pela barra, na ordem.
#[derive(Clone, Default)]
struct Emitted(Rc<RefCell<Vec<PaintSettings>>>);

impl PartialEq for Emitted {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Emitted {
    fn last(&self) -> PaintSettings {
        self.0.borrow().last().cloned().expect("the bar emitted")
    }
}

/// A barra com os valores num sinal, como na tela.
#[component]
fn Held(tool: PaintTool, start: PaintSettings, emitted: Emitted) -> Element {
    let mut settings = use_signal(move || start);
    rsx! {
        PaintBar {
            tool,
            settings: settings(),
            on_change: move |next: PaintSettings| {
                emitted.0.borrow_mut().push(next.clone());
                settings.set(next);
            },
        }
    }
}

fn bar(tool: PaintTool, start: PaintSettings) -> (VirtualDom, Listeners, Emitted) {
    let emitted = Emitted::default();
    let props = HeldProps {
        tool,
        start,
        emitted: emitted.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Held, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    (dom, listeners, emitted)
}

fn html_of(tool: PaintTool, start: PaintSettings) -> String {
    let (dom, _, _) = bar(tool, start);
    dioxus_ssr::render(&dom)
}

fn item_eraser() -> PaintSettings {
    PaintSettings {
        eraser_mode: EraserMode::Item,
        ..PaintSettings::default()
    }
}

/// O trecho da tag `<button …>` com `data-option` igual a `option`.
fn option_tag<'a>(html: &'a str, option: &str) -> &'a str {
    html.split("<button")
        .find(|piece| piece.contains(&format!("data-option=\"{option}\"")))
        .expect("the option is rendered")
}

#[test]
fn the_brush_bar_has_title_paint_width_and_softness() {
    let html = html_of(PaintTool::Brush, PaintSettings::default());
    assert!(
        html.contains("role=\"toolbar\" aria-label=\"Pincel\""),
        "{html}"
    );
    assert!(
        html.contains("class=\"style-bar__title\">Pincel</span>"),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Cor da tinta: #8a8273\""),
        "{html}"
    );
    assert!(html.contains(">#8a8273</span>"), "{html}");
    assert!(html.contains("aria-label=\"Largura\""), "{html}");
    assert!(html.contains("aria-label=\"Desfoque\""), "{html}");
    assert!(!html.contains("role=\"radiogroup\""), "{html}");
}

#[test]
fn a_textured_paint_shows_the_texture_name() {
    let settings = PaintSettings {
        paint: Paint::Texture {
            texture: TextureRef::Builtin {
                id: TextureId::new("grama-curta").expect("valid id"),
            },
            scale: TextureScale::DEFAULT,
            fallback: Color::rgb(111, 126, 74),
            rotation: Rotation::default(),
            offset: TextureOffset::default(),
        },
        ..PaintSettings::default()
    };
    let html = html_of(PaintTool::Brush, settings);
    assert!(
        html.contains("aria-label=\"Textura da tinta: Grama curta\""),
        "{html}"
    );
    assert!(html.contains(">Grama curta</span>"), "{html}");
}

#[test]
fn the_cell_bar_has_paint_and_sizes_with_the_current_one_checked() {
    let settings = PaintSettings {
        cell_size: CellSize::new(2).expect("in range"),
        ..PaintSettings::default()
    };
    let html = html_of(PaintTool::Cell, settings);
    assert!(
        html.contains("class=\"style-bar__title\">Célula</span>"),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Cor da tinta: #8a8273\""),
        "{html}"
    );
    assert!(html.contains("aria-label=\"Tamanho\""), "{html}");
    assert_eq!(html.matches("role=\"radio\"").count(), 5, "{html}");
    assert!(
        option_tag(&html, "cell-2").contains("aria-checked=\"true\""),
        "{html}"
    );
    assert_eq!(html.matches("aria-checked=\"true\"").count(), 1, "{html}");
    assert!(!html.contains("type=\"range\""), "{html}");
}

#[test]
fn the_eraser_bar_has_both_modes_width_and_softness_and_no_paint() {
    let html = html_of(PaintTool::Eraser, PaintSettings::default());
    assert!(
        html.contains("class=\"style-bar__title\">Borracha</span>"),
        "{html}"
    );
    assert!(html.contains(">Por onde passa</button>"), "{html}");
    assert!(html.contains(">Item inteiro</button>"), "{html}");
    assert!(
        option_tag(&html, "eraser-piece").contains("aria-checked=\"true\""),
        "{html}"
    );
    assert!(html.contains("aria-label=\"Largura\""), "{html}");
    assert!(html.contains("aria-label=\"Desfoque\""), "{html}");
    assert!(!html.contains("style-swatch"), "{html}");
}

#[test]
fn the_item_eraser_has_no_width_nor_softness() {
    let html = html_of(PaintTool::Eraser, item_eraser());
    assert!(
        option_tag(&html, "eraser-item").contains("aria-checked=\"true\""),
        "{html}"
    );
    assert!(!html.contains("type=\"range\""), "{html}");
    assert!(!html.contains("Largura"), "{html}");
    assert!(!html.contains("Desfoque"), "{html}");
}

#[test]
fn sliding_width_and_softness_emits_the_new_brush_values() {
    let (mut dom, listeners, emitted) = bar(PaintTool::Brush, PaintSettings::default());
    type_text(&dom, listeners.with_attr("aria-label", "Largura"), "3.5");
    rerender(&mut dom);
    assert_eq!(emitted.last().width.get(), 3.5);
    type_text(&dom, listeners.with_attr("aria-label", "Desfoque"), "60");
    rerender(&mut dom);
    let last = emitted.last();
    assert_eq!((last.softness.get(), last.width.get()), (0.6, 3.5));
    assert_eq!(last.eraser_width.get(), 2.0);
    assert!(dioxus_ssr::render(&dom).contains("value=\"3,5\""));
}

#[test]
fn the_eraser_sliders_change_only_the_eraser_values() {
    let (mut dom, listeners, emitted) = bar(PaintTool::Eraser, PaintSettings::default());
    type_text(&dom, listeners.with_attr("aria-label", "Largura"), "1.5");
    rerender(&mut dom);
    type_text(&dom, listeners.with_attr("aria-label", "Desfoque"), "30");
    rerender(&mut dom);
    let last = emitted.last();
    assert_eq!(
        (last.eraser_width.get(), last.eraser_softness.get()),
        (1.5, 0.3)
    );
    assert_eq!((last.width.get(), last.softness.get()), (2.0, 0.0));
}

#[test]
fn choosing_a_cell_size_emits_it() {
    let (mut dom, listeners, emitted) = bar(PaintTool::Cell, PaintSettings::default());
    mouse(&dom, "click", listeners.with_attr("data-option", "cell-4"));
    rerender(&mut dom);
    assert_eq!(emitted.last().cell_size.get(), 4);
}

#[test]
fn choosing_the_item_mode_emits_it_and_hides_the_sliders() {
    let (mut dom, listeners, emitted) = bar(PaintTool::Eraser, PaintSettings::default());
    mouse(
        &dom,
        "click",
        listeners.with_attr("data-option", "eraser-item"),
    );
    rerender(&mut dom);
    assert_eq!(emitted.last().eraser_mode, EraserMode::Item);
    assert!(!dioxus_ssr::render(&dom).contains("type=\"range\""));
}

#[test]
fn picking_a_color_emits_the_new_paint() {
    let (mut dom, listeners, emitted) = bar(PaintTool::Brush, PaintSettings::default());
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Cor da tinta: #8a8273"),
    );
    let opened = rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("role=\"dialog\" aria-label=\"Tinta\""),
        "{html}"
    );
    type_text(
        &dom,
        opened.with_attr("aria-label", "Cor em hexadecimal"),
        "#4a6b8a",
    );
    rerender(&mut dom);
    assert_eq!(
        emitted.last().paint,
        Paint::Solid(Color::rgb(0x4a, 0x6b, 0x8a))
    );
}

#[test]
fn each_layer_has_its_own_eraser_hint() {
    let piece = PaintSettings::default();
    let marker = Some("editor-tool-eraser-marker-hint");
    let cases = [
        (LayerKind::Floor, None, Some("editor-tool-eraser-item-hint")),
        (
            LayerKind::Walls,
            Some("editor-tool-eraser-wall-hint"),
            Some("editor-tool-eraser-wall-item-hint"),
        ),
        (LayerKind::Objects, marker, marker),
        (LayerKind::Lighting, marker, marker),
        (LayerKind::Notes, marker, marker),
    ];
    for (layer, by_piece, by_item) in cases {
        let eraser = EditorTool::Eraser;
        assert_eq!(mode_hint_key(eraser, layer, &piece), by_piece, "{layer:?}");
        assert_eq!(
            mode_hint_key(eraser, layer, &item_eraser()),
            by_item,
            "{layer:?}"
        );
        assert_eq!(mode_hint_key(EditorTool::Brush, layer, &piece), None);
    }
}

#[component]
fn OnLayer(layer: LayerKind) -> Element {
    rsx! {
        PaintBar {
            tool: PaintTool::Eraser,
            settings: PaintSettings::default(),
            layer,
            on_change: |_| {},
        }
    }
}

#[test]
fn the_eraser_bar_shows_only_what_the_layer_uses() {
    let cases = [
        (LayerKind::Floor, true, true),
        (LayerKind::Walls, true, false),
        (LayerKind::Objects, false, false),
        (LayerKind::Lighting, false, false),
        (LayerKind::Notes, false, false),
    ];
    for (layer, modes, softness) in cases {
        let mut dom = VirtualDom::new_with_props(OnLayer, OnLayerProps { layer });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("style-bar__title\">Borracha"), "{layer:?}");
        assert_eq!(html.contains("role=\"radiogroup\""), modes, "{layer:?}");
        assert_eq!(html.contains("aria-label=\"Largura\""), modes, "{layer:?}");
        assert_eq!(
            html.contains("aria-label=\"Desfoque\""),
            softness,
            "{layer:?}"
        );
        assert_eq!(html.contains("style-bar__divider"), modes, "{layer:?}");
    }
}
