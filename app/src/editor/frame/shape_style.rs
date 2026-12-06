//! O estilo da forma que a barra de estilo edita: o da próxima forma e o das
//! selecionadas. Preenchimento e contorno têm cada um interruptor e cor, e os
//! dois podem ficar desligados; a espessura do contorno é uma de
//! [`STROKE_PRESETS`]. Cada mudança é um [`StyleEdit`].

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, Color, LayerId, ShapeId, ShapeStroke, StrokeWidth};
use daidalos_core::geometry::ShapeGeometry;

/// As 8 cores de mapa da paleta, com a chave Fluent do nome de cada uma.
pub const MAP_PALETTE: [(Color, &str); 8] = [
    (Color::rgb(0x8a, 0x82, 0x73), "editor-color-stone"),
    (Color::rgb(0x5b, 0x56, 0x4d), "editor-color-dark-stone"),
    (Color::rgb(0x8b, 0x6a, 0x46), "editor-color-wood"),
    (Color::rgb(0x7a, 0x6a, 0x4f), "editor-color-earth"),
    (Color::rgb(0x6f, 0x7f, 0x4f), "editor-color-grass"),
    (Color::rgb(0x4f, 0x6f, 0x7a), "editor-color-water"),
    (Color::rgb(0xc9, 0xb4, 0x8a), "editor-color-sand"),
    (Color::rgb(0xa0, 0x50, 0x3a), "editor-color-brick"),
];

/// As espessuras do contorno que a barra oferece, em células, com a chave
/// Fluent do nome e a altura em pixels do traço que as desenha no botão.
pub const STROKE_PRESETS: [(f32, &str, u8); 4] = [
    (0.05, "editor-stroke-thin", 1),
    (0.1, "editor-stroke-medium", 3),
    (0.25, "editor-stroke-thick", 5),
    (0.5, "editor-stroke-heavy", 8),
];

/// O estilo de uma forma: cor e interruptor do preenchimento, contorno (cor e
/// espessura, guardados mesmo desligado) e interruptor do contorno. Padrão:
/// Pedra preenchida, sem contorno (`#5b564d`, 0,1 célula quando ligado).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ShapeStyle;
/// use daidalos_core::document::Color;
///
/// let style = ShapeStyle::default();
/// assert_eq!(style.fill_color(), Some(Color::rgb(0x8a, 0x82, 0x73)));
/// assert_eq!(style.stroke(), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeStyle {
    /// A cor de preenchimento (guardada mesmo desligado).
    pub fill: Color,
    /// O preenchimento está ligado.
    pub fill_on: bool,
    /// A cor e a espessura do contorno.
    pub outline: ShapeStroke,
    /// O contorno está ligado.
    pub outline_on: bool,
}

impl Default for ShapeStyle {
    fn default() -> Self {
        Self {
            fill: MAP_PALETTE[0].0,
            fill_on: true,
            outline: ShapeStroke {
                color: MAP_PALETTE[1].0,
                width: StrokeWidth::DEFAULT,
            },
            outline_on: false,
        }
    }
}

impl ShapeStyle {
    /// O preenchimento que vai para a forma: só ligado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::ShapeStyle;
    ///
    /// let off = ShapeStyle { fill_on: false, ..ShapeStyle::default() };
    /// assert_eq!(off.fill_color(), None);
    /// ```
    #[must_use]
    pub const fn fill_color(&self) -> Option<Color> {
        if self.fill_on { Some(self.fill) } else { None }
    }

    /// O contorno que vai para a forma: só ligado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::ShapeStyle;
    ///
    /// let style = ShapeStyle { outline_on: true, ..ShapeStyle::default() };
    /// assert_eq!(style.stroke().map(|stroke| stroke.width.get()), Some(0.1));
    /// ```
    #[must_use]
    pub const fn stroke(&self) -> Option<ShapeStroke> {
        if self.outline_on {
            Some(self.outline)
        } else {
            None
        }
    }

