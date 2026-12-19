use daidalos_core::document::{AreaFill, Color, DocumentName, Layer, LayerName, Paint};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};

use super::*;
use crate::services::IdSource;
use crate::test_support::SequentialIdSource;

fn crypt() -> MapEditing {
    MapEditing::new(MapDocument::new(DocumentName::new("Cripta").unwrap()))
}

fn square(ids: &SequentialIdSource) -> AreaFill {
    let corner = |at: f32| WorldPoint::new(at, at).unwrap();
    let bounds = WorldRect::from_corners(corner(0.0), corner(2.0));
    let geometry = ShapeGeometry::rect(bounds).unwrap();
    AreaFill::new(
        ids.shape_id(),
        geometry,
        Some(Paint::Solid(Color::rgb(90, 80, 70))),
        None,
    )
}

fn add_square(editing: &mut MapEditing, ids: &SequentialIdSource) -> ShapeId {
    let shape = square(ids);
    let id = shape.id();
    let layer = editing.active_layer().unwrap();
    editing
        .execute(EditCommand::AddShape { layer, shape })
        .unwrap();
    id
}

fn add_layer(editing: &mut MapEditing, ids: &SequentialIdSource, name: &str) -> LayerId {
    let layer = Layer::floor(ids.layer_id(), LayerName::new(name).unwrap());
    let id = layer.id();
    let index = editing.document().layers().len();
    editing
        .execute(EditCommand::AddLayer { layer, index })
        .unwrap();
    id
}

/// Três camadas, de baixo para cima: Chão, Meio, Topo; a ativa é Meio.
fn three_layers_middle_active(ids: &SequentialIdSource) -> (MapEditing, LayerId) {
    let mut editing = floor_only();
    let middle = add_layer(&mut editing, ids, "Meio");
    add_layer(&mut editing, ids, "Topo");
    editing.set_active_layer(middle);
    (editing, middle)
}

/// O mapa de uma camada só (o Chão), como era antes das outras camadas.
fn floor_only() -> MapEditing {
    let mut editing = crypt();
    for id in [
        LayerId::SECOND,
        LayerId::THIRD,
        LayerId::FOURTH,
        LayerId::FIFTH,
    ] {
        editing.execute(EditCommand::RemoveLayer { id }).unwrap();
    }
    MapEditing::new(editing.document().clone())
}

fn walls_layer(ids: &SequentialIdSource, name: &str) -> Layer {
    Layer::walls_layer(ids.layer_id(), LayerName::new(name).unwrap())
}

fn chao() -> LayerName {
    LayerName::new("Chão").unwrap()
}

#[test]
fn new_document_starts_on_the_floor_layer_with_nothing_to_undo() {
    let editing = crypt();
    assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
    assert_eq!(editing.selection(), Vec::<ShapeId>::new());
    assert_eq!(editing.revision(), 0);
    assert!(!editing.can_undo() && !editing.can_redo());
    assert_eq!(editing.active_layer_block(), None);
}

#[test]
fn new_document_with_several_layers_activates_the_top_one() {
    let ids = SequentialIdSource::default();
    let (built, _) = three_layers_middle_active(&ids);
    let reopened = MapEditing::new(built.document().clone());
    let top = built.document().layers()[2].id();
    assert_eq!(reopened.active_layer(), Some(top));
}

#[test]
fn add_shape_then_undo_then_redo_counts_each_change() {
    let ids = SequentialIdSource::default();
    let mut editing = crypt();
    let shape = add_square(&mut editing, &ids);
    assert_eq!(editing.revision(), 1);
    assert!(editing.can_undo());
    assert!(editing.undo().unwrap());
    assert_eq!(editing.revision(), 2);
    assert_eq!(
        editing.document().layers()[0].shapes(),
        Vec::<AreaFill>::new()
    );
    assert!(editing.redo().unwrap());
    assert_eq!(editing.revision(), 3);
    assert_eq!(editing.document().layers()[0].shapes()[0].id(), shape);
}

#[test]
fn undo_and_redo_without_steps_keep_the_revision() {
    let mut editing = crypt();
    assert!(!editing.undo().unwrap());
    assert!(!editing.redo().unwrap());
    assert_eq!(editing.revision(), 0);
}

#[test]
fn removing_one_of_two_selected_shapes_keeps_the_other_selected() {
    let ids = SequentialIdSource::default();
    let mut editing = crypt();
    let first = add_square(&mut editing, &ids);
    let second = add_square(&mut editing, &ids);
    editing.select(vec![first, second]);
    let remove = EditCommand::RemoveShapes {
        layer: LayerId::FIRST,
        ids: vec![first],
    };
    editing.execute(remove).unwrap();
    assert_eq!(editing.selection(), [second]);
}

