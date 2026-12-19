//! O pincel de dispersão sem UI: os objetos marcados, os valores da barra e o
//! traço em curso. A prévia e o que o traço cria saem da mesma conta
//! (`scatter_along` do core, com a semente fixa do arraste).

use daidalos_core::document::{MapDocument, ObjectId, PlacedObject};
use daidalos_core::geometry::{ScatterPlacement, ScatterSettings, WorldPoint, scatter_along};

use crate::editor::frame::ObjectChoice;
use crate::editor::object_placing::off_walls;
use crate::editor::paint_settings::SizeStep;

mod sets;

/// Os valores da barra "Dispersão", sempre dentro das faixas dela.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::scatter_painting::ScatterBrush;
///
/// let brush = ScatterBrush::default().with_radius(99.0);
/// assert_eq!(brush.radius(), ScatterBrush::MAX_RADIUS);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScatterBrush {
    radius: f32,
    density: u8,
    scale_min: u16,
    scale_max: u16,
    random_rotation: bool,
}

impl Default for ScatterBrush {
    fn default() -> Self {
        Self {
            radius: 1.5,
            density: 3,
            scale_min: 60,
            scale_max: 110,
            random_rotation: true,
        }
    }
}

impl ScatterBrush {
    /// Menor raio, em células.
    pub const MIN_RADIUS: f32 = 0.5;
    /// Maior raio, em células.
    pub const MAX_RADIUS: f32 = 10.0;
    /// Maior densidade, em objetos por carimbo.
    pub const MAX_DENSITY: u8 = 10;
    /// Menor escala, em %.
    pub const MIN_SCALE: u16 = 10;
    /// Maior escala que a barra oferece, em %.
    pub const MAX_SCALE: u16 = 300;

    /// Raio em células.
    #[must_use]
    pub const fn radius(&self) -> f32 {
        self.radius
    }

    /// Objetos por carimbo.
    #[must_use]
    pub const fn density(&self) -> u8 {
        self.density
    }

    /// A faixa de escala em %, `(mínima, máxima)`.
    #[must_use]
    pub const fn scales(&self) -> (u16, u16) {
        (self.scale_min, self.scale_max)
    }

    /// Se cada objeto gira ao acaso.
    #[must_use]
    pub const fn random_rotation(&self) -> bool {
        self.random_rotation
    }

    /// Com outro raio, preso na faixa.
    #[must_use]
    pub fn with_radius(self, radius: f32) -> Self {
        let radius = radius.clamp(Self::MIN_RADIUS, Self::MAX_RADIUS);
        Self { radius, ..self }
    }

    /// Com o raio um passo de Shift+roda maior ou menor.
    #[must_use]
    pub(crate) fn stepped_radius(self, step: SizeStep) -> Self {
        let change = match step {
            SizeStep::Down => -0.5,
            SizeStep::Up => 0.5,
        };
        self.with_radius(self.radius + change)
    }

    /// Com outra densidade, presa na faixa.
    #[must_use]
    pub fn with_density(self, density: u8) -> Self {
        let density = density.clamp(1, Self::MAX_DENSITY);
        Self { density, ..self }
    }

    /// Com outra escala mínima; a máxima acompanha se ficaria abaixo.
    #[must_use]
    pub fn with_scale_min(self, percent: u16) -> Self {
        let scale_min = percent.clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        let scale_max = self.scale_max.max(scale_min);
        Self {
            scale_min,
            scale_max,
            ..self
        }
    }

    /// Com outra escala máxima; a mínima acompanha se ficaria acima.
    #[must_use]
    pub fn with_scale_max(self, percent: u16) -> Self {
        let scale_max = percent.clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        let scale_min = self.scale_min.min(scale_max);
        Self {
            scale_min,
            scale_max,
            ..self
        }
    }

    /// Liga ou desliga o giro ao acaso.
    #[must_use]
    pub fn with_random_rotation(self, random_rotation: bool) -> Self {
        Self {
            random_rotation,
            ..self
        }
    }

