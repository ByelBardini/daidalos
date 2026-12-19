//! Rotação e deslocamento da textura.
use super::*;

const LABELS: [&str; 3] = ["Rotação", "Deslocar X", "Deslocar Y"];

fn placed(scale: f32, degrees: f32, (x, y): (f32, f32)) -> Paint {
    let mut paint = pack_texture(PEDRA_LISA, scale);
    if let Paint::Texture {
        rotation, offset, ..
    } = &mut paint
    {
        *rotation = Rotation::new(degrees).expect("finite");
        *offset = TextureOffset::new(x, y).expect("offset in range");
    }
    paint
}

fn slider<'html>(html: &'html str, label: &str) -> &'html str {
    let found = html
        .split("<input")
        .find(|piece| piece.contains(&format!("aria-label=\"{label}\"")));
    assert!(found.is_some(), "no slider labelled {label:?} in {html}");
    found.unwrap_or_default()
}

/// O texto do valor mostrado ao lado do controle `label`.
fn shown_value(html: &str, label: &str) -> String {
    let after = slider(html, label)
        .split_once("texture-scale__value\">")
        .map_or("", |(_, rest)| rest);
    let text = after.split('<').next().unwrap_or_default();
    text.replace(['\u{2068}', '\u{2069}'], "")
}

#[test]
fn a_texture_shows_the_three_controls_with_label_and_value() {
    let (dom, _, _) = plain(Some(placed(2.0, 45.0, (0.5, 0.0))));
    let html = dioxus_ssr::render(&dom);
    for (label, value) in LABELS.into_iter().zip(["45°", "0,5", "0"]) {
        assert!(html.contains(&format!(">{label}</span>")), "{html}");
        assert_eq!(shown_value(&html, label), value, "{label}");
    }
}

#[test]
fn a_color_or_a_mixed_selection_has_no_turn_controls() {
    for paint in [Some(Paint::Solid(Color::rgb(1, 2, 3))), None] {
        let (dom, _, _) = plain(paint);
        let html = dioxus_ssr::render(&dom);
        for label in LABELS {
            assert!(!html.contains(label), "{label}: {html}");
        }
    }
}

#[test]
fn rotation_steps_by_fifteen_up_to_345() {
    let (dom, _, _) = plain(Some(placed(2.0, 45.0, (0.0, 0.0))));
    let html = dioxus_ssr::render(&dom);
    let rotation = slider(&html, "Rotação");
    for attribute in ["min=\"0\"", "max=\"345\"", "step=\"15\"", "value=\"45\""] {
        assert!(rotation.contains(attribute), "{attribute}: {rotation}");
    }
}

#[test]
fn offset_goes_from_zero_to_the_scale_by_a_quarter() {
    let (dom, _, _) = plain(Some(placed(3.0, 0.0, (0.5, 1.25))));
    let html = dioxus_ssr::render(&dom);
    for (label, value) in [("Deslocar X", "0.5"), ("Deslocar Y", "1.25")] {
        let offset = slider(&html, label);
        let value = format!("value=\"{value}\"");
        for attribute in ["min=\"0\"", "max=\"3\"", "step=\"0.25\"", &value] {
            assert!(offset.contains(attribute), "{attribute}: {offset}");
        }
    }
}

#[test]
fn an_offset_past_the_scale_shows_at_the_maximum_and_is_not_altered() {
    let (mut dom, listeners, chosen) = plain(Some(placed(1.0, 0.0, (3.0, 5.0))));
    let html = dioxus_ssr::render(&dom);
    assert!(
        slider(&html, "Deslocar X").contains("value=\"1\""),
        "{html}"
    );
    assert_eq!(shown_value(&html, "Deslocar X"), "1");
    assert_eq!(chosen.count(), 0);
    let rotation = listeners.with_attr("aria-label", "Rotação");
    form_event(&dom, "change", rotation, "30");
    rerender(&mut dom);
    assert_eq!(chosen.last(), Some(placed(1.0, 30.0, (3.0, 5.0))));
}

#[test]
fn each_control_previews_on_input_and_emits_only_its_value_on_change() {
    let cases = [
        ("Rotação", "90", "90°", placed(3.0, 90.0, (0.5, 1.0))),
        ("Deslocar X", "2.25", "2,25", placed(3.0, 45.0, (2.25, 1.0))),
        ("Deslocar Y", "0", "0", placed(3.0, 45.0, (0.5, 0.0))),
    ];
    for (label, typed, text, expected) in cases {
        let (mut dom, listeners, chosen) = plain(Some(placed(3.0, 45.0, (0.5, 1.0))));
        let target = listeners.with_attr("aria-label", label);
        form_event(&dom, "input", target, typed);
        rerender(&mut dom);
        assert_eq!(shown_value(&dioxus_ssr::render(&dom), label), text);
        assert_eq!(chosen.count(), 0, "{label}: dragging only previews");
        form_event(&dom, "change", target, typed);
        rerender(&mut dom);
        assert_eq!(chosen.last(), Some(expected), "{label}");
    }
}
