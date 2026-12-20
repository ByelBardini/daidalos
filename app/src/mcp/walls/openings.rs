//! `edit_openings`: portas e janelas presas aos segmentos das paredes.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    LayerId, MapDocument, Opening, OpeningId, OpeningKind, OpeningSpan, OpeningSprite,
    OpeningWidth, Wall,
};
use daidalos_core::geometry::{WorldPoint, nearest_segment};
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use super::is_walls;
use crate::editor::opening_placing::{PlaceRefusal, place_width};
use crate::mcp::edit_session::{Draft, layer_id, parse_id};
use crate::mcp::failure::ToolFailure;
use crate::mcp::floor::point;
use crate::services::IdSource;

/// Até onde o ponto "pega" um segmento, em células: o alcance da ferramenta do app.
const REACH_CELLS: f32 = 0.5;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct EditOpenings {
    /// The map to edit.
    pub(super) map_id: String,
    /// Applied in order.
    pub(super) operations: Vec<OpeningOperation>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub(in crate::mcp) enum Kind {
    Door,
    Window,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub(in crate::mcp) enum Sprite {
    DoorWood,
    DoorReinforced,
    DoorDouble,
    DoorGrate,
    WindowGlass,
    WindowBars,
    WindowShutter,
}

/// O que se pode escolher numa abertura, nova ou já posta.
#[derive(Debug, Clone, Copy)]
struct Looks {
    sprite: Option<Sprite>,
    open: Option<bool>,
    flip_x: Option<bool>,
    flip_y: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::mcp) enum OpeningOperation {
    Add {
        /// Only this walls layer. Default: the nearest wall of any.
        layer_id: Option<String>,
        /// A map point on the wall.
        x: f32,
        y: f32,
        kind: Kind,
        /// Cells, 0.5 to 4. Default 1.
        width: Option<f32>,
        sprite: Option<Sprite>,
        /// Doors only: drawn open.
        open: Option<bool>,
        /// Mirrored along the wall.
        flip_x: Option<bool>,
        /// Mirrored across the wall.
        flip_y: Option<bool>,
    },
    /// Only the fields given change; the center stays.
    Change {
        opening_id: String,
        width: Option<f32>,
        sprite: Option<Sprite>,
        /// Doors only: drawn open.
        open: Option<bool>,
        /// Mirrored along the wall.
        flip_x: Option<bool>,
        /// Mirrored across the wall.
        flip_y: Option<bool>,
    },
    Remove {
        opening_id: String,
    },
}

impl From<Kind> for OpeningKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Door => Self::Door,
            Kind::Window => Self::Window,
        }
    }
}

impl From<Sprite> for OpeningSprite {
    fn from(sprite: Sprite) -> Self {
        match sprite {
            Sprite::DoorWood => Self::DoorWood,
            Sprite::DoorReinforced => Self::DoorReinforced,
            Sprite::DoorDouble => Self::DoorDouble,
            Sprite::DoorGrate => Self::DoorGrate,
            Sprite::WindowGlass => Self::WindowGlass,
            Sprite::WindowBars => Self::WindowBars,
            Sprite::WindowShutter => Self::WindowShutter,
        }
    }
}

impl Looks {
    fn dress(self, opening: &Opening) -> Opening {
        Opening {
            sprite: self.sprite.map_or(opening.sprite, OpeningSprite::from),
            open: self.open.unwrap_or(opening.open),
            flip_x: self.flip_x.unwrap_or(opening.flip_x),
            flip_y: self.flip_y.unwrap_or(opening.flip_y),
            ..opening.clone()
        }
    }
}

/// Aplica a operação; devolve o id da abertura criada, se criou uma.
pub(super) fn apply(
    draft: &mut Draft,
    operation: &OpeningOperation,
    ids: &dyn IdSource,
) -> Result<Option<OpeningId>, ToolFailure> {
    match operation {
        OpeningOperation::Add { .. } => return add(draft, operation, ids).map(Some),
        OpeningOperation::Change {
            opening_id,
            width,
            sprite,
            open,
            flip_x,
            flip_y,
        } => {
            let looks = Looks {
                sprite: *sprite,
                open: *open,
                flip_x: *flip_x,
                flip_y: *flip_y,
            };
            let (layer, wall, old) = found(draft.document(), opening_id)?;
            let new = looks.dress(&Opening {
                width: width_of(*width)?.unwrap_or(old.width),
                ..old.clone()
            });
            let wall = wall.with_opening_replaced(old.id, new);
            replace(draft, layer, wall.map_err(refused)?)?;
        }
        OpeningOperation::Remove { opening_id } => {
            let (layer, wall, old) = found(draft.document(), opening_id)?;
            let wall = wall.with_opening_removed(old.id);
            replace(draft, layer, wall.map_err(refused)?)?;
        }
    }
    Ok(None)
}

