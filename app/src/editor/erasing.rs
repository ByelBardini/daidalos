//! O arraste da Borracha, sem UI. [`LayerEraser`] escolhe pelo conteúdo da
//! camada: Chão (`floor`), Paredes (`walls`) e o que se pega um a um, como
//! objetos, luzes, áreas e notas (`markers`). Cada arraste dá um passo de undo.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, LayerContent, LayerId, WallId};
use daidalos_core::geometry::WorldPoint;

use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::paint_settings::PaintSettings;

mod floor;
mod markers;
#[cfg(test)]
mod tests;
mod walls;

pub use floor::{EraserStroke, Erasure};
use markers::MarkerEraser;
use walls::WallEraser;

/// Passo entre dois eventos, em células: metade do traço mais fino, para o
/// arraste rápido não saltar nenhum item.
const SAMPLE_STEP: f32 = 0.125;
/// Teto de amostras entre dois eventos (512 células no passo cheio).
const MAX_SAMPLES: usize = 4096;

/// Um arraste da Borracha na camada ativa, de qualquer tipo. Guarda o conteúdo
/// como estava no começo: o documento não muda no meio do arraste.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::Camera;
/// use daidalos_app::editor::erasing::LayerEraser;
/// use daidalos_app::editor::paint_settings::PaintSettings;
/// use daidalos_core::document::{LayerContent, LayerId, WallId};
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
/// use uuid::Uuid;
///
/// let at = WorldPoint::new(1.0, 1.0)?;
/// let camera = Camera::new(at, PixelsPerCell::DEFAULT);
/// let empty = LayerContent::Objects { objects: Vec::new() };
/// let eraser = LayerEraser::start(&PaintSettings::default(), camera, at, &empty);
/// let new_id = || WallId::from_uuid(Uuid::nil());
/// assert_eq!(eraser.command(LayerId::FIRST, new_id), None);
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone)]
pub struct LayerEraser(Target);

#[derive(Debug, Clone)]
enum Target {
    Floor {
        stroke: EraserStroke,
        shapes: Vec<AreaFill>,
    },
    Walls(WallEraser),
    Markers(MarkerEraser),
}

impl LayerEraser {
    /// O botão desceu em `at`, numa camada com `content`. O modo da barra vale
    /// no Chão e nas Paredes; nas outras sai um item por toque.
    #[must_use]
    pub fn start(
        settings: &PaintSettings,
        camera: Camera,
        at: WorldPoint,
        content: &LayerContent,
    ) -> Self {
        Self(match content {
            LayerContent::Floor { shapes } => Target::Floor {
                stroke: EraserStroke::start(settings, at, shapes),
                shapes: shapes.clone(),
            },
            LayerContent::Walls { walls } => {
                Target::Walls(WallEraser::start(settings, camera, at, walls))
            }
            LayerContent::Objects { .. }
            | LayerContent::Lighting { .. }
            | LayerContent::Notes { .. } => {
                Target::Markers(MarkerEraser::start(camera, at, content))
            }
        })
    }

    /// O cursor foi a `at`, visto pela `camera` de agora.
    pub fn extend(&mut self, camera: Camera, at: WorldPoint) {
        match &mut self.0 {
            Target::Floor { stroke, shapes } => stroke.extend(at, shapes),
            Target::Walls(eraser) => eraser.extend(camera, at),
            Target::Markers(eraser) => eraser.extend(camera, at),
        }
    }

    /// No Chão, o que sairia agora, para a prévia do viewport. `None` nas outras
    /// camadas, cuja prévia é o [`Self::command`] aplicado a um clone.
    #[must_use]
    pub fn floor_preview(&self) -> Option<Erasure> {
        match &self.0 {
            Target::Floor { stroke, shapes } => Some(stroke.preview(shapes)),
            Target::Walls(_) | Target::Markers(_) => None,
        }
    }

    /// O comando do arraste até aqui, ou `None` quando nada foi atingido.
    /// `new_id` só é chamado para os pedaços novos de uma parede cortada.
    #[must_use]
    pub fn command(&self, layer: LayerId, new_id: impl FnMut() -> WallId) -> Option<EditCommand> {
        match &self.0 {
            Target::Floor { stroke, shapes } => stroke.clone().finish(layer, shapes),
            Target::Walls(eraser) => eraser.command(layer, new_id),
            Target::Markers(eraser) => eraser.command(layer),
        }
    }
}

/// Os comandos do arraste como um passo de undo só; sem nenhum, `None`.
fn one_step<const N: usize>(commands: [Option<EditCommand>; N]) -> Option<EditCommand> {
    let mut commands: Vec<EditCommand> = commands.into_iter().flatten().collect();
    if commands.len() > 1 {
        return Some(EditCommand::Batch(commands));
    }
    commands.pop()
}

/// Os pontos de `from` (de fora) até `to` (incluído), a até `step` células.
fn samples(from: WorldPoint, to: WorldPoint, step: f32) -> impl Iterator<Item = WorldPoint> {
    let (dx, dy) = (to.x() - from.x(), to.y() - from.y());
    let pieces = (dx.hypot(dy) / step).ceil();
    std::iter::successors(Some(1.0_f32), |index| Some(index + 1.0))
        .take_while(move |&index| index < pieces)
        .take(MAX_SAMPLES)
        .filter_map(move |index| {
            let along = index / pieces;
            from.offset(dx * along, dy * along).ok()
        })
        .chain([to])
}

/// Quantas células `pixels` de tela cobrem perto de `at`; `None` fora da tela.
fn cells_across(camera: Camera, at: WorldPoint, pixels: f32) -> Option<f32> {
    let screen = camera.world_to_screen(at).ok()?;
    let edge = ScreenPoint::new(screen.x() + pixels, screen.y()).ok()?;
    let edge = camera.screen_to_world(edge).ok()?;
    Some(edge.x() - at.x())
}

/// O passo das amostras quando o alvo tem `reach` pixels na tela: no zoom alto
/// ele é menor que [`SAMPLE_STEP`].
fn step_for(camera: Camera, at: WorldPoint, reach: f32) -> f32 {
    cells_across(camera, at, reach)
        .filter(|cells| *cells > 0.0)
        .map_or(SAMPLE_STEP, |cells| cells.min(SAMPLE_STEP))
}
