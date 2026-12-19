use daidalos_core::document::{BrushWidth, ObjectAssetId, Opening, Softness};

use super::*;

pub(super) fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

pub(super) fn uuid(number: u128) -> Uuid {
    Uuid::from_u128(1000 + number)
}

pub(super) fn group(number: u128) -> GroupId {
    GroupId::from_uuid(uuid(number))
}

pub(super) fn blank() -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    MapEditing::new(MapDocument::new(name))
}

pub(super) fn run(editing: &mut MapEditing, command: EditCommand) {
    editing.execute(command).expect("accepted command");
}

pub(super) fn centered(x: f32, y: f32) -> Placement {
    Placement::Centered {
        at: point(x, y),
        snap: true,
    }
}

pub(super) fn pasted(clipboard: &Clipboard, editing: &mut MapEditing, placement: Placement) {
    let ids = SequentialIdSource::default();
    let paste = paste(clipboard, editing, placement, &ids).expect("pasted");
    paste.apply(editing).expect("applied");
}

pub(super) fn copied(editing: &MapEditing) -> Clipboard {
    copy(editing).expect("copyable").expect("selection")
}

pub(super) fn object(number: u128, at: (f32, f32)) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(uuid(number)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid id"),
        },
        position: point(at.0, at.1),
        size: ObjectSize::new(1.0, 1.0).expect("valid size"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

/// Os objetos na camada de Objetos, ativa e todos selecionados.
pub(super) fn with_objects(objects: Vec<PlacedObject>) -> MapEditing {
    let mut editing = blank();
    let selected = objects.iter().map(|object| object.id).collect();
    let layer = LayerId::THIRD;
    run(&mut editing, EditCommand::AddObjects { layer, objects });
    editing.set_active_layer(layer);
    editing.select_objects(selected);
    editing
}

pub(super) fn square(number: u128, at: (f32, f32)) -> AreaFill {
    let rect = WorldRect::from_corners(point(at.0, at.1), point(at.0 + 2.0, at.1 + 2.0));
    let geometry = ShapeGeometry::rect(rect).expect("a rect with area");
    let fill = Some(Paint::Solid(Color::rgb(9, 9, 9)));
    AreaFill::new(ShapeId::from_uuid(uuid(number)), geometry, fill, None)
}

pub(super) fn eraser(at: (f32, f32)) -> BrushPath {
    let width = BrushWidth::new(0.5).expect("valid width");
    let softness = Softness::new(0.0).expect("valid softness");
    BrushPath::new(vec![point(at.0, at.1)], width, softness).expect("one point")
}

pub(super) fn with_shapes(shapes: Vec<AreaFill>) -> MapEditing {
    let mut editing = blank();
    let selected = shapes.iter().map(AreaFill::id).collect();
    for shape in shapes {
        let layer = LayerId::FIRST;
        run(&mut editing, EditCommand::AddShape { layer, shape });
    }
    editing.select(selected);
    editing
}

pub(super) fn door(number: u128, center: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(uuid(number)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::new(center).expect("valid fraction"),
        width: OpeningWidth::new(2.0).expect("valid width"),
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

/// Parede reta de `from` por `length` células para a direita.
pub(super) fn wall(number: u128, from: (f32, f32), length: f32, openings: Vec<Opening>) -> Wall {
    Wall::new(
        WallId::from_uuid(uuid(number)),
        vec![point(from.0, from.1), point(from.0 + length, from.1)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        openings,
    )
    .expect("valid wall")
}

/// As paredes na camada de Paredes, ativa e sem seleção.
pub(super) fn with_walls(walls: Vec<Wall>) -> MapEditing {
    let mut editing = blank();
    let layer = LayerId::SECOND;
    for wall in walls {
        run(&mut editing, EditCommand::AddWall { layer, wall });
    }
    editing.set_active_layer(layer);
    editing
}

pub(super) fn pick_walls(editing: &mut MapEditing, walls: &[u128], openings: &[u128]) {
    editing.select_walls(WallSelection {
        walls: walls.iter().map(|&n| WallId::from_uuid(uuid(n))).collect(),
        openings: openings
            .iter()
            .map(|&n| OpeningId::from_uuid(uuid(n)))
            .collect(),
    });
}

pub(super) fn light(number: u128, at: (f32, f32)) -> PointLight {
    PointLight {
        id: LightId::from_uuid(uuid(number)),
        position: point(at.0, at.1),
        source: LightSource::DEFAULT,
    }
}

pub(super) fn area(number: u128, at: (f32, f32)) -> LightArea {
    let rect = WorldRect::from_corners(point(at.0, at.1), point(at.0 + 2.0, at.1 + 2.0));
    LightArea {
        id: AreaId::from_uuid(uuid(number)),
        geometry: ShapeGeometry::rect(rect).expect("a rect with area"),
        effect: AreaEffect::MagicDarkness,
    }
}

pub(super) fn with_lighting() -> MapEditing {
    let mut editing = blank();
    let layer = LayerId::FOURTH;
    let lights = vec![light(1, (1.0, 1.0))];
    run(&mut editing, EditCommand::AddLights { layer, lights });
    let areas = vec![area(2, (3.0, 3.0))];
    run(&mut editing, EditCommand::AddAreas { layer, areas });
    editing.set_active_layer(layer);
    editing.select_lighting(LightingPick {
        lights: vec![LightId::from_uuid(uuid(1))],
        areas: vec![AreaId::from_uuid(uuid(2))],
    });
    editing
}

pub(super) fn note(number: u128, at: (f32, f32)) -> Note {
    Note {
        id: NoteId::from_uuid(uuid(number)),
        position: point(at.0, at.1),
        text: NoteText::default(),
        icon: NoteIcon::Note,
        color: Color::rgb(1, 2, 3),
    }
}

pub(super) fn with_note() -> MapEditing {
    let mut editing = blank();
    let layer = LayerId::FIFTH;
    let notes = vec![note(1, (2.0, 2.0))];
    run(&mut editing, EditCommand::AddNotes { layer, notes });
    editing.set_active_layer(layer);
    editing.select_note(NoteId::from_uuid(uuid(1)));
    editing
}

pub(super) fn extra_objects_layer(editing: &mut MapEditing, number: u128) -> LayerId {
    let id = LayerId::from_uuid(uuid(number));
    let name = daidalos_core::document::LayerName::new("Mais").expect("valid name");
    let layer = Layer::objects_layer(id, name);
    let index = editing.document().layers().len();
    run(editing, EditCommand::AddLayer { index, layer });
    id
}

pub(super) fn layer_of(editing: &MapEditing, id: LayerId) -> &Layer {
    editing.document().layer(id).expect("layer")
}

pub(super) fn positions(objects: &[PlacedObject]) -> Vec<(f32, f32)> {
    objects
        .iter()
        .map(|object| (object.position.x(), object.position.y()))
        .collect()
}
