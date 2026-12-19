use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::document::ExportArea;
use daidalos_core::geometry::CellCoord;
use dioxus::core::ElementId;
use dioxus::html::geometry::{ClientPoint, Coordinates, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::MouseButtonSet;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData,
    set_event_converter,
};

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, rerender};

const LABEL: &str = "Minimapa: clique ou arraste para mover a vista";

/// Os pontos pedidos a `on_center`.
#[derive(Clone, Default)]
struct Asked(Rc<RefCell<Vec<(f32, f32)>>>);

impl PartialEq for Asked {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

fn rect(min: (f32, f32), max: (f32, f32)) -> WorldRect {
    let point = |(x, y)| WorldPoint::new(x, y).expect("finite");
    WorldRect::from_corners(point(min), point(max))
}

/// Um minimapa que, como o editor, leva a vista ao ponto pedido.
#[component]
fn Followed(image: Option<MinimapImage>, asked: Asked) -> Element {
    let mut view = use_signal(|| rect((0.0, 0.0), (20.0, 15.0)));
    let calls = asked.0.clone();
    rsx! {
        Minimap {
            image,
            content: rect((0.0, 0.0), (40.0, 30.0)),
            view: view(),
            on_center: move |point: WorldPoint| {
                calls.borrow_mut().push((point.x(), point.y()));
                let (x, y) = (point.x(), point.y());
                view.set(rect((x - 10.0, y - 7.5), (x + 10.0, y + 7.5)));
            },
        }
    }
}

fn mounted(image: Option<MinimapImage>) -> (VirtualDom, Listeners, Asked) {
    let asked = Asked::default();
    let props = FollowedProps {
        image,
        asked: asked.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Followed, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    (dom, listeners, asked)
}

fn picture() -> MinimapImage {
    let area = ExportArea::new(CellCoord::new(-2, 3), 8, 6).expect("a valid area");
    MinimapImage {
        uri: "data:image/png;base64,AAAA".to_owned(),
        area,
    }
}

/// Um evento do botão esquerdo em `client` (janela) e `inside` (no elemento).
fn pointer(
    dom: &mut VirtualDom,
    target: ElementId,
    (name, button, held): (&str, MouseButton, bool),
    (client, inside): ((f64, f64), (f64, f64)),
) -> Listeners {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let coordinates = Coordinates::new(
        ScreenPoint::new(client.0, client.1),
        ClientPoint::new(client.0, client.1),
        ElementPoint::new(inside.0, inside.1),
        PagePoint::new(client.0, client.1),
    );
    let buttons = if held {
        MouseButtonSet::only(button)
    } else {
        MouseButtonSet::empty()
    };
    let data = SerializedMouseData::new(Some(button), buttons, coordinates, Modifiers::empty());
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event(name, Event::new(Rc::new(event), true), target);
    rerender(dom)
}

/// Aperta no canto de baixo à direita do SVG, posto em (500, 400) da janela;
/// devolve a camada do arraste.
fn press_corner(dom: &mut VirtualDom, listeners: &Listeners) -> ElementId {
    let map = listeners.with_attr("aria-label", LABEL);
    let started = pointer(
        dom,
        map,
        ("mousedown", MouseButton::Primary, true),
        ((700.0, 550.0), (200.0, 150.0)),
    );
    started.of("mouseup")[0]
}

#[test]
fn shows_the_picture_over_its_area_and_the_view_rectangle() {
    let (dom, _, _) = mounted(Some(picture()));
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains(&format!("aria-label=\"{LABEL}\"")), "{html}");
    assert!(html.contains("viewBox=\"0 0 40 30\""), "{html}");
    assert!(
        html.contains("href=\"data:image/png;base64,AAAA\""),
        "{html}"
    );
    let at = "x=\"-2\" y=\"3\" width=\"8\" height=\"6\"";
    assert!(html.contains(at), "{html}");
    let view = "class=\"minimap__view\" x=\"0\" y=\"0\" width=\"20\" height=\"15\"";
    assert!(html.contains(view), "{html}");
}

#[test]
fn without_picture_only_the_view_rectangle_is_drawn() {
    let (dom, _, _) = mounted(None);
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("<image"), "{html}");
    assert!(html.contains("minimap__view"), "{html}");
}

#[test]
fn press_asks_for_the_world_point_under_the_pointer() {
    let (mut dom, listeners, asked) = mounted(None);
    press_corner(&mut dom, &listeners);
    assert_eq!(*asked.0.borrow(), [(40.0, 30.0)]);
}

#[test]
fn drag_keeps_the_frame_of_the_press_and_release_frees_it() {
    let (mut dom, listeners, asked) = mounted(None);
    let capture = press_corner(&mut dom, &listeners);
    let held = dioxus_ssr::render(&dom);
    assert!(held.contains("viewBox=\"0 0 40 30\""), "{held}");
    pointer(
        &mut dom,
        capture,
        ("mousemove", MouseButton::Primary, true),
        ((800.0, 550.0), (0.0, 0.0)),
    );
    assert_eq!(asked.0.borrow().last(), Some(&(60.0, 30.0)));
    assert!(dioxus_ssr::render(&dom).contains("viewBox=\"0 0 40 30\""));
    pointer(
        &mut dom,
        capture,
        ("mouseup", MouseButton::Primary, false),
        ((800.0, 550.0), (0.0, 0.0)),
    );
    let released = dioxus_ssr::render(&dom);
    assert!(!released.contains("minimap__capture"), "{released}");
    assert!(released.contains("viewBox=\"0 0 70 37.5\""), "{released}");
}

#[test]
fn move_without_the_button_ends_the_drag_without_moving_the_view() {
    let (mut dom, listeners, asked) = mounted(None);
    let capture = press_corner(&mut dom, &listeners);
    pointer(
        &mut dom,
        capture,
        ("mousemove", MouseButton::Primary, false),
        ((800.0, 550.0), (0.0, 0.0)),
    );
    assert_eq!(asked.0.borrow().len(), 1);
    assert!(!dioxus_ssr::render(&dom).contains("minimap__capture"));
}

#[test]
fn other_button_does_not_move_the_view() {
    let (mut dom, listeners, asked) = mounted(None);
    let map = listeners.with_attr("aria-label", LABEL);
    pointer(
        &mut dom,
        map,
        ("mousedown", MouseButton::Secondary, true),
        ((700.0, 550.0), (200.0, 150.0)),
    );
    assert!(asked.0.borrow().is_empty());
    assert!(!dioxus_ssr::render(&dom).contains("minimap__capture"));
}
