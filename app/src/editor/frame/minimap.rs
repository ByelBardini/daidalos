//! O minimapa: a imagem do mapa e o retângulo da vista no canto do viewport;
//! clicar e arrastar levam a vista ao ponto. A conta do quadro é da câmera
//! ([`MinimapFrame`]).

use daidalos_core::geometry::{WorldPoint, WorldRect};
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use crate::editor::camera::{MinimapFrame, ViewportSize};
use crate::editor::viewport::screen_point_from;
use crate::i18n::use_translator;
use crate::state::MinimapImage;

/// Tamanho do SVG em pixels, o mesmo do CSS (`.minimap`).
const WIDTH_PX: f32 = 200.0;
const HEIGHT_PX: f32 = 150.0;

/// O arraste em andamento: o quadro de quando apertou e o canto do SVG na
/// janela.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MinimapDrag {
    frame: MinimapFrame,
    origin: (f64, f64),
}

impl MinimapDrag {
    /// O ponto do mundo sob o ponteiro em `client` (coordenadas da janela).
    fn point(self, client: (f64, f64)) -> Option<WorldPoint> {
        world_under(
            self.frame,
            (client.0 - self.origin.0, client.1 - self.origin.1),
        )
    }
}

fn world_under(frame: MinimapFrame, pixel: (f64, f64)) -> Option<WorldPoint> {
    let point = screen_point_from(pixel.0, pixel.1)
        .inspect_err(|error| tracing::warn!(%error, "pointer outside the minimap"))
        .ok()?;
    Some(frame.world_at(point))
}

#[expect(clippy::expect_used, reason = "200 × 150 é um tamanho válido")]
fn frame_of(content: Option<WorldRect>, view: WorldRect) -> MinimapFrame {
    let size = ViewportSize::new(WIDTH_PX, HEIGHT_PX).expect("200 × 150 is a valid size");
    MinimapFrame::new(content, view, size)
}

/// O minimapa: `image` na área do mundo que ela cobre e o retângulo de `view`,
/// enquadrando `content` e a vista. Apertar ou arrastar chama `on_center` com o
/// ponto do mundo; o quadro fica parado entre apertar e soltar. Os eventos de
/// mouse não passam para o viewport.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::Minimap;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::geometry::{WorldPoint, WorldRect};
/// use dioxus::prelude::*;
///
/// fn corner() -> Element {
///     let point = |x, y| WorldPoint::new(x, y).expect("finite");
///     let view = WorldRect::from_corners(point(0.0, 0.0), point(10.0, 8.0));
///     rsx! { Minimap { view, on_center: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(corner);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("minimap__view"));
/// ```
#[component]
pub fn Minimap(
    #[props(default)] image: Option<MinimapImage>,
    #[props(default)] content: Option<WorldRect>,
    view: WorldRect,
    on_center: EventHandler<WorldPoint>,
) -> Element {
    let translator = use_translator();
    let mut drag = use_signal(|| None::<MinimapDrag>);
    let frame = drag().map_or_else(|| frame_of(content, view), |held| held.frame);
    let press = move |event: MouseEvent| {
        event.stop_propagation();
        if event.trigger_button() != Some(MouseButton::Primary) {
            return;
        }
        let (inside, client) = (event.element_coordinates(), event.client_coordinates());
        drag.set(Some(MinimapDrag {
            frame,
            origin: (client.x - inside.x, client.y - inside.y),
        }));
        if let Some(point) = world_under(frame, (inside.x, inside.y)) {
            on_center.call(point);
        }
    };
    rsx! {
        div {
            class: "minimap",
            role: "img",
            aria_label: translator.tr("editor-minimap-label"),
            onmousedown: press,
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onwheel: move |event| event.stop_propagation(),
            oncontextmenu: move |event| event.stop_propagation(),
            MinimapDrawing { image, frame: frame.view_box(), view }
        }
        if drag().is_some() {
            MinimapCapture { drag, on_center }
        }
    }
}

/// O SVG no `viewBox` do quadro (`meet`): a imagem e, por cima, a vista.
#[component]
fn MinimapDrawing(image: Option<MinimapImage>, frame: WorldRect, view: WorldRect) -> Element {
    let view_box = format!(
        "{} {} {} {}",
        frame.min().x(),
        frame.min().y(),
        frame.width(),
        frame.height()
    );
    let picture = image.map(|image| (image.area.bounds(), image.uri));
    rsx! {
        svg { view_box, "preserveAspectRatio": "xMidYMid meet",
            if let Some((area, uri)) = picture {
                image {
                    href: uri,
                    x: "{area.min().x()}",
                    y: "{area.min().y()}",
                    width: "{area.width()}",
                    height: "{area.height()}",
                    "preserveAspectRatio": "none",
                }
            }
            rect {
                class: "minimap__view",
                x: "{view.min().x()}",
                y: "{view.min().y()}",
                width: "{view.width()}",
                height: "{view.height()}",
            }
        }
    }
}

/// A camada da janela inteira durante o arraste: segue o ponteiro fora do
/// minimapa e termina ao soltar (ou se o botão já foi solto fora da janela).
#[component]
fn MinimapCapture(
    drag: Signal<Option<MinimapDrag>>,
    on_center: EventHandler<WorldPoint>,
) -> Element {
    let mut drag = drag;
    let follow = move |event: &MouseEvent| {
        let client = event.client_coordinates();
        if let Some(point) = drag().and_then(|held| held.point((client.x, client.y))) {
            on_center.call(point);
        }
    };
    rsx! {
        div {
            class: "minimap__capture",
            onmousemove: move |event| {
                event.stop_propagation();
                if event.held_buttons().is_empty() {
                    drag.set(None);
                    return;
                }
                follow(&event);
            },
            onmouseup: move |event| {
                event.stop_propagation();
                follow(&event);
                drag.set(None);
            },
            onwheel: move |event| event.stop_propagation(),
        }
    }
}

#[cfg(test)]
mod tests;
