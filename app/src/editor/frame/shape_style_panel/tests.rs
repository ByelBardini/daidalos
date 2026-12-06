use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::geometry::{WorldPoint, WorldRect};
use uuid::Uuid;

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{mount, mouse, type_text};

/// O painel com o estilo num sinal, como na tela; `seen` guarda o último
/// estilo depois da mudança recebida.
#[component]
fn StyledPanel(start: ShapeStyle, mixed: MixedStyle, seen: Seen) -> Element {
    let mut style = use_signal(move || start);
    rsx! {
        ShapeStylePanel {
            title: "Próxima forma",
            style: style(),
            mixed,
            on_change: move |edit| {
                let next = style().edited(edit);
                seen.0.replace(Some(next));
                style.set(next);
            },
        }
    }
}

#[derive(Clone, Default)]
struct Seen(Rc<RefCell<Option<ShapeStyle>>>);

impl PartialEq for Seen {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

fn panel_with(start: ShapeStyle, mixed: MixedStyle) -> (VirtualDom, Seen) {
    let seen = Seen::default();
    let props = StyledPanelProps {
        start,
        mixed,
        seen: seen.clone(),
    };
    let dom = VirtualDom::new_with_props(StyledPanel, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    (dom, seen)
}

fn panel(start: ShapeStyle) -> (VirtualDom, Seen) {
    panel_with(start, MixedStyle::default())
}

fn swatch<'html>(html: &'html str, name: &str) -> &'html str {
    html.split("<button")
        .find(|piece| piece.contains(&format!("aria-label=\"{name}\"")))
        .expect("the swatch is rendered")
}

fn id(n: u128) -> ShapeId {
    ShapeId::from_uuid(Uuid::from_u128(n))
}

fn square(n: u128, fill: Color, stroke: Option<ShapeStroke>) -> AreaFill {
    let corner = WorldPoint::new(0.0, 0.0).expect("finite");
    let far = WorldPoint::new(1.0, 1.0).expect("finite");
    let geometry = ShapeGeometry::rect(WorldRect::from_corners(corner, far)).expect("valid");
    AreaFill::new(id(n), geometry, fill, stroke)
}

#[test]
fn stone_is_pressed_by_default_and_the_stroke_is_off() {
    let (mut dom, _) = panel(ShapeStyle::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Próxima forma"), "{html}");
    assert!(
        swatch(&html, "Pedra").contains("aria-pressed=\"true\""),
        "{html}"
    );
    assert!(
        swatch(&html, "Tijolo").contains("aria-pressed=\"false\""),
        "{html}"
    );
    assert!(html.contains("aria-label=\"Contorno desligado\""), "{html}");
    assert!(!html.contains("Espessura do contorno"), "{html}");
    assert_eq!(html.matches("class=\"swatch\"").count(), 16, "{html}");
}

#[test]
fn short_hex_marks_the_field_and_explains() {
    let (mut dom, seen) = panel(ShapeStyle::default());
    let listeners = mount(&mut dom);
    let field = listeners.with_attr("aria-label", "Preenchimento em hexadecimal");
    type_text(&dom, field, "#12");
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("aria-invalid=\"true\""), "{html}");
    assert!(html.contains("Use #rrggbb, como #8a8273."), "{html}");
    assert_eq!(*seen.0.borrow(), None);
}

#[test]
fn valid_hex_changes_the_fill() {
    let (mut dom, seen) = panel(ShapeStyle::default());
    let listeners = mount(&mut dom);
    let field = listeners.with_attr("aria-label", "Preenchimento em hexadecimal");
    type_text(&dom, field, "#4f6f7a");
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert_eq!(
        seen.0.borrow().map(|style| style.fill),
        Some(Color::rgb(0x4f, 0x6f, 0x7a))
    );
    assert!(
        swatch(&html, "Água").contains("aria-pressed=\"true\""),
        "{html}"
    );
    assert!(!html.contains("aria-invalid=\"true\""), "{html}");
}

#[test]
fn swatch_click_picks_the_color_and_the_hex_follows() {
    let (mut dom, seen) = panel(ShapeStyle::default());
    let listeners = mount(&mut dom);
    // Há um "Tijolo" em cada paleta; a ordem de criação não diz qual veio.
    mouse(&dom, "click", listeners.with_attr("aria-label", "Tijolo"));
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    let brick = Color::rgb(0xa0, 0x50, 0x3a);
    let picked = seen.0.borrow().expect("the swatch changed the style");
    assert!(
        picked.fill == brick || picked.outline.color == brick,
        "{picked:?}"
    );
    assert!(html.contains("value=\"#a0503a\""), "{html}");
}

