//! O Pincel, a Célula e a Borracha ligados à tela: o traço em curso com a
//! prévia, o cursor da ferramenta e, ao soltar, um comando só (um passo de
//! undo) na camada em que o traço começou. A prévia do Chão vai ao viewport
//! como `PendingPaint`; a da Borracha nas outras camadas é o documento com o
//! comando aplicado num clone.

use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{BrushWidth, LayerId, MapDocument, WallId};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;
use uuid::Uuid;

use super::DrawPointer;
use crate::editor::brush_stroke::BrushStroke;
use crate::editor::camera::Camera;
use crate::editor::cell_painting::{CellStroke, square_bounds};
use crate::editor::erasing::LayerEraser;
use crate::editor::frame::eraser_has_modes;
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::editor::paint_settings::{EraserMode, PaintSettings, PaintTool, SizeStep};
use crate::editor::viewport::{DraftShape, DraftView, PendingPaint};
use crate::services::IdSource;

/// O círculo da borracha sem largura ("Item inteiro" e as camadas de um item
/// por toque), em células.
const ITEM_CURSOR_CELLS: f32 = 0.25;

#[derive(Debug, Clone)]
enum Stroke {
    Brush(BrushStroke),
    Cell(CellStroke),
    /// Guarda o conteúdo da camada como no começo do arraste.
    Eraser(LayerEraser),
}

impl Stroke {
    fn extend(&mut self, camera: Camera, at: WorldPoint) {
        match self {
            Self::Brush(stroke) => stroke.extend(at),
            Self::Cell(stroke) => stroke.extend(at),
            Self::Eraser(eraser) => eraser.extend(camera, at),
        }
    }

    /// O que o traço mudaria nos itens do Chão `layer`; `None` na Borracha das
    /// outras camadas.
    fn pending(&self, layer: LayerId) -> Option<PendingPaint> {
        let (shapes, removed) = match self {
            Self::Brush(stroke) => (vec![stroke.item()], Vec::new()),
            Self::Cell(stroke) => (vec![stroke.item()], Vec::new()),
            Self::Eraser(eraser) => {
                let erasure = eraser.floor_preview()?;
                (erasure.replaced, erasure.removed)
            }
        };
        Some(PendingPaint {
            layer,
            shapes,
            removed,
        })
    }

    fn command(self, layer: LayerId, new_id: impl FnMut() -> WallId) -> Option<EditCommand> {
        match self {
            Self::Brush(stroke) => Some(stroke.finish(layer)),
            Self::Cell(stroke) => Some(stroke.finish(layer)),
            Self::Eraser(eraser) => eraser.command(layer, new_id),
        }
    }
}

/// Ids provisórios para os pedaços de parede da prévia: contados de trás para
/// a frente, sem gastar a `IdSource` a cada render.
fn preview_wall_ids() -> impl FnMut() -> WallId {
    let mut next = u128::MAX;
    move || {
        next -= 1;
        WallId::from_uuid(Uuid::from_u128(next))
    }
}

/// O documento como ficaria se a Borracha soltasse agora, fora do Chão. `None`
/// sem nada atingido ou com a prévia recusada pelo core.
fn erased(document: &MapDocument, current: &InProgress) -> Option<MapDocument> {
    let Stroke::Eraser(eraser) = &current.stroke else {
        return None;
    };
    if eraser.floor_preview().is_some() {
        return None;
    }
    let command = eraser.command(current.layer, preview_wall_ids())?;
    let mut copy = document.clone();
    command
        .apply(&mut copy)
        .inspect_err(|error| tracing::warn!(%error, "erasing preview refused"))
        .ok()?;
    Some(copy)
}

/// O tipo da camada ativa; sem mapa ou sem camada, o Chão.
fn active_kind(state: Option<&MapEditing>) -> LayerKind {
    state
        .and_then(|state| state.document().layer(state.active_layer()?))
        .map_or(LayerKind::Floor, LayerKind::of)
}

/// Um traço em curso, com a ferramenta e a camada em que começou.
#[derive(Debug, Clone)]
struct InProgress {
    tool: PaintTool,
    layer: LayerId,
    stroke: Stroke,
}

fn begin(
    (tool, camera, at): (PaintTool, Camera, WorldPoint),
    settings: &PaintSettings,
    state: &MapEditing,
    ids: &dyn IdSource,
) -> Option<InProgress> {
    let layer = state.active_layer()?;
    let stroke = match tool {
        PaintTool::Brush => Stroke::Brush(BrushStroke::start(ids.shape_id(), settings, at)),
        PaintTool::Cell => Stroke::Cell(
            CellStroke::start(ids.shape_id(), settings, at)
                .inspect_err(|error| tracing::warn!(%error, "cell stroke outside the world"))
                .ok()?,
        ),
        PaintTool::Eraser => {
            let content = state.document().layer(layer)?.content();
            Stroke::Eraser(LayerEraser::start(settings, camera, at, content))
        }
    };
    Some(InProgress {
        tool,
        layer,
        stroke,
    })
}

/// O cursor em `at`: na Borracha, a largura onde há modos e o por onde passa;
/// senão o círculo pequeno.
fn cursor_shape(
    (tool, layer): (PaintTool, LayerKind),
    at: WorldPoint,
    settings: &PaintSettings,
) -> Option<DraftShape> {
    let by_width = eraser_has_modes(layer) && settings.eraser_mode == EraserMode::Piece;
    let width = match tool {
        PaintTool::Cell => {
            let square = square_bounds(at, settings.cell_size).ok()?;
            return Some(DraftShape::CellCursor(square));
        }
        PaintTool::Brush => settings.width,
        PaintTool::Eraser if by_width => settings.eraser_width,
        PaintTool::Eraser => BrushWidth::new(ITEM_CURSOR_CELLS).ok()?,
    };
    Some(DraftShape::BrushCursor { center: at, width })
}