#[test]
fn removing_the_active_middle_layer_activates_the_one_below() {
    let ids = SequentialIdSource::default();
    let (mut editing, middle) = three_layers_middle_active(&ids);
    editing
        .execute(EditCommand::RemoveLayer { id: middle })
        .unwrap();
    assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
}

#[test]
fn removing_the_active_bottom_layer_activates_the_one_above() {
    let ids = SequentialIdSource::default();
    let (mut editing, middle) = three_layers_middle_active(&ids);
    editing.set_active_layer(LayerId::FIRST);
    let remove = EditCommand::RemoveLayer { id: LayerId::FIRST };
    editing.execute(remove).unwrap();
    assert_eq!(editing.active_layer(), Some(middle));
}

#[test]
fn removing_the_only_layer_leaves_no_active_layer_and_blocks_drawing() {
    let ids = SequentialIdSource::default();
    let mut editing = floor_only();
    let shape = add_square(&mut editing, &ids);
    editing.select(vec![shape]);
    let remove = EditCommand::RemoveLayer { id: LayerId::FIRST };
    editing.execute(remove).unwrap();
    assert_eq!(editing.active_layer(), None);
    assert_eq!(editing.selection(), Vec::<ShapeId>::new());
    assert_eq!(editing.active_layer_block(), Some(LayerBlock::NoLayer));
}

#[test]
fn undoing_a_layer_removal_brings_it_back_without_changing_the_active_layer() {
    let ids = SequentialIdSource::default();
    let (mut editing, middle) = three_layers_middle_active(&ids);
    editing
        .execute(EditCommand::RemoveLayer { id: middle })
        .unwrap();
    assert!(editing.undo().unwrap());
    assert!(editing.document().layer(middle).is_some());
    assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
}

#[test]
fn undoing_the_removal_of_the_only_layer_activates_it_again() {
    let mut editing = floor_only();
    let remove = EditCommand::RemoveLayer { id: LayerId::FIRST };
    editing.execute(remove).unwrap();
    assert!(editing.undo().unwrap());
    assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
}

#[test]
fn locked_active_layer_blocks_with_its_name() {
    let mut editing = crypt();
    let lock = EditCommand::SetLayerLocked {
        id: LayerId::FIRST,
        locked: true,
    };
    editing.execute(lock).unwrap();
    let expected = LayerBlock::Locked { name: chao() };
    assert_eq!(editing.active_layer_block(), Some(expected));
}

#[test]
fn hidden_active_layer_blocks_with_its_name() {
    let mut editing = crypt();
    let hide = EditCommand::SetLayerVisible {
        id: LayerId::FIRST,
        visible: false,
    };
    editing.execute(hide).unwrap();
    let expected = LayerBlock::Hidden { name: chao() };
    assert_eq!(editing.active_layer_block(), Some(expected));
}

#[test]
fn locked_wins_over_hidden() {
    let mut editing = crypt();
    let id = LayerId::FIRST;
    let both = EditCommand::Batch(vec![
        EditCommand::SetLayerVisible { id, visible: false },
        EditCommand::SetLayerLocked { id, locked: true },
    ]);
    editing.execute(both).unwrap();
    let expected = LayerBlock::Locked { name: chao() };
    assert_eq!(editing.active_layer_block(), Some(expected));
}

#[test]
fn select_ignores_shapes_of_other_layers_and_repeated_ids() {
    let ids = SequentialIdSource::default();
    let mut editing = crypt();
    let below = add_square(&mut editing, &ids);
    let top = add_layer(&mut editing, &ids, "Topo");
    editing.set_active_layer(top);
    let here = add_square(&mut editing, &ids);
    editing.select(vec![below, here, here]);
    assert_eq!(editing.selection(), [here]);
}

#[test]
fn set_active_layer_clears_the_selection() {
    let ids = SequentialIdSource::default();
    let mut editing = crypt();
    let shape = add_square(&mut editing, &ids);
    let top = add_layer(&mut editing, &ids, "Topo");
    editing.set_active_layer(LayerId::FIRST);
    editing.select(vec![shape]);
    editing.set_active_layer(top);
    assert_eq!(editing.active_layer(), Some(top));
    assert_eq!(editing.selection(), Vec::<ShapeId>::new());
}

#[test]
fn set_active_layer_with_unknown_id_changes_nothing() {
    let ids = SequentialIdSource::default();
    let mut editing = crypt();
    let shape = add_square(&mut editing, &ids);
    editing.select(vec![shape]);
    editing.set_active_layer(ids.layer_id());
    assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
    assert_eq!(editing.selection(), [shape]);
}