#[test]
fn switching_the_stroke_on_shows_the_width() {
    let (mut dom, seen) = panel(ShapeStyle::default());
    let listeners = mount(&mut dom);
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Contorno desligado"),
    );
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("aria-label=\"Contorno ligado\""), "{html}");
    assert!(html.contains("Espessura do contorno"), "{html}");
    assert!(html.contains("value=\"0.10\""), "{html}");
    assert_eq!(
        seen.0
            .borrow()
            .and_then(|style| style.stroke())
            .map(|stroke| stroke.color.to_hex()),
        Some("#5b564d".to_owned())
    );
}

#[test]
fn width_out_of_range_is_refused() {
    let start = ShapeStyle {
        outline_on: true,
        ..ShapeStyle::default()
    };
    let (mut dom, seen) = panel(start);
    let listeners = mount(&mut dom);
    let field = listeners.with_attr("aria-label", "Espessura do contorno");
    type_text(&dom, field, "1.5");
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Use de 0,05 a 1,00 célula."), "{html}");
    assert_eq!(*seen.0.borrow(), None);
    type_text(&dom, field, "0,25");
    dom.render_immediate_to_vec();
    assert_eq!(
        seen.0.borrow().map(|style| style.outline.width.get()),
        Some(0.25)
    );
}

#[test]
fn mixed_fill_presses_no_swatch_and_leaves_the_hex_empty() {
    let mixed = MixedStyle {
        fill: true,
        outline: false,
    };
    let (mut dom, _) = panel_with(ShapeStyle::default(), mixed);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let fill_palette = html.split("Contorno").next().expect("the fill comes first");
    assert!(!fill_palette.contains("aria-pressed=\"true\""), "{html}");
    assert!(html.contains("value=\"\" placeholder=\"várias\""), "{html}");
}

#[test]
fn stroke_width_parses_comma_and_dot_within_the_range() {
    assert_eq!(parse_stroke_width("0,25").map(StrokeWidth::get), Some(0.25));
    assert_eq!(
        parse_stroke_width(" 1.00 ").map(StrokeWidth::get),
        Some(1.0)
    );
    assert_eq!(parse_stroke_width("0"), None);
    assert_eq!(parse_stroke_width("1.5"), None);
    assert_eq!(parse_stroke_width("abc"), None);
}

#[test]
fn style_makes_the_area_fill_with_the_stroke_only_when_on() {
    let well = || square(3, Color::rgb(0, 0, 0), None).geometry().clone();
    assert_eq!(
        ShapeStyle::default().area_fill(id(3), well()).stroke(),
        None
    );
    let on = ShapeStyle {
        outline_on: true,
        ..ShapeStyle::default()
    };
    assert_eq!(on.area_fill(id(3), well()).stroke(), Some(on.outline));
}

#[test]
fn selected_shapes_show_the_first_style_and_mark_what_differs() {
    let water = Color::rgb(0x4f, 0x6f, 0x7a);
    let stroke = ShapeStroke {
        color: water,
        width: StrokeWidth::DEFAULT,
    };
    let shapes = [
        square(1, water, Some(stroke)),
        square(2, MAP_PALETTE[0].0, Some(stroke)),
        square(3, water, None),
    ];
    let selected = SelectedShapes::of(&shapes, &[id(2), id(1)]).expect("two selected");
    assert_eq!(selected.ids, vec![id(1), id(2)]);
    assert_eq!(selected.style.fill, water);
    assert_eq!(selected.style.stroke(), Some(stroke));
    assert_eq!(
        selected.mixed,
        MixedStyle {
            fill: true,
            outline: false
        }
    );
    let one = SelectedShapes::of(&shapes, &[id(3)]).expect("one selected");
    assert!(!one.style.outline_on);
    assert_eq!(SelectedShapes::of(&shapes, &[id(9)]), None);
}

#[test]
fn fill_edit_keeps_the_outlines_and_outline_edits_set_the_shown_one() {
    let ids = vec![id(1), id(2)];
    let brick = MAP_PALETTE[7].0;
    let fill = StyleEdit::Fill(brick).command(ShapeStyle::default(), LayerId::FIRST, ids.clone());
    assert_eq!(
        fill,
        EditCommand::SetShapeStyle {
            layer: LayerId::FIRST,
            ids: ids.clone(),
            fill: Some(brick),
            stroke: None
        }
    );
    let on = StyleEdit::OutlineOn(true).command(ShapeStyle::default(), LayerId::FIRST, ids.clone());
    let outline = ShapeStyle::default().outline;
    assert_eq!(
        on,
        EditCommand::SetShapeStyle {
            layer: LayerId::FIRST,
            ids,
            fill: None,
            stroke: Some(Some(outline))
        }
    );
}
