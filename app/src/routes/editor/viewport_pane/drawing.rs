//! O traço em curso (formas, parede, porta e janela) e o destino do que fica
//! pronto: um comando na camada ativa.

use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    LayerId, MapDocument, Opening, OpeningId, OpeningKind, Wall, WallError,
};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
use dioxus::prelude::*;
use uuid::Uuid;

use super::{DraftPointer, DrawPointer};
use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::frame::{ShapeStyle, WallStyle};
use crate::editor::map_editing::MapEditing;
use crate::editor::opening_placing::{OpeningChoice, OpeningDraft, OpeningPlacement};
use crate::editor::polygon_drawing::{PolygonDraft, PolygonStep};
use crate::editor::shape_drawing::{DragShapeDraft, DragShapeKind};
use crate::editor::tool::EditorTool;
use crate::editor::viewport::{DraftShape, DraftView};
use crate::editor::wall_drawing::{WallDraft, WallStep};
use crate::i18n::{MessageArg, Translator};
use crate::services::IdSource;

/// Um traço pronto para entrar no documento.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum Drawn {
    Shape(ShapeGeometry),
    Wall {
        points: Vec<WorldPoint>,
        closed: bool,
    },
    Opening(OpeningPlacement),
}

fn drawn_shape(step: PolygonStep) -> Option<Drawn> {
    match step {
        PolygonStep::Close(shape) => Some(Drawn::Shape(shape)),
        PolygonStep::Continue | PolygonStep::Invalid => None,
    }
}

fn drawn_wall(step: WallStep) -> Option<Drawn> {
    match step {
        WallStep::Close(points) => Some(Drawn::Wall {
            points,
            closed: true,
        }),
        WallStep::Finish(points) => Some(Drawn::Wall {
            points,
            closed: false,
        }),
        WallStep::Continue | WallStep::Invalid => None,
    }
}

/// A tecla foi do traço em curso, que pode ter ficado pronto.
pub(in super::super) struct KeyUse {
    pub(in super::super) drawn: Option<Drawn>,
}

/// O traço em curso: o arraste do retângulo/elipse, o polígono, a parede e o
/// ponto sob o cursor. Os sinais são `Copy`: os handlers levam a struct inteira.
#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct DrawingState {
    drag: Signal<Option<DragShapeDraft>>,
    polygon: Signal<PolygonDraft>,
    wall: Signal<WallDraft>,
    opening: Signal<OpeningDraft>,
    pointer: Signal<Option<DraftPointer>>,
}

const fn drag_kind(tool: EditorTool) -> Option<DragShapeKind> {
    match tool {
        EditorTool::Rectangle => Some(DragShapeKind::Rectangle),
        EditorTool::Ellipse => Some(DragShapeKind::Ellipse),
        EditorTool::Select
        | EditorTool::Hand
        | EditorTool::Brush
        | EditorTool::PaintCell
        | EditorTool::Eraser
        | EditorTool::Polygon
        | EditorTool::Wall
        | EditorTool::OpeningTool
        | EditorTool::ObjectTool
        | EditorTool::Scatter
        | EditorTool::Light
        | EditorTool::AreaLight
        | EditorTool::Note => None,
    }
}

/// A distância em pixels de tela de `at` ao primeiro ponto do traço; sem
/// ponto (ou fora do mundo), infinita.
fn distance_to_first(camera: Camera, points: &[WorldPoint], at: ScreenPoint) -> f32 {
    let first = points
        .first()
        .and_then(|first| camera.world_to_screen(*first).ok());
    first.map_or(f32::INFINITY, |first| {
        (first.x() - at.x()).hypot(first.y() - at.y())
    })
}

impl DrawingState {
    pub(in super::super) fn use_new() -> Self {
        Self {
            drag: use_signal(|| None),
            polygon: use_signal(PolygonDraft::default),
            wall: use_signal(WallDraft::default),
            opening: use_signal(OpeningDraft::default),
            pointer: use_signal(|| None),
        }
    }

    /// Desiste de qualquer traço (trocou a ferramenta ou a camada).
    pub(in super::super) fn cancel(mut self) {
        if self.drag.peek().is_some() {
            self.drag.set(None);
        }
        if self.polygon.peek().is_drawing() {
            self.polygon.write().escape();
        }
        if self.wall.peek().is_drawing() {
            self.wall.write().escape();
        }
        if *self.opening.peek() != OpeningDraft::Idle {
            self.opening.set(OpeningDraft::Idle);
        }
        if self.pointer.peek().is_some() {
            self.pointer.set(None);
        }
    }