    /// A forma `geometry` com este estilo e o id `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::ShapeStyle;
    /// use daidalos_core::document::ShapeId;
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// use uuid::Uuid;
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.5)?;
    /// let fill = ShapeStyle::default().area_fill(ShapeId::from_uuid(Uuid::nil()), well);
    /// assert_eq!(fill.fill().map(|color| color.to_hex()), Some("#8a8273".to_owned()));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn area_fill(&self, id: ShapeId, geometry: ShapeGeometry) -> AreaFill {
        AreaFill::new(id, geometry, self.fill_color(), self.stroke())
    }

    /// O estilo de uma forma do documento; a parte desligada fica com a cor
    /// padrão.
    fn of(shape: &AreaFill) -> Self {
        let standard = Self::default();
        Self {
            fill: shape.fill().unwrap_or(standard.fill),
            fill_on: shape.fill().is_some(),
            outline: shape.stroke().unwrap_or(standard.outline),
            outline_on: shape.stroke().is_some(),
        }
    }

    /// Este estilo com a mudança `edit`. Escolher uma cor ou uma espessura
    /// liga a parte que ela pinta.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::{ShapeStyle, StyleEdit};
    ///
    /// let on = ShapeStyle::default().edited(StyleEdit::OutlineOn(true));
    /// assert!(on.stroke().is_some());
    /// ```
    #[must_use]
    pub const fn edited(self, edit: StyleEdit) -> Self {
        let outline = self.outline;
        match edit {
            StyleEdit::Fill(fill) => Self {
                fill,
                fill_on: true,
                ..self
            },
            StyleEdit::FillOn(fill_on) => Self { fill_on, ..self },
            StyleEdit::OutlineColor(color) => Self {
                outline: ShapeStroke { color, ..outline },
                outline_on: true,
                ..self
            },
            StyleEdit::OutlineOn(outline_on) => Self { outline_on, ..self },
            StyleEdit::OutlineWidth(width) => Self {
                outline: ShapeStroke { width, ..outline },
                outline_on: true,
                ..self
            },
        }
    }
}

/// Uma mudança da barra de estilo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StyleEdit {
    /// A cor de preenchimento (liga o preenchimento).
    Fill(Color),
    /// Liga ou desliga o preenchimento.
    FillOn(bool),
    /// A cor do contorno (liga o contorno).
    OutlineColor(Color),
    /// Liga ou desliga o contorno.
    OutlineOn(bool),
    /// A espessura do contorno (liga o contorno).
    OutlineWidth(StrokeWidth),
}

impl StyleEdit {
    /// O comando que aplica a mudança às formas `ids` da camada `layer`,
    /// partindo do estilo mostrado `shown`: mexer no preenchimento não toca o
    /// contorno e vice-versa; a parte mexida vira a de `shown` editada em
    /// todas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::{ShapeStyle, StyleEdit};
    /// use daidalos_core::commands::EditCommand;
    /// use daidalos_core::document::LayerId;
    ///
    /// let edit = StyleEdit::FillOn(false);
    /// let command = edit.command(ShapeStyle::default(), LayerId::FIRST, Vec::new());
    /// assert!(matches!(command, EditCommand::SetShapeStyle { fill: Some(None), stroke: None, .. }));
    /// ```
    #[must_use]
    pub const fn command(
        self,
        shown: ShapeStyle,
        layer: LayerId,
        ids: Vec<ShapeId>,
    ) -> EditCommand {
        let edited = shown.edited(self);
        let (fill, stroke) = match self {
            Self::Fill(_) | Self::FillOn(_) => (Some(edited.fill_color()), None),
            Self::OutlineColor(_) | Self::OutlineOn(_) | Self::OutlineWidth(_) => {
                (None, Some(edited.stroke()))
            }
        };
        EditCommand::SetShapeStyle {
            layer,
            ids,
            fill,
            stroke,
        }
    }
}

/// Quais partes do estilo diferem entre as formas selecionadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MixedStyle {
    /// Preenchimentos diferentes (cor ou ligado).
    pub fill: bool,
    /// Contornos diferentes (cor, espessura ou ligado).
    pub outline: bool,
}

/// As formas selecionadas da camada ativa: os ids, o estilo mostrado (o da
/// primeira, de baixo para cima) e o que difere entre elas.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectedShapes {
    /// Os ids, na ordem de desenho.
    pub ids: Vec<ShapeId>,
    /// O estilo mostrado na barra.
    pub style: ShapeStyle,
    /// O que difere.
    pub mixed: MixedStyle,
}

impl SelectedShapes {
    /// As formas de `shapes` (uma camada) que estão em `selected`; nenhuma →
    /// `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::SelectedShapes;
    ///
    /// assert_eq!(SelectedShapes::of(&[], &[]), None);
    /// ```
    #[must_use]
    pub fn of(shapes: &[AreaFill], selected: &[ShapeId]) -> Option<Self> {
        let chosen: Vec<&AreaFill> = shapes
            .iter()
            .filter(|shape| selected.contains(&shape.id()))
            .collect();
        let first = chosen.first()?;
        let mixed = MixedStyle {
            fill: chosen.iter().any(|shape| shape.fill() != first.fill()),
            outline: chosen.iter().any(|shape| shape.stroke() != first.stroke()),
        };
        Some(Self {
            ids: chosen.iter().map(|shape| shape.id()).collect(),
            style: ShapeStyle::of(first),
            mixed,
        })
    }
}

#[cfg(test)]
mod tests;
