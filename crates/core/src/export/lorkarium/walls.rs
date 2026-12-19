//! A lista `walls` do arquivo: os trechos das paredes, as portas e as janelas.

use serde::Serialize;

use super::clip::{CellPoint, Frame, hundredths};
use crate::document::{Layer, LayerId, MapDocument, Opening, OpeningKind, Wall};
use crate::geometry::{WorldPoint, opening_gap, wall_pieces};

/// Trecho mais curto que isto, em casas, não vai.
const SHORTEST: f64 = 0.01;
/// O maior número de pontos de um item do arquivo.
const MOST_POINTS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ItemKind {
    Wall,
    Grate,
    Door,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ItemShape {
    Line,
    Freehand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum DoorState {
    Closed,
    Open,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WallItem {
    pub(super) kind: ItemKind,
    pub(super) shape: ItemShape,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) points: Vec<CellPoint>,
    pub(super) door_state: Option<DoorState>,
}

impl WallItem {
    /// O item com a caixa dos pontos e os pontos relativos ao canto dela.
    fn new(kind: ItemKind, door_state: Option<DoorState>, points: &[CellPoint]) -> Self {
        let (min, max) = bounds(points);
        let relative =
            |point: &CellPoint| [hundredths(point[0] - min[0]), hundredths(point[1] - min[1])];
        Self {
            kind,
            shape: if points.len() == 2 {
                ItemShape::Line
            } else {
                ItemShape::Freehand
            },
            x: min[0],
            y: min[1],
            width: hundredths(max[0] - min[0]),
            height: hundredths(max[1] - min[1]),
            points: points.iter().map(relative).collect(),
            door_state,
        }
    }

    /// Quantos segmentos o item tem.
    pub(super) fn segments(&self) -> usize {
        self.points.len().saturating_sub(1)
    }
}

/// O menor e o maior canto da caixa dos pontos.
fn bounds(points: &[CellPoint]) -> (CellPoint, CellPoint) {
    let start = ([f64::MAX; 2], [f64::MIN; 2]);
    points.iter().fold(start, |(min, max), point| {
        (
            [min[0].min(point[0]), min[1].min(point[1])],
            [max[0].max(point[0]), max[1].max(point[1])],
        )
    })
}

/// Os itens das paredes das camadas escolhidas, na ordem do desenho.
pub(super) fn wall_items(map: &MapDocument, chosen: &[LayerId], frame: Frame) -> Vec<WallItem> {
    let layers = map.layers().iter();
    layers
        .filter(|layer| chosen.contains(&layer.id()))
        .flat_map(Layer::walls)
        .flat_map(|wall| items_of(wall, frame))
        .collect()
}

fn items_of(wall: &Wall, frame: Frame) -> Vec<WallItem> {
    let solid = wall_pieces(wall).into_iter().flat_map(|piece| {
        let pieces = fitted(&piece, frame);
        pieces.into_iter().flat_map(|points| solid_items(&points))
    });
    let openings = wall
        .openings()
        .iter()
        .flat_map(|opening| opening_items(wall, opening, frame));
    solid.chain(openings).collect()
}

/// Os pedaços de `piece` dentro da área, já com duas casas.
fn fitted(piece: &[WorldPoint], frame: Frame) -> Vec<Vec<CellPoint>> {
    let local: Vec<CellPoint> = piece.iter().map(|&point| frame.local(point)).collect();
    let clipped = frame.clip(&local).into_iter();
    clipped
        .filter(|points| length(points) >= SHORTEST)
        .map(rounded)
        .filter(|points| points.len() >= 2)
        .collect()
}

fn length(points: &[CellPoint]) -> f64 {
    let steps = points.windows(2);
    steps
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum()
}

fn rounded(points: Vec<CellPoint>) -> Vec<CellPoint> {
    let mut rounded: Vec<CellPoint> = points
        .into_iter()
        .map(|point| [hundredths(point[0]), hundredths(point[1])])
        .collect();
    rounded.dedup();
    rounded
}

/// Um item, ou vários emendados pela ponta quando os pontos passam do teto.
fn solid_items(points: &[CellPoint]) -> Vec<WallItem> {
    let mut items = Vec::new();
    let mut start = 0;
    while start + 1 < points.len() {
        let end = points.len().min(start + MOST_POINTS);
        items.push(WallItem::new(ItemKind::Wall, None, &points[start..end]));
        start = end - 1;
    }
    items
}

fn opening_items(wall: &Wall, opening: &Opening, frame: Frame) -> Vec<WallItem> {
    let Some((from, to)) = opening_gap(wall, opening) else {
        return Vec::new();
    };
    let (kind, state) = match opening.kind {
        OpeningKind::Window => (ItemKind::Grate, None),
        OpeningKind::Door if opening.open => (ItemKind::Door, Some(DoorState::Open)),
        OpeningKind::Door => (ItemKind::Door, Some(DoorState::Closed)),
    };
    let pieces = fitted(&[from, to], frame).into_iter();
    pieces
        .map(|points| WallItem::new(kind, state, &points))
        .collect()
}

#[cfg(test)]
mod tests;