#[test]
fn clear_selection_empties_it() {
    let ids = SequentialIdSource::default();
    let mut editing = crypt();
    let shape = add_square(&mut editing, &ids);
    editing.select(vec![shape]);
    editing.clear_selection();
    assert_eq!(editing.selection(), Vec::<ShapeId>::new());
}

#[test]
fn refused_command_keeps_revision_and_history() {
    let ids = SequentialIdSource::default();
    let mut editing = crypt();
    let lock = EditCommand::SetLayerLocked {
        id: LayerId::FIRST,
        locked: true,
    };
    editing.execute(lock).unwrap();
    let before = editing.clone();
    let shape = square(&ids);
    let refused = editing.execute(EditCommand::AddShape {
        layer: LayerId::FIRST,
        shape,
    });
    assert_eq!(
        refused,
        Err(CommandError::LayerLocked { id: LayerId::FIRST })
    );
    assert_eq!(editing, before);
    assert_eq!(editing.revision(), 1);
}

#[test]
fn undoing_a_shape_drops_it_from_the_selection() {
    let ids = SequentialIdSource::default();
    let mut editing = crypt();
    let shape = add_square(&mut editing, &ids);
    editing.select(vec![shape]);
    editing.undo().unwrap();
    assert_eq!(editing.selection(), Vec::<ShapeId>::new());
}

#[test]
fn new_document_activates_the_floor_even_with_other_layers_on_top() {
    let editing = crypt();
    assert_eq!(editing.document().layers().len(), 5);
    assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
}

#[test]
fn new_document_activates_the_topmost_floor_among_the_floors() {
    let ids = SequentialIdSource::default();
    let mut built = crypt();
    let top_floor = add_layer(&mut built, &ids, "Topo");
    let walls = walls_layer(&ids, "Muros");
    let index = built.document().layers().len();
    built
        .execute(EditCommand::AddLayer {
            layer: walls,
            index,
        })
        .unwrap();
    let reopened = MapEditing::new(built.document().clone());
    assert_eq!(reopened.active_layer(), Some(top_floor));
}

#[test]
fn new_document_without_a_floor_activates_the_top_layer() {
    let ids = SequentialIdSource::default();
    let mut editing = floor_only();
    let walls = walls_layer(&ids, "Muros");
    let walls_id = walls.id();
    editing
        .execute(EditCommand::AddLayer {
            layer: walls,
            index: 1,
        })
        .unwrap();
    editing
        .execute(EditCommand::RemoveLayer { id: LayerId::FIRST })
        .unwrap();
    let reopened = MapEditing::new(editing.document().clone());
    assert_eq!(reopened.active_layer(), Some(walls_id));
}

#[test]
fn walls_tools_pass_on_a_walls_layer_and_shapes_are_the_wrong_kind() {
    let mut editing = crypt();
    editing.set_active_layer(LayerId::SECOND);
    for tool in [EditorTool::Wall, EditorTool::OpeningTool] {
        assert_eq!(editing.active_layer_block_for(tool), None, "{tool:?}");
    }
    let expected = LayerBlock::WrongKind {
        name: LayerName::new("Paredes").unwrap(),
        needs: LayerKind::Floor,
    };
    for tool in [
        EditorTool::Rectangle,
        EditorTool::Ellipse,
        EditorTool::Polygon,
    ] {
        assert_eq!(
            editing.active_layer_block_for(tool),
            Some(expected.clone()),
            "{tool:?}"
        );
    }
    assert_eq!(editing.active_layer_block_for(EditorTool::Select), None);
}

#[test]
fn shape_tools_pass_on_a_floor_layer_and_walls_tools_are_the_wrong_kind() {
    let editing = crypt();
    for tool in [
        EditorTool::Rectangle,
        EditorTool::Ellipse,
        EditorTool::Polygon,
    ] {
        assert_eq!(editing.active_layer_block_for(tool), None, "{tool:?}");
    }
    let expected = LayerBlock::WrongKind {
        name: chao(),
        needs: LayerKind::Walls,
    };
    for tool in [EditorTool::Wall, EditorTool::OpeningTool] {
        assert_eq!(
            editing.active_layer_block_for(tool),
            Some(expected.clone()),
            "{tool:?}"
        );
    }
}

