use daidalos_core::document::Color;
use uuid::Uuid;

use super::*;
use crate::i18n::Translator;

#[component]
fn Bar(style: WallStyle) -> Element {
    rsx! { WallStyleBar { title: "Próxima parede", style, on_change: |_| {} } }
}

fn render(style: WallStyle) -> String {
    let mut dom = VirtualDom::new_with_props(Bar, BarProps { style });
    dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn next_wall_is_medium_dark_stone() {
    let style = WallStyle::default();
    assert!((style.thickness.get() - 0.2).abs() < f32::EPSILON);
    assert_eq!(style.paint, Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)));
}

#[test]
fn edits_swap_one_part_only() {
    let sand = Paint::Solid(Color::rgb(0xc9, 0xb4, 0x8a));
    let thick = WallThickness::new(0.35).expect("preset");
    let style = WallStyle::default()
        .edited(WallStyleEdit::Thickness(thick))
        .edited(WallStyleEdit::Paint(sand.clone()));
    assert_eq!((style.thickness, style.paint), (thick, sand));
}

#[test]
fn every_preset_is_a_valid_thickness() {
    for (cells, ..) in WALL_PRESETS {
        assert!(WallThickness::new(cells).is_ok(), "{cells}");
    }
}

#[test]
fn wall_carries_the_style() {
    let points = vec![
        WorldPoint::new(0.0, 0.0).expect("finite"),
        WorldPoint::new(2.0, 0.0).expect("finite"),
    ];
    let style = WallStyle::default();
    let wall = style
        .wall(WallId::from_uuid(Uuid::nil()), points, false)
        .expect("two points make a wall");
    assert_eq!(
        (wall.thickness(), wall.paint()),
        (style.thickness, &style.paint)
    );
    assert!(!wall.is_closed() && wall.openings().is_empty());
}

#[test]
fn bar_shows_the_title_the_four_thicknesses_and_the_swatch() {
    let html = render(WallStyle::default());
    assert!(html.contains("Próxima parede"), "{html}");
    assert_eq!(html.matches("role=\"radio\"").count(), 4, "{html}");
    assert!(
        html.contains("aria-checked=\"true\" aria-label=\"Média\""),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Cor da parede: #5b564d\""),
        "{html}"
    );
}
