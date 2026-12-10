//! O Pincel, a Célula e a Borracha ligados à tela: o traço em curso com a
//! prévia, o cursor da ferramenta e, ao soltar, um comando só (um passo de
//! undo) na camada em que o traço começou.

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, BrushWidth, LayerId};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::DrawPointer;
use crate::editor::brush_stroke::BrushStroke;
use crate::editor::cell_painting::{CellStroke, square_bounds};
use crate::editor::erasing::EraserStroke;
use crate::editor::map_editing::MapEditing;
use crate::editor::paint_settings::{EraserMode, PaintSettings, PaintTool, SizeStep};
use crate::editor::viewport::{DraftShape, DraftView, PendingPaint};
use crate::services::IdSource;

/// O círculo da borracha em "Item inteiro", que não tem largura, em células.
const ITEM_CURSOR_CELLS: f32 = 0.25;

#[derive(Debug, Clone)]
enum Stroke {
    Brush(BrushStroke),
    Cell(CellStroke),
    /// `shapes`: os itens da camada como no começo do arraste.
    Eraser {
        stroke: EraserStroke,
        shapes: Vec<AreaFill>,
    },
}

impl Stroke {
    fn extend(&mut self, at: WorldPoint) {
        match self {
            Self::Brush(stroke) => stroke.extend(at),
            Self::Cell(stroke) => stroke.extend(at),
            Self::Eraser { stroke, shapes } => stroke.extend(at, shapes),
        }
    }

    /// O que o traço mudaria na camada `layer`.
    fn pending(&self, layer: LayerId) -> PendingPaint {
        let (shapes, removed) = match self {
            Self::Brush(stroke) => (vec![stroke.item()], Vec::new()),
            Self::Cell(stroke) => (vec![stroke.item()], Vec::new()),
            Self::Eraser { stroke, shapes } => {
                let erasure = stroke.preview(shapes);
                (erasure.replaced, erasure.removed)
            }
        };
        PendingPaint {
            layer,
            shapes,
            removed,
        }
    }

    fn command(self, layer: LayerId) -> Option<EditCommand> {
        match self {
            Self::Brush(stroke) => Some(stroke.finish(layer)),
            Self::Cell(stroke) => Some(stroke.finish(layer)),
            Self::Eraser { stroke, shapes } => stroke.finish(layer, &shapes),
        }
    }
}

/// Um traço em curso, com a ferramenta e a camada em que começou.
#[derive(Debug, Clone)]
struct InProgress {
    tool: PaintTool,
    layer: LayerId,
    stroke: Stroke,
}

fn begin(
    (tool, at): (PaintTool, WorldPoint),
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
            let shapes = state.document().layer(layer)?.shapes().to_vec();
            let stroke = EraserStroke::start(settings, at, &shapes);
            Stroke::Eraser { stroke, shapes }
        }
    };
    Some(InProgress {
        tool,
        layer,
        stroke,
    })
}

fn cursor_shape(tool: PaintTool, at: WorldPoint, settings: &PaintSettings) -> Option<DraftShape> {
    let width = match tool {
        PaintTool::Cell => {
            let square = square_bounds(at, settings.cell_size).ok()?;
            return Some(DraftShape::CellCursor(square));
        }
        PaintTool::Brush => settings.width,
        PaintTool::Eraser if settings.eraser_mode == EraserMode::Piece => settings.eraser_width,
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
    start: Callback<(PaintTool, WorldPoint)>,
    editing: Signal<Option<MapEditing>>,
}

impl PaintGestureState {
    /// Sem a `IdSource` no contexto, o traço não começa.
    pub(in super::super) fn use_new(editing: Signal<Option<MapEditing>>) -> Self {
        let settings = use_signal(PaintSettings::default);
        let mut current = use_signal(|| None);
        let ids = use_hook(try_consume_context::<Arc<dyn IdSource>>);
        let start = use_callback(move |(tool, at)| {
            let Some(ids) = ids.as_deref() else {
                tracing::warn!("no id source; nothing painted");
                return;
            };
            let guard = editing.peek();
            let Some(state) = guard.as_ref() else { return };
            current.set(begin((tool, at), &settings.peek(), state, ids));
        });
        Self {
            settings,
            current,
            cursor: use_signal(|| None),
            start,
            editing,
        }
    }

    pub(super) fn press(self, tool: PaintTool, mouse: DrawPointer) {
        if let Some(at) = mouse.raw_world() {
            self.start.call((tool, at));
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
            current.stroke.extend(at);
        }
    }

    /// O botão subiu: o traço entra no documento, se a ferramenta e a camada
    /// ainda são as dele.
    pub(super) fn release(mut self, paints: Option<PaintTool>) {
        if self.current.peek().is_none() {
            return;
        }
        let Some(done) = self.current.take() else {
            return;
        };
        let mut editing = self.editing;
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        if paints != Some(done.tool) || state.active_layer() != Some(done.layer) {
            return;
        }
        let Some(command) = done.stroke.command(done.layer) else {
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

    /// O traço em curso sobre o documento.
    pub(super) fn pending(self, paints: Option<PaintTool>) -> Option<PendingPaint> {
        let current = self.current.read();
        let current = current.as_ref().filter(|now| paints == Some(now.tool))?;
        Some(current.stroke.pending(current.layer))
    }

    /// O cursor da ferramenta `tool` onde o mouse está.
    pub(super) fn view(self, tool: PaintTool) -> Option<DraftView> {
        let at = (*self.cursor.read())?;
        let shape = cursor_shape(tool, at, &self.settings.read())?;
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

    /// Um `[` ou `]` com `tool` ativa.
    pub(in super::super) fn step(self, tool: PaintTool, step: SizeStep) {
        let next = self.settings.peek().stepped(tool, step);
        self.set_settings(next);
    }
}
