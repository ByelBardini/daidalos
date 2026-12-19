use daidalos_core::document::{
    AreaId, Color, DocumentName, GroupId, Layer, LayerContent, LayerName, LightArea, LightId,
    LightSource, MapDocument, Note, NoteIcon, NoteId, NoteText, ObjectAssetId, ObjectId, ObjectRef,
    ObjectScale, ObjectSize, PlacedObject, PointLight, Rotation, WallId,
};
use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldRect};
use uuid::Uuid;

use super::*;
use crate::editor::area_drawing::AreaBrush;
use crate::editor::erasing::LayerEraser;
use crate::editor::map_editing::MapEditing;
use crate::editor::paint_settings::PaintSettings;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn layer() -> LayerId {
    LayerId::from_uuid(Uuid::from_u128(99))
}

fn object(n: u128, x: f32, side: f32, group: Option<u128>) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(n)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid id"),
        },
        position: point(x, 2.0),
        size: ObjectSize::new(side, side).expect("valid size"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: group.map(|n| GroupId::from_uuid(Uuid::from_u128(n))),
    }
}

fn light_id(n: u128) -> LightId {
    LightId::from_uuid(Uuid::from_u128(n))
}

fn area_id(n: u128) -> AreaId {
    AreaId::from_uuid(Uuid::from_u128(n))
}

/// Uma luz em (2, 2), dentro de uma área de (1, 1) a (5, 4).
fn lit_room() -> LayerContent {
    let bounds = WorldRect::from_corners(point(1.0, 1.0), point(5.0, 4.0));
    let geometry = ShapeGeometry::rect(bounds).expect("has area");
    let area: LightArea = AreaBrush::default().area(area_id(2), geometry);
    let light = PointLight {
        id: light_id(1),
        position: point(2.0, 2.0),
        source: LightSource::DEFAULT,
    };
    LayerContent::Lighting {
        lights: vec![light],
        areas: vec![area],
    }
}

fn note(n: u128, x: f32) -> Note {
    Note {
        id: NoteId::from_uuid(Uuid::from_u128(n)),
        position: point(x, 2.0),
        text: NoteText::default(),
        icon: NoteIcon::Note,
        color: Color::rgb(1, 2, 3),
    }
}

fn dragged_at(zoom: f32, path: &[(f32, f32)], content: &LayerContent) -> Option<EditCommand> {
    let zoom = PixelsPerCell::new(zoom).expect("in range");
    let camera = Camera::new(point(0.0, 0.0), zoom);
    let first = point(path[0].0, path[0].1);
    let settings = PaintSettings::default();
    let mut eraser = LayerEraser::start(&settings, camera, first, content);
    for &(x, y) in &path[1..] {
        eraser.extend(camera, point(x, y));
    }
    eraser.command(layer(), || WallId::from_uuid(Uuid::nil()))
}

fn dragged(path: &[(f32, f32)], content: &LayerContent) -> Option<EditCommand> {
    dragged_at(70.0, path, content)
}

fn objects(objects: Vec<PlacedObject>) -> LayerContent {
    LayerContent::Objects { objects }
}

fn removes_objects(ids: &[u128]) -> EditCommand {
    let ids = ids
        .iter()
        .map(|&n| ObjectId::from_uuid(Uuid::from_u128(n)))
        .collect();
    EditCommand::RemoveObjects {
        layer: layer(),
        ids,
    }
}

#[test]
fn only_the_top_object_under_the_point_leaves_even_while_the_cursor_stays() {
    let stack = objects(vec![object(1, 2.0, 1.0, None), object(2, 2.0, 1.0, None)]);
    let path = [(2.0, 2.0), (2.2, 2.0), (2.0, 2.0)];
    assert_eq!(dragged(&path, &stack), Some(removes_objects(&[2])));
}

#[test]
fn a_grouped_object_leaves_without_its_group() {
    let grouped = objects(vec![
        object(1, 2.0, 1.0, Some(7)),
        object(2, 6.0, 1.0, Some(7)),
    ]);
    assert_eq!(
        dragged(&[(2.0, 2.0)], &grouped),
        Some(removes_objects(&[1]))
    );
}

#[test]
fn a_fast_drag_does_not_jump_over_a_small_object() {
    let small = objects(vec![object(1, 5.03, 0.25, None)]);
    let path = [(0.0, 2.0), (10.0, 2.0)];
    assert_eq!(dragged(&path, &small), Some(removes_objects(&[1])));
}

#[test]
fn the_light_leaves_before_the_area_under_it() {
    let command = dragged(&[(2.0, 2.0)], &lit_room());
    assert_eq!(
        command,
        Some(EditCommand::RemoveLights {
            layer: layer(),
            ids: vec![light_id(1)]
        })
    );
}

#[test]
fn light_and_area_touched_in_one_drag_leave_in_one_step_that_undoes() {
    let content = lit_room();
    let command = dragged(&[(2.0, 2.0), (4.0, 3.0)], &content).expect("both");
    let mut map = MapDocument::new(DocumentName::new("Cripta").expect("name"));
    let empty = Layer::lighting_layer(layer(), LayerName::new("Luz").expect("name"));
    let add = EditCommand::AddLayer {
        layer: empty,
        index: 1,
    };
    add.apply(&mut map).expect("adds the layer");
    let LayerContent::Lighting { lights, areas } = content else {
        unreachable!("lighting")
    };
    let layer_id = layer();
    let fill = [
        EditCommand::AddLights {
            layer: layer_id,
            lights,
        },
        EditCommand::AddAreas {
            layer: layer_id,
            areas,
        },
    ];
    for add in fill {
        add.apply(&mut map).expect("adds");
    }
    let mut editing = MapEditing::new(map);
    let before = editing.document().clone();
    editing.execute(command).expect("accepted");
    let after = editing.document().layer(layer_id).expect("lighting");
    assert!(after.lights().is_empty() && after.areas().is_empty());
    assert!(editing.undo().expect("undo"));
    assert_eq!(editing.document(), &before);
}

#[test]
fn only_the_top_note_pin_leaves() {
    let notes = LayerContent::Notes {
        notes: vec![note(1, 2.0), note(2, 2.1)],
    };
    let command = dragged(&[(2.05, 2.0)], &notes);
    assert_eq!(
        command,
        Some(EditCommand::RemoveNotes {
            layer: layer(),
            ids: vec![NoteId::from_uuid(Uuid::from_u128(2))]
        })
    );
}

#[test]
fn a_fast_drag_at_high_zoom_does_not_jump_over_a_pin() {
    // A 400 px por célula o pino tem 0,075 célula, menos que o passo de 0,125.
    let notes = LayerContent::Notes {
        notes: vec![note(1, 5.06)],
    };
    let command = dragged_at(400.0, &[(0.0, 2.0), (10.0, 2.0)], &notes);
    assert!(
        matches!(command, Some(EditCommand::RemoveNotes { .. })),
        "{command:?}"
    );
}

#[test]
fn dragging_over_nothing_gives_no_command() {
    let empty_spot = [(9.0, 9.0), (12.0, 9.0)];
    let contents = [
        objects(vec![object(1, 2.0, 1.0, None)]),
        lit_room(),
        LayerContent::Notes {
            notes: vec![note(1, 2.0)],
        },
    ];
    for content in contents {
        assert_eq!(dragged(&empty_spot, &content), None, "{content:?}");
    }
}