    /// Enter, Backspace ou Esc com traço em curso; outra tecla → `None`.
    pub(in super::super) fn key(mut self, key: &Key) -> Option<KeyUse> {
        if *key == Key::Escape && self.drag.peek().is_some() {
            self.drag.set(None);
            return Some(KeyUse { drawn: None });
        }
        if *key == Key::Escape && self.opening.peek().is_dragging() {
            self.opening.set(OpeningDraft::Idle);
            return Some(KeyUse { drawn: None });
        }
        if self.wall.peek().is_drawing() {
            let step = self.wall.write().key(key)?;
            return Some(KeyUse {
                drawn: drawn_wall(step),
            });
        }
        if !self.polygon.peek().is_drawing() {
            return None;
        }
        let step = self.polygon.write().key(key)?;
        Some(KeyUse {
            drawn: drawn_shape(step),
        })
    }

    /// O botão esquerdo desceu em `at`: começa o arraste ou põe o ponto do
    /// polígono ou da parede; o que fechar volta pronto.
    pub(super) fn press(mut self, tool: EditorTool, mouse: DrawPointer) -> Option<Drawn> {
        let point = mouse.world()?;
        if let Some(kind) = drag_kind(tool) {
            self.drag.set(Some(DragShapeDraft::start(kind, point)));
            return None;
        }
        if tool == EditorTool::Wall {
            let distance = distance_to_first(mouse.camera, self.wall.peek().points(), mouse.at);
            return drawn_wall(self.wall.write().click(point, distance));
        }
        let distance = distance_to_first(mouse.camera, self.polygon.peek().points(), mouse.at);
        drawn_shape(self.polygon.write().click(point, distance))
    }

    /// O cursor foi a `mouse`: anota o ponto e estica o arraste (`square`,
    /// o Shift, = lado igual).
    pub(super) fn track(mut self, mouse: DrawPointer, square: bool) {
        let Some(point) = mouse.world() else {
            self.pointer.set(None);
            return;
        };
        self.pointer.set(Some(DraftPointer {
            point,
            snapped: mouse.snap,
        }));
        if let Some(drag) = self.drag.write().as_mut() {
            drag.update(point, square);
        }
    }

    /// O botão esquerdo subiu: a forma do arraste, se tem área, ou o vão.
    pub(super) fn release(mut self) -> Option<Drawn> {
        if self.opening.peek().is_dragging() {
            return self.opening.write().release().map(Drawn::Opening);
        }
        self.drag.take()?.finish().map(Drawn::Shape)
    }

    pub(super) fn double_click(mut self) -> Option<Drawn> {
        if self.wall.peek().is_drawing() {
            return drawn_wall(self.wall.write().finish());
        }
        if !self.polygon.peek().is_drawing() {
            return None;
        }
        drawn_shape(self.polygon.write().double_click())
    }

    /// O cursor saiu do viewport: o arraste e a cruz somem; os pontos ficam.
    pub(super) fn leave(mut self) {
        self.opening.set(OpeningDraft::Idle);
        self.drag.set(None);
        self.pointer.set(None);
    }

    /// O cursor da Porta/Janela sobre as paredes `walls`; com `press`, o
    /// botão desceu ali.
    pub(super) fn aim(mut self, walls: &[Wall], mouse: DrawPointer, press: bool) {
        let Some(point) = mouse.raw_world() else {
            return;
        };
        let mut opening = self.opening.write();
        opening.moved(walls, point, mouse.snap);
        if press {
            opening.press();
        }
    }

    /// A dica do rodapé da Porta/Janela: sem vão, mirando ou arrastando.
    pub(in super::super) fn opening_hint(
        self,
        translator: &Translator,
        kind: OpeningKind,
    ) -> String {
        let opening = self.opening.read();
        let key = match (opening.preview(), opening.is_dragging(), kind) {
            (None, _, OpeningKind::Door) => "editor-opening-hint-none-door",
            (None, _, OpeningKind::Window) => "editor-opening-hint-none-window",
            (Some(_), true, _) => "editor-opening-hint-dragging",
            (Some(_), false, OpeningKind::Door) => "editor-opening-hint-door",
            (Some(_), false, OpeningKind::Window) => "editor-opening-hint-window",
        };
        translator.tr(key)
    }

    /// O `map` a desenhar: sob o cursor da Porta/Janela, uma cópia com a
    /// abertura de `choice` já no lugar.
    pub(in super::super) fn previewed(
        self,
        map: Option<Rc<MapDocument>>,
        editing: Signal<Option<MapEditing>>,
        choice: OpeningChoice,
    ) -> Option<Rc<MapDocument>> {
        let placed = self.opening.read().placement();
        let layer = editing.read().as_ref().and_then(MapEditing::active_layer);
        let (Some(shown), Some(placed), Some(layer)) = (map.as_ref(), placed, layer) else {
            return map;
        };
        let walls = shown.layer(layer).map_or(&[][..], |layer| layer.walls());
        let ghost = choice.opening(OpeningId::from_uuid(Uuid::nil()), placed.span);
        let Some(wall) = with_placed(walls, placed, ghost) else {
            return map;
        };
        let mut document = MapDocument::clone(shown);
        let walls = vec![wall];
        let command = EditCommand::ReplaceWalls { layer, walls };
        if let Err(error) = command.apply(&mut document) {
            tracing::warn!(%error, "opening preview refused");
        }
        Some(Rc::new(document))
    }

