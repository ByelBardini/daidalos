use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::document::{Color, GridLineStyle, GridSettings, GridThickness, Opacity};
use dioxus::core::ElementId;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
    set_event_converter,
};

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, press_with, rerender};

#[derive(Debug, Clone, PartialEq)]
enum Sent {
    Preview(Option<GridSettings>),
    Change(GridSettings),
    Close,
    /// Tecla que passou do popover e chegaria ao editor.
    Leaked(Key),
}

#[derive(Clone, Default)]
struct SentLog(Rc<RefCell<Vec<Sent>>>);

impl SentLog {
    fn push(&self, sent: Sent) {
        self.0.borrow_mut().push(sent);
    }

    fn take(&self) -> Vec<Sent> {
        self.0.borrow_mut().drain(..).collect()
    }
}

impl PartialEq for SentLog {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn Logged(log: SentLog, settings: GridSettings, disabled: bool) -> Element {
    let (previews, changes, closes, keys) = (log.clone(), log.clone(), log.clone(), log);
    rsx! {
        div { onkeydown: move |event: KeyboardEvent| keys.push(Sent::Leaked(event.key())),
            GridPopover {
                settings,
                disabled,
                on_preview: move |next| previews.push(Sent::Preview(next)),
                on_change: move |next| changes.push(Sent::Change(next)),
                on_close: move |()| closes.push(Sent::Close),
            }
        }
    }
}

fn popover(settings: GridSettings, disabled: bool) -> (VirtualDom, SentLog) {
    let log = SentLog::default();
    let props = LoggedProps {
        log: log.clone(),
        settings,
        disabled,
    };
    let dom = VirtualDom::new_with_props(Logged, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    (dom, log)
}

fn mounted(settings: GridSettings) -> (VirtualDom, SentLog, Listeners) {
    let (mut dom, log) = popover(settings, false);
    let listeners = mount(&mut dom);
    (dom, log, listeners)
}

fn render(settings: GridSettings, disabled: bool) -> String {
    let (mut dom, _) = popover(settings, disabled);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

/// Um `input` ou `change` de formulário com o valor `value`.
fn form(dom: &VirtualDom, name: &str, target: ElementId, value: &str) {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let data: Box<dyn Any> = Box::new(SerializedFormData::new(value.to_owned(), Vec::new()));
    let event = PlatformEventData::new(data);
    dom.runtime()
        .handle_event(name, Event::new(Rc::new(event), true), target);
}

fn opacity(value: f32) -> Opacity {
    Opacity::new(value).expect("in range")
}

fn thickness(cells: f32) -> GridThickness {
    GridThickness::new(cells).expect("in range")
}

fn tag_count(html: &str, piece: &str) -> usize {
    html.matches(piece).count()
}

#[test]
fn default_grid_shows_its_values_and_nothing_to_restore() {
    let html = render(GridSettings::default(), false);
    for present in [
        "Grid do mapa",
        "Mostrar grid (#)",
        "Cor do grid: #000000",
        "25 %",
        "2 %",
        "Linha",
        "Pontilhado",
        "Restaurar padrão",
    ] {
        assert!(html.contains(present), "{present}: {html}");
    }
    assert!(html.contains("data-checked=\"true\""), "{html}");
    assert!(html.contains("aria-checked=\"true\">Linha<"), "{html}");
    let reset = html.split("<button").last().expect("a button");
    assert!(reset.contains("disabled"), "{html}");
    assert_eq!(tag_count(&html, " disabled"), 1, "{html}");
}

#[test]
fn dragging_opacity_previews_and_releasing_changes_once() {
    let (mut dom, log, listeners) = mounted(GridSettings::default());
    let slider = listeners.with_attr("aria-label", "Opacidade do grid");
    let next = GridSettings {
        opacity: opacity(0.7),
        ..GridSettings::default()
    };
    form(&dom, "input", slider, "70");
    assert_eq!(log.take(), [Sent::Preview(Some(next))]);
    rerender(&mut dom);
    assert!(dioxus_ssr::render(&dom).contains("70 %"));
    form(&dom, "change", slider, "70");
    assert_eq!(log.take(), [Sent::Preview(None), Sent::Change(next)]);
}

#[test]
fn dragging_thickness_converts_percent_to_cells() {
    let (mut dom, log, listeners) = mounted(GridSettings::default());
    let slider = listeners.with_attr("aria-label", "Espessura do grid");
    let next = GridSettings {
        thickness: thickness(0.04),
        ..GridSettings::default()
    };
    form(&dom, "input", slider, "4");
    assert_eq!(log.take(), [Sent::Preview(Some(next))]);
    rerender(&mut dom);
    assert!(dioxus_ssr::render(&dom).contains("4 %"));
    form(&dom, "change", slider, "4");
    assert_eq!(log.take(), [Sent::Preview(None), Sent::Change(next)]);
}

#[test]
fn releasing_on_the_current_value_changes_nothing() {
    let (dom, log, listeners) = mounted(GridSettings::default());
    for (label, value) in [("Opacidade do grid", "25"), ("Espessura do grid", "2")] {
        form(
            &dom,
            "change",
            listeners.with_attr("aria-label", label),
            value,
        );
        assert_eq!(log.take(), [Sent::Preview(None)], "{label}");
    }
}

#[test]
fn only_the_other_line_style_changes_something() {
    let (dom, log, listeners) = mounted(GridSettings::default());
    mouse(&dom, "click", listeners.with_attr("aria-checked", "true"));
    assert_eq!(log.take(), []);
    mouse(&dom, "click", listeners.with_attr("aria-checked", "false"));
    let dotted = GridSettings {
        style: GridLineStyle::Dotted,
        ..GridSettings::default()
    };
    assert_eq!(log.take(), [Sent::Change(dotted)]);
}

#[test]
fn the_checkbox_changes_only_the_visibility() {
    let (dom, log, listeners) = mounted(GridSettings::default());
    let sliders = ["Opacidade do grid", "Espessura do grid"]
        .map(|label| listeners.with_attr("aria-label", label));
    let checkbox = listeners
        .of("change")
        .into_iter()
        .find(|id| !sliders.contains(id))
        .expect("the checkbox listens to change");
    form(&dom, "change", checkbox, "false");
    let hidden = GridSettings {
        visible: false,
        ..GridSettings::default()
    };
    assert_eq!(log.take(), [Sent::Change(hidden)]);
}

#[test]
fn picking_a_color_changes_only_the_color() {
    let (mut dom, log, listeners) = mounted(GridSettings::default());
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Cor do grid: #000000"),
    );
    let picker = rerender(&mut dom);
    let (swatch, key) = crate::editor::frame::MAP_PALETTE[1];
    let name = Translator::pt_br().expect("pt-BR loads").tr(key);
    mouse(&dom, "click", picker.with_attr("aria-label", &name));
    let painted = GridSettings {
        color: swatch,
        ..GridSettings::default()
    };
    assert_ne!(swatch, Color::rgb(0, 0, 0));
    assert_eq!(log.take(), [Sent::Change(painted)]);
}

#[test]
fn restoring_the_default_keeps_the_visibility() {
    let changed = GridSettings {
        color: Color::rgb(0xf1, 0xea, 0xdb),
        opacity: opacity(0.7),
        thickness: thickness(0.04),
        style: GridLineStyle::Dotted,
        visible: false,
    };
    let (dom, log, listeners) = mounted(changed);
    mouse(&dom, "click", listeners.with_attr("class", "text-button"));
    let restored = GridSettings {
        visible: false,
        ..GridSettings::default()
    };
    assert_eq!(log.take(), [Sent::Change(restored)]);
}

#[test]
fn thickness_outside_the_slider_is_shown_and_emits_nothing() {
    let thick = GridSettings {
        thickness: thickness(0.2),
        ..GridSettings::default()
    };
    let (mut dom, log) = popover(thick, false);
    dom.rebuild_in_place();
    assert!(dioxus_ssr::render(&dom).contains("20 %"));
    assert_eq!(log.take(), []);
}

#[test]
fn half_percent_thickness_is_shown_with_a_comma() {
    let fine = GridSettings {
        thickness: thickness(0.025),
        ..GridSettings::default()
    };
    let html = render(fine, false);
    assert!(html.contains("2,5 %"), "{html}");
}

#[test]
fn a_stopped_save_disables_every_control() {
    let changed = GridSettings {
        opacity: opacity(0.7),
        ..GridSettings::default()
    };
    let html = render(changed, true);
    // caixa, amostra, 2 deslizantes, 2 traços e restaurar
    assert_eq!(tag_count(&html, " disabled"), 7, "{html}");
    assert_eq!(tag_count(&render(changed, false), " disabled"), 0);
}

#[test]
fn escape_drops_the_preview_and_closes() {
    let (dom, log, listeners) = mounted(GridSettings::default());
    let dialog = listeners.with_attr("aria-label", "Grid do mapa");
    press_with(&dom, dialog, Key::Escape, Modifiers::empty());
    assert_eq!(log.take(), [Sent::Preview(None), Sent::Close]);
}

#[test]
fn only_history_and_grid_keys_reach_the_editor() {
    let (dom, log, listeners) = mounted(GridSettings::default());
    let dialog = listeners.with_attr("aria-label", "Grid do mapa");
    let letter = |text: &str| Key::Character(text.to_owned());
    for (key, modifiers) in [
        (letter("#"), Modifiers::SHIFT),
        (letter("z"), Modifiers::CONTROL),
        (letter("y"), Modifiers::CONTROL),
        (letter("Z"), Modifiers::CONTROL | Modifiers::SHIFT),
    ] {
        press_with(&dom, dialog, key.clone(), modifiers);
        assert_eq!(log.take(), [Sent::Leaked(key)]);
    }
    for key in [Key::ArrowLeft, letter("z"), letter("b"), Key::Delete] {
        press_with(&dom, dialog, key.clone(), Modifiers::empty());
        assert_eq!(log.take(), [], "{key:?}");
    }
}