    fn settings(&self) -> Option<ScatterSettings> {
        let fraction = |percent: u16| f32::from(percent) / 100.0;
        let scales = fraction(self.scale_min)..=fraction(self.scale_max);
        ScatterSettings::new(self.radius, self.density, scales, self.random_rotation)
            .inspect_err(|error| tracing::warn!(%error, "scatter brush refused"))
            .ok()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Stroke {
    path: Vec<WorldPoint>,
    seed: u64,
}

impl Stroke {
    /// Por onde o cursor passou mais perto de `at`: o lado para onde a luz
    /// espalhada sobre uma parede vai.
    fn nearest(&self, at: WorldPoint) -> WorldPoint {
        let distance = |point: &WorldPoint| (point.x() - at.x()).hypot(point.y() - at.y());
        self.path
            .iter()
            .copied()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap_or(at)
    }
}

/// Os marcados, o pincel e o traço em curso.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::scatter_painting::ScatterPainting;
///
/// assert!(ScatterPainting::default().chosen().is_empty());
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScatterPainting {
    brush: ScatterBrush,
    chosen: Vec<ObjectChoice>,
    stroke: Option<Stroke>,
}

impl ScatterPainting {
    /// Os valores da barra.
    #[must_use]
    pub const fn brush(&self) -> ScatterBrush {
        self.brush
    }

    /// Troca os valores da barra.
    pub fn set_brush(&mut self, brush: ScatterBrush) {
        self.brush = brush;
    }

    /// Os objetos marcados, na ordem em que entraram.
    #[must_use]
    pub fn chosen(&self) -> &[ObjectChoice] {
        &self.chosen
    }

    /// Marca o objeto; marcado de novo, sai.
    pub fn toggle(&mut self, choice: ObjectChoice) {
        let before = self.chosen.len();
        self.chosen.retain(|marked| marked.asset != choice.asset);
        if self.chosen.len() == before {
            self.chosen.push(choice);
        }
    }

    /// Se há um arraste em curso.
    #[must_use]
    pub const fn is_painting(&self) -> bool {
        self.stroke.is_some()
    }

    /// Começa o arraste em `at`; sem objeto marcado, não começa.
    pub fn begin(&mut self, at: WorldPoint, seed: u64) {
        if self.chosen.is_empty() {
            return;
        }
        self.stroke = Some(Stroke {
            path: vec![at],
            seed,
        });
    }

    /// O cursor passou por `at`.
    pub fn extend(&mut self, at: WorldPoint) {
        let Some(stroke) = self.stroke.as_mut() else {
            return;
        };
        if stroke.path.last() != Some(&at) {
            stroke.path.push(at);
        }
    }

    /// Desiste do arraste; `false` sem arraste.
    pub fn cancel(&mut self) -> bool {
        self.stroke.take().is_some()
    }

    /// Termina o arraste e devolve o que ele cria, com os ids de `next_id`.
    pub fn finish(
        &mut self,
        document: &MapDocument,
        next_id: impl FnMut() -> ObjectId,
    ) -> Vec<PlacedObject> {
        let objects = self.objects(document, next_id);
        self.stroke = None;
        objects
    }

    /// O que o arraste criaria agora, com os ids de `next_id`.
    #[must_use]
    pub fn objects(
        &self,
        document: &MapDocument,
        mut next_id: impl FnMut() -> ObjectId,
    ) -> Vec<PlacedObject> {
        let (Some(stroke), Some(settings)) = (&self.stroke, self.brush.settings()) else {
            return Vec::new();
        };
        scatter_along(&stroke.path, &settings, self.chosen.len(), stroke.seed)
            .into_iter()
            .filter_map(|placement| self.placed(placement, next_id()))
            .map(|object| {
                let toward = stroke.nearest(object.position);
                off_walls(object, toward, document)
            })
            .collect()
    }

    fn placed(&self, placement: ScatterPlacement, id: ObjectId) -> Option<PlacedObject> {
        let choice = self.chosen.get(placement.choice)?;
        Some(PlacedObject {
            id,
            asset: choice.asset.clone(),
            position: placement.position,
            size: choice.size,
            rotation: placement.rotation,
            scale: placement.scale,
            flip_x: false,
            flip_y: false,
            light: choice.light,
            blocks_light: choice.blocks_light,
            tint: None,
            group: None,
        })
    }
}

#[cfg(test)]
mod tests;
