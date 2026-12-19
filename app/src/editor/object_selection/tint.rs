//! A tinta na barra dos objetos, sem UI: o que a linha "Tinta" mostra e o que
//! cada escolha dela faz com a tinta de um objeto.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Color, LayerId, PlacedObject, Tint, TintStrength};

use super::ObjectLayerSelection;

/// A intensidade com que a primeira cor entra: aparece sem escurecer demais.
const FIRST_STRENGTH: f32 = 0.6;

/// A cor de quem mexe na intensidade antes da cor: multiplicar por branco não
/// muda a imagem.
const NO_COLOR: Color = Color::rgb(255, 255, 255);

/// Uma escolha na linha da tinta.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::TintEdit;
/// use daidalos_core::document::Color;
///
/// let tint = TintEdit::Color(Color::rgb(255, 0, 0)).applied(None);
/// assert_eq!(tint.map(|tint| tint.strength.get()), Some(0.6));
/// assert_eq!(TintEdit::Strength(0.0).applied(tint), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TintEdit {
    /// Troca a cor; a intensidade continua (60 % em quem não tinha tinta).
    Color(Color),
    /// A intensidade em porcento, de 0 a 100; 0 tira a tinta.
    Strength(f32),
    /// "Tirar tinta".
    Clear,
}

impl TintEdit {
    /// A tinta de um objeto que tinha `current`, depois desta escolha.
    #[must_use]
    pub fn applied(self, current: Option<Tint>) -> Option<Tint> {
        match self {
            Self::Color(color) => {
                let strength = match current {
                    Some(tint) => tint.strength,
                    None => TintStrength::new(FIRST_STRENGTH).ok()?,
                };
                Some(Tint { color, strength })
            }
            Self::Strength(percent) => {
                let strength = TintStrength::new(percent / 100.0).ok()?;
                let color = current.map_or(NO_COLOR, |tint| tint.color);
                Some(Tint { color, strength })
            }
            Self::Clear => None,
        }
    }

    /// O `ReplaceObjects` dos selecionados de `layer` (um passo de undo);
    /// `None` quando nenhum muda.
    #[must_use]
    pub fn command(
        self,
        layer_id: LayerId,
        layer: ObjectLayerSelection<'_>,
    ) -> Option<EditCommand> {
        let changes = |object: &PlacedObject| self.applied(object.tint) != object.tint;
        layer
            .chosen()
            .any(changes)
            .then(|| EditCommand::ReplaceObjects {
                layer: layer_id,
                objects: layer
                    .chosen()
                    .map(|object| PlacedObject {
                        tint: self.applied(object.tint),
                        ..object.clone()
                    })
                    .collect(),
            })
    }
}

/// O que a linha da tinta mostra para um ou mais objetos.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::ObjectTint;
///
/// let untinted = ObjectTint::single(None);
/// assert_eq!((untinted.percent, untinted.tinted), (Some(0.0), false));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectTint {
    /// A cor de todos; `None` sem tinta ou com cores diferentes.
    pub color: Option<Color>,
    /// Se as cores diferem (ter e não ter tinta conta).
    pub mixed_color: bool,
    /// A intensidade de todos em porcento (0 sem tinta); `None` se diferem.
    pub percent: Option<f32>,
    /// Se algum tem tinta.
    pub tinted: bool,
}

impl ObjectTint {
    /// A linha de um objeto só (o próximo).
    #[must_use]
    pub fn single(tint: Option<Tint>) -> Self {
        Self {
            color: tint.map(|tint| tint.color),
            mixed_color: false,
            percent: Some(percent(tint)),
            tinted: tint.is_some(),
        }
    }

    /// A linha dos selecionados.
    #[must_use]
    pub fn of(objects: &[PlacedObject]) -> Self {
        let first = Self::single(objects.first().and_then(|object| object.tint));
        objects.iter().skip(1).fold(first, |shown, object| {
            let next = Self::single(object.tint);
            let mixed_color = shown.mixed_color || shown.color != next.color;
            Self {
                color: shown.color.filter(|_| !mixed_color),
                mixed_color,
                percent: shown.percent.filter(|_| shown.percent == next.percent),
                tinted: shown.tinted || next.tinted,
            }
        })
    }
}

fn percent(tint: Option<Tint>) -> f32 {
    tint.map_or(0.0, |tint| (tint.strength.get() * 100.0).round())
}

#[cfg(test)]
mod tests;