fn refused(error: impl std::fmt::Display) -> ToolFailure {
    ToolFailure::new(error.to_string())
}

fn width_of(value: Option<f32>) -> Result<Option<OpeningWidth>, ToolFailure> {
    value.map(OpeningWidth::new).transpose().map_err(refused)
}

fn replace(draft: &mut Draft, layer: LayerId, wall: Wall) -> Result<(), ToolFailure> {
    draft.apply(EditCommand::ReplaceWalls {
        layer,
        walls: vec![wall],
    })
}

fn add(
    draft: &mut Draft,
    operation: &OpeningOperation,
    ids: &dyn IdSource,
) -> Result<OpeningId, ToolFailure> {
    let OpeningOperation::Add {
        layer_id: wanted,
        x,
        y,
        kind,
        width,
        sprite,
        open,
        flip_x,
        flip_y,
    } = operation
    else {
        return Err(refused("expected an add operation"));
    };
    let at = point([*x, *y])?;
    let width = width_of(*width)?.unwrap_or(OpeningWidth::DEFAULT);
    let layer = nearest_layer(draft.document(), wanted.as_deref(), at)?;
    let (wall, span) = placed(draft.document(), layer, at, width)?;
    let looks = Looks {
        sprite: *sprite,
        open: *open,
        flip_x: *flip_x,
        flip_y: *flip_y,
    };
    let id = ids.opening_id();
    let opening = looks.dress(&span.into_opening(id, OpeningKind::from(*kind)));
    let wall = wall.with_opening_added(opening).map_err(refused)?;
    replace(draft, layer, wall)?;
    Ok(id)
}

/// A parede da camada sob o ponto e o vão encaixado nela.
fn placed(
    document: &MapDocument,
    layer: LayerId,
    at: WorldPoint,
    width: OpeningWidth,
) -> Result<(Wall, OpeningSpan), ToolFailure> {
    let walls = document.layer(layer).map_or(&[][..], |found| found.walls());
    let placement = place_width(walls, at, width, false).map_err(|why| no_place(why, at, width))?;
    let wall = walls.iter().find(|wall| wall.id() == placement.wall);
    let wall = wall.ok_or_else(|| no_place(PlaceRefusal::NoWall, at, width))?;
    Ok((wall.clone(), placement.span))
}

fn no_place(why: PlaceRefusal, at: WorldPoint, width: OpeningWidth) -> ToolFailure {
    let reason = match why {
        PlaceRefusal::NoWall => format!("expected a wall within {REACH_CELLS} cell of the point"),
        PlaceRefusal::NoRoom => format!(
            "expected room for a {} cell wide opening: the segment there is shorter or another \
             opening is in the way",
            width.get()
        ),
    };
    ToolFailure::invalid("point", &[at.x(), at.y()], &reason)
}

/// A camada de Paredes cujo segmento passa mais perto do ponto.
fn nearest_layer(
    document: &MapDocument,
    wanted: Option<&str>,
    at: WorldPoint,
) -> Result<LayerId, ToolFailure> {
    let wanted = wanted.map(layer_id).transpose()?;
    let near = document
        .layers()
        .iter()
        .filter(|layer| is_walls(layer.content()) && wanted.is_none_or(|id| layer.id() == id))
        .filter_map(|layer| {
            let hit = nearest_segment(layer.walls(), at, REACH_CELLS)?;
            Some((layer.id(), hit.distance))
        });
    let best = near.min_by(|one, other| one.1.total_cmp(&other.1));
    best.map(|(id, _)| id)
        .ok_or_else(|| no_place(PlaceRefusal::NoWall, at, OpeningWidth::DEFAULT))
}

fn found(document: &MapDocument, text: &str) -> Result<(LayerId, Wall, Opening), ToolFailure> {
    let id = OpeningId::from_uuid(parse_id("opening_id", text)?);
    let found = document.layers().iter().find_map(|layer| {
        layer.walls().iter().find_map(|wall| {
            let opening = wall.openings().iter().find(|opening| opening.id == id)?;
            Some((layer.id(), wall.clone(), opening.clone()))
        })
    });
    found.ok_or_else(|| {
        let reason = "not found, expected the id of a door or window of this map (see get_map)";
        ToolFailure::invalid("opening_id", &text, &reason)
    })
}
