//! Os deslizantes da aba Textura: escala, rotação e deslocamento. Cada um
//! acompanha o arraste e só entrega a pintura nova ao soltar.

use daidalos_core::document::{Paint, Rotation, TextureOffset, TextureScale};
use dioxus::prelude::*;

use crate::i18n::number::{format_number, natural_fraction_digits};
use crate::i18n::{MessageArg, Translator, use_translator};

/// A menor escala da textura, em células por ladrilho.
const SCALE_MIN: f32 = 0.25;
/// A maior escala da textura, em células por ladrilho.
const SCALE_MAX: f32 = 8.0;
/// O último giro oferecido, em graus (360 é o mesmo que 0).
const ROTATION_MAX: f32 = 345.0;
/// O passo do giro, em graus.
const ROTATION_STEP: f32 = 15.0;
/// O passo da escala e do deslocamento, em células.
const CELL_STEP: f32 = 0.25;

/// O que um deslizante muda na textura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextureControl {
    Scale,
    Rotation,
    OffsetX,
    OffsetY,
}

/// A escala, o giro em graus e o deslocamento (x, y) de uma textura.
#[derive(Clone, Copy)]
struct Placement {
    scale: f32,
    degrees: f32,
    offset: (f32, f32),
}

impl Placement {
    fn of(paint: &Paint) -> Self {
        match paint {
            Paint::Texture {
                scale,
                rotation,
                offset,
                ..
            } => Self {
                scale: scale.get(),
                degrees: rotation.degrees(),
                offset: (offset.x(), offset.y()),
            },
            Paint::Solid(_) => Self {
                scale: TextureScale::DEFAULT.get(),
                degrees: 0.0,
                offset: (0.0, 0.0),
            },
        }
    }
}

impl TextureControl {
    const fn label_key(self) -> &'static str {
        match self {
            Self::Scale => "texture-scale-label",
            Self::Rotation => "texture-rotation-label",
            Self::OffsetX => "texture-offset-x-label",
            Self::OffsetY => "texture-offset-y-label",
        }
    }

    /// Mínimo, máximo e passo. O deslocamento vai até um ladrilho (a escala).
    fn range(self, paint: &Paint) -> (f32, f32, f32) {
        match self {
            Self::Scale => (SCALE_MIN, SCALE_MAX, CELL_STEP),
            Self::Rotation => (0.0, ROTATION_MAX, ROTATION_STEP),
            Self::OffsetX | Self::OffsetY => (0.0, Placement::of(paint).scale, CELL_STEP),
        }
    }

    /// O valor de `paint` preso à faixa: só o que aparece, a pintura gravada
    /// não muda até o controle ser solto.
    fn shown(self, paint: &Paint) -> f32 {
        let placement = Placement::of(paint);
        let value = match self {
            Self::Scale => placement.scale,
            Self::Rotation => placement.degrees,
            Self::OffsetX => placement.offset.0,
            Self::OffsetY => placement.offset.1,
        };
        let (min, max, _) = self.range(paint);
        value.clamp(min, max)
    }

    /// `paint` com o valor deste controle trocado; `None` quando o documento
    /// recusa o valor ou a pintura não é textura.
    pub(super) fn applied(self, paint: &Paint, value: f32) -> Option<Paint> {
        let mut changed = paint.clone();
        let Paint::Texture {
            scale,
            rotation,
            offset,
            ..
        } = &mut changed
        else {
            return None;
        };
        match self {
            Self::Scale => *scale = TextureScale::new(value).ok()?,
            Self::Rotation => *rotation = Rotation::new(value).ok()?,
            Self::OffsetX => *offset = TextureOffset::new(value, offset.y()).ok()?,
            Self::OffsetY => *offset = TextureOffset::new(offset.x(), value).ok()?,
        }
        Some(changed)
    }

    /// "2 células", "45°" ou "0,5".
    fn text(self, translator: &Translator, value: f32) -> String {
        let number = f64::from(value);
        let written = format_number(number, natural_fraction_digits(number, 2));
        match self {
            Self::Scale if (value - 1.0).abs() < f32::EPSILON => translator.tr("texture-scale-one"),
            Self::Scale => translator.tr_with(
                "texture-scale-many",
                &[("cells", MessageArg::from(written))],
            ),
            Self::Rotation => translator.tr_with(
                "texture-rotation-value",
                &[("degrees", MessageArg::from(written))],
            ),
            Self::OffsetX | Self::OffsetY => written,
        }
    }
}

/// Os controles de uma textura, na ordem da aba.
#[component]
pub(super) fn TextureSliders(paint: Paint, on_paint: EventHandler<Paint>) -> Element {
    rsx! {
        for control in [TextureControl::Scale, TextureControl::Rotation, TextureControl::OffsetX, TextureControl::OffsetY] {
            TextureSlider { key: "{control.label_key()}", control, paint: paint.clone(), on_paint }
        }
    }
}

#[component]
fn TextureSlider(control: TextureControl, paint: Paint, on_paint: EventHandler<Paint>) -> Element {
    let translator = use_translator();
    let mut dragging = use_signal(|| None::<f32>);
    let shown = dragging().unwrap_or_else(|| control.shown(&paint));
    let (min, max, step) = control.range(&paint);
    let fill = (shown - min) / (max - min) * 100.0;
    let label = translator.tr(control.label_key());
    let parse = |text: String| text.parse::<f32>().ok();
    rsx! {
        div { class: "texture-scale",
            span { class: "texture-scale__label", "{label}" }
            input {
                class: "slider",
                r#type: "range",
                min: "{min}",
                max: "{max}",
                step: "{step}",
                value: "{shown}",
                style: "--slider-fill: {fill}%",
                aria_label: "{label}",
                oninput: move |event: FormEvent| dragging.set(parse(event.value())),
                onchange: move |event: FormEvent| {
                    dragging.set(None);
                    if let Some(changed) = parse(event.value()).and_then(|value| control.applied(&paint, value)) {
                        on_paint.call(changed);
                    }
                },
            }
            span { class: "texture-scale__value", {control.text(&translator, shown)} }
        }
    }
}