/// Os valores das barras, o traço em curso e o ponto sob o cursor. Os métodos
/// que recebem `paints` (a ferramenta de pintura que pode agir agora) desistem
/// do traço que começou com outra.
#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct PaintGestureState {
    settings: Signal<PaintSettings>,
    current: Signal<Option<InProgress>>,
    cursor: Signal<Option<WorldPoint>>,
    start: Callback<(PaintTool, Camera, WorldPoint)>,
    ids: Signal<Option<Arc<dyn IdSource>>>,
    editing: Signal<Option<MapEditing>>,
}

impl PaintGestureState {
    /// Sem a `IdSource` no contexto, o traço não começa.
    pub(in super::super) fn use_new(editing: Signal<Option<MapEditing>>) -> Self {
        let settings = use_signal(PaintSettings::default);
        let mut current = use_signal(|| None);
        let ids = use_signal(try_consume_context::<Arc<dyn IdSource>>);
        let start = use_callback(move |press| {
            let Some(ids) = ids.peek().clone() else {
                tracing::warn!("no id source; nothing painted");
                return;
            };
            let guard = editing.peek();
            let Some(state) = guard.as_ref() else { return };
            current.set(begin(press, &settings.peek(), state, ids.as_ref()));
        });
        Self {
            settings,
            current,
            cursor: use_signal(|| None),
            start,
            ids,
            editing,
        }
    }

    pub(super) fn press(self, tool: PaintTool, mouse: DrawPointer) {
        if let Some(at) = mouse.raw_world() {
            self.start.call((tool, mouse.camera, at));
        }
    }

    /// O cursor foi a `mouse`; com `extends` (a vista não está sendo
    /// arrastada), o traço em curso vai junto.
    pub(super) fn track(mut self, mouse: DrawPointer, extends: bool) {
        let at = mouse.raw_world();
        self.cursor.set(at);
        let Some(at) = at.filter(|_| extends && self.current.peek().is_some()) else {
            return;
        };
        if let Some(current) = self.current.write().as_mut() {
            current.stroke.extend(mouse.camera, at);
        }
    }

    /// O botão subiu: o traço entra no documento, se a ferramenta e a camada
    /// ainda são as dele.
    pub(super) fn release(mut self, paints: Option<PaintTool>) {
        if self.current.peek().is_none() {
            return;
        }
        let (Some(done), Some(ids)) = (self.current.take(), self.ids.peek().clone()) else {
            return;
        };
        let mut editing = self.editing;
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        if paints != Some(done.tool) || state.active_layer() != Some(done.layer) {
            return;
        }
        let Some(command) = done.stroke.command(done.layer, || ids.wall_id()) else {
            return;
        };
        if let Err(error) = state.execute(command) {
            tracing::warn!(%error, "painting refused");
        }
    }

    /// O cursor saiu do viewport: o que foi pintado fica.
    pub(super) fn leave(mut self, paints: Option<PaintTool>) {
        self.release(paints);
        if self.cursor.peek().is_some() {
            self.cursor.set(None);
        }
    }

    /// Desiste do traço; `false` sem traço.
    pub(in super::super) fn cancel(mut self) -> bool {
        let painting = self.current.peek().is_some();
        if painting {
            self.current.set(None);
        }
        painting
    }

    /// O traço em curso sobre os itens do Chão.
    pub(super) fn pending(self, paints: Option<PaintTool>) -> Option<PendingPaint> {
        let current = self.current.read();
        let current = current.as_ref().filter(|now| paints == Some(now.tool))?;
        current.stroke.pending(current.layer)
    }

    /// `document` com a prévia da Borracha fora do Chão; sem ela, como veio.
    pub(super) fn previewed(
        self,
        document: Option<Rc<MapDocument>>,
        paints: Option<PaintTool>,
    ) -> Option<Rc<MapDocument>> {
        let current = self.current.read();
        let current = current.as_ref().filter(|now| paints == Some(now.tool));
        let preview = document
            .as_deref()
            .zip(current)
            .and_then(|(document, current)| erased(document, current));
        preview.map(Rc::new).or(document)
    }

    /// O tipo da camada ativa, que a barra, a dica e o cursor da Borracha seguem.
    pub(in super::super) fn layer_kind(self) -> LayerKind {
        active_kind(self.editing.read().as_ref())
    }

    /// O cursor da ferramenta `tool` onde o mouse está.
    pub(super) fn view(self, tool: PaintTool) -> Option<DraftView> {
        let at = (*self.cursor.read())?;
        let shape = cursor_shape((tool, self.layer_kind()), at, &self.settings.read())?;
        Some(DraftView {
            shape: Some(shape),
            snap_cross: None,
        })
    }

    /// Os valores das barras.
    pub(in super::super) fn settings(self) -> PaintSettings {
        self.settings.read().clone()
    }

    pub(in super::super) fn set_settings(mut self, settings: PaintSettings) {
        self.settings.set(settings);
    }

    /// Um `[` ou `]` com `tool` ativa; a Borracha sem largura na camada não
    /// muda nada.
    pub(in super::super) fn step(self, tool: PaintTool, step: SizeStep) {
        let kind = active_kind(self.editing.peek().as_ref());
        if tool == PaintTool::Eraser && !eraser_has_modes(kind) {
            return;
        }
        let next = self.settings.peek().stepped(tool, step);
        self.set_settings(next);
    }
}
