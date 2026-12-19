use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaEffect, AreaFill, AreaId, BrushPath, Color, DocumentName, GroupId, Layer, LayerId,
    LightArea, LightId, LightSource, MapDocument, Note, NoteIcon, NoteId, NoteText, ObjectId,
    ObjectRef, ObjectScale, ObjectSize, Opening, OpeningId, OpeningKind, OpeningSprite,
    OpeningWidth, Paint, PlacedObject, PointLight, Rotation, SegmentFraction, ShapeId, Wall,
    WallId, WallThickness,
};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
use uuid::Uuid;

use super::*;
use crate::test_support::SequentialIdSource;

mod fixtures;
mod pasting;
mod taking;

use fixtures::*;