    /// A prévia do vão; o arraste ganha o rótulo da largura.
    fn opening_view(self, translator: &Translator) -> Option<DraftShape> {
        let opening = self.opening.read();
        let preview = opening.preview()?;
        let label = opening.is_dragging().then(|| {
            let cells = MessageArg::from(preview.width);
            translator.tr_with("editor-opening-width", &[("cells", cells)])
        });
        Some(DraftShape::Opening { preview, label })
    }

    /// A prévia para o viewport; nada em traço e sem cruz → `None`.
    pub(super) fn view(self, translator: &Translator) -> Option<DraftView> {
        let pointer = *self.pointer.read();
        let polygon = self.polygon.read();
        let wall = self.wall.read();
        let cursor = pointer.map(|pointer| pointer.point);
        let shape = match *self.drag.read() {
            Some(drag) => drag.preview().map(DraftShape::Outline),
            None if polygon.is_drawing() => Some(DraftShape::Polygon {
                points: polygon.points().to_vec(),
                cursor,
            }),
            None if wall.is_drawing() => Some(DraftShape::Wall {
                points: wall.points().to_vec(),
                cursor,
            }),
            None => self.opening_view(translator),
        };
        let snap_cross = pointer
            .filter(|pointer| pointer.snapped)
            .map(|pointer| pointer.point);
        (shape.is_some() || snap_cross.is_some()).then_some(DraftView { shape, snap_cross })
    }
}

/// Executa na camada ativa o comando de um traço; a recusa do core fica no log
/// (o documento não muda).
fn execute_on_active(
    mut editing: Signal<Option<MapEditing>>,
    command: impl FnOnce(LayerId) -> EditCommand,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let Some(layer) = state.active_layer() else {
        return;
    };
    if let Err(error) = state.execute(command(layer)) {
        tracing::warn!(%error, "drawing refused");
    }
}

fn add_drawn_wall(editing: Signal<Option<MapEditing>>, wall: Result<Wall, WallError>) {
    match wall {
        Ok(wall) => execute_on_active(editing, |layer| EditCommand::AddWall { layer, wall }),
        Err(error) => tracing::warn!(%error, "drawn wall refused"),
    }
}

/// As paredes da camada ativa (nenhuma numa camada de Chão).
pub(super) fn active_walls(editing: Signal<Option<MapEditing>>) -> Vec<Wall> {
    let guard = editing.peek();
    let layer = guard
        .as_ref()
        .and_then(|state| state.document().layer(state.active_layer()?));
    layer.map_or_else(Vec::new, |layer| layer.walls().to_vec())
}

/// A parede do vão `placed` com `opening`; a recusa do core fica no log.
fn with_placed(walls: &[Wall], placed: OpeningPlacement, opening: Opening) -> Option<Wall> {
    let wall = walls.iter().find(|wall| wall.id() == placed.wall)?;
    wall.with_opening_added(opening)
        .inspect_err(|error| tracing::warn!(%error, "opening refused"))
        .ok()
}

/// Troca a parede pela mesma com o vão novo: um passo de undo.
fn add_opening(
    editing: Signal<Option<MapEditing>>,
    placed: OpeningPlacement,
    (id, choice): (OpeningId, OpeningChoice),
) {
    let opening = choice.opening(id, placed.span);
    let Some(wall) = with_placed(&active_walls(editing), placed, opening) else {
        return;
    };
    execute_on_active(editing, |layer| EditCommand::ReplaceWalls {
        layer,
        walls: vec![wall],
    });
}

/// O destino do traço pronto: o id vem da [`IdSource`] do contexto (sem
/// ela, o traço não entra e fica no log) e o estilo, de `shape`, `wall` ou
/// `opening`.
pub(in super::super) fn use_drawn_commit(
    editing: Signal<Option<MapEditing>>,
    shape: Signal<ShapeStyle>,
    wall: Signal<WallStyle>,
    opening: Signal<OpeningChoice>,
) -> EventHandler<Drawn> {
    let ids = try_use_context::<Arc<dyn IdSource>>();
    use_callback(move |drawn: Drawn| {
        let Some(ids) = ids.as_deref() else {
            tracing::warn!("no IdSource in the context: the drawing was not added");
            return;
        };
        match drawn {
            Drawn::Shape(geometry) => {
                let shape = shape.read().area_fill(ids.shape_id(), geometry);
                execute_on_active(editing, |layer| EditCommand::AddShape { layer, shape });
            }
            Drawn::Wall { points, closed } => {
                add_drawn_wall(editing, wall.read().wall(ids.wall_id(), points, closed));
            }
            Drawn::Opening(placed) => {
                add_opening(editing, placed, (ids.opening_id(), *opening.read()));
            }
        }
    })
}