#[test]
fn locked_or_hidden_walls_layer_wins_over_the_wrong_kind() {
    let mut editing = crypt();
    editing.set_active_layer(LayerId::SECOND);
    let lock = EditCommand::SetLayerLocked {
        id: LayerId::SECOND,
        locked: true,
    };
    editing.execute(lock).unwrap();
    let name = LayerName::new("Paredes").unwrap();
    let locked = Some(LayerBlock::Locked { name: name.clone() });
    assert_eq!(
        editing.active_layer_block_for(EditorTool::Rectangle),
        locked
    );
    assert_eq!(editing.active_layer_block_for(EditorTool::Wall), locked);
    let unlock = EditCommand::SetLayerLocked {
        id: LayerId::SECOND,
        locked: false,
    };
    editing.execute(unlock).unwrap();
    let hide = EditCommand::SetLayerVisible {
        id: LayerId::SECOND,
        visible: false,
    };
    editing.execute(hide).unwrap();
    let hidden = Some(LayerBlock::Hidden { name });
    assert_eq!(
        editing.active_layer_block_for(EditorTool::Rectangle),
        hidden
    );
}

#[test]
fn without_a_layer_every_tool_is_blocked_by_no_layer() {
    let mut editing = floor_only();
    editing
        .execute(EditCommand::RemoveLayer { id: LayerId::FIRST })
        .unwrap();
    for tool in [EditorTool::Wall, EditorTool::Rectangle] {
        assert_eq!(
            editing.active_layer_block_for(tool),
            Some(LayerBlock::NoLayer)
        );
    }
}

#[test]
fn every_drawing_tool_is_the_wrong_kind_on_the_objects_layer() {
    let mut editing = crypt();
    editing.set_active_layer(LayerId::THIRD);
    let layer = editing.document().layer(LayerId::THIRD).unwrap();
    assert_eq!(LayerKind::of(layer), LayerKind::Objects);
    for tool in [EditorTool::Rectangle, EditorTool::Wall] {
        assert!(
            matches!(
                editing.active_layer_block_for(tool),
                Some(LayerBlock::WrongKind { .. })
            ),
            "{tool:?}"
        );
    }
    assert_eq!(editing.active_layer_block_for(EditorTool::Select), None);
}

#[test]
fn every_tool_of_another_kind_is_refused_on_the_notes_layer() {
    let mut editing = crypt();
    editing.set_active_layer(LayerId::FIFTH);
    let layer = editing.document().layer(LayerId::FIFTH).unwrap();
    assert_eq!(LayerKind::of(layer), LayerKind::Notes);
    let cases = [
        (EditorTool::Rectangle, LayerKind::Floor),
        (EditorTool::Wall, LayerKind::Walls),
        (EditorTool::ObjectTool, LayerKind::Objects),
        (EditorTool::Light, LayerKind::Lighting),
    ];
    for (tool, needs) in cases {
        let expected = LayerBlock::WrongKind {
            name: LayerName::new("Notas").unwrap(),
            needs,
        };
        assert_eq!(
            editing.active_layer_block_for(tool),
            Some(expected),
            "{tool:?}"
        );
    }
}

#[test]
fn every_drawing_tool_is_the_wrong_kind_on_the_lighting_layer() {
    let mut editing = crypt();
    editing.set_active_layer(LayerId::FOURTH);
    let layer = editing.document().layer(LayerId::FOURTH).unwrap();
    assert_eq!(LayerKind::of(layer), LayerKind::Lighting);
    for tool in [
        EditorTool::Rectangle,
        EditorTool::Wall,
        EditorTool::ObjectTool,
    ] {
        let block = editing.active_layer_block_for(tool);
        assert!(
            matches!(block, Some(LayerBlock::WrongKind { .. })),
            "{tool:?}"
        );
    }
}

#[test]
fn selecting_a_brush_stroke_keeps_it_out_of_the_selection() {
    use daidalos_core::document::{BrushPath, BrushWidth, FloorGeometry, Softness};

    let ids = SequentialIdSource::default();
    let mut editing = floor_only();
    let room = add_square(&mut editing, &ids);
    let at = WorldPoint::new(1.0, 1.0).unwrap();
    let dab = BrushPath::new(vec![at], BrushWidth::DEFAULT, Softness::DEFAULT).unwrap();
    let paint = Some(Paint::Solid(Color::rgb(1, 2, 3)));
    let stroke = AreaFill::new(ids.shape_id(), FloorGeometry::Brush(dab), paint, None);
    let stroke_id = stroke.id();
    let layer = editing.active_layer().unwrap();
    editing
        .execute(EditCommand::AddShape {
            layer,
            shape: stroke,
        })
        .unwrap();
    editing.select(vec![stroke_id, room]);
    assert_eq!(editing.selection(), [room]);
}
