use uuid::Uuid;

use super::super::fixtures::{document_with_layers, layer_id, lighting};
use crate::commands::{CommandError, EditCommand};
use crate::document::{
    Ambient, AreaEffect, AreaId, LayerId, LightArea, LightId, LightSource, LightingSettings,
    MapDocument, PointLight,
};
use crate::geometry::{ShapeGeometry, WorldPoint};

/// O id da camada de Iluminação dos testes.
const LIGHTS: u128 = 7;

fn light_id(n: u128) -> LightId {
    LightId::from_uuid(Uuid::from_u128(n))
}

fn area_id(n: u128) -> AreaId {
    AreaId::from_uuid(Uuid::from_u128(n))
}

fn light_at(n: u128, x: f32) -> PointLight {
    PointLight {
        id: light_id(n),
        position: WorldPoint::new(x, 1.0).unwrap(),
        source: LightSource::DEFAULT,
    }
}

fn light(n: u128) -> PointLight {
    light_at(n, 1.0)
}

fn area_with(n: u128, effect: AreaEffect) -> LightArea {
    let center = WorldPoint::new(0.0, 0.0).unwrap();
    LightArea {
        id: area_id(n),
        geometry: ShapeGeometry::ellipse(center, 1.0, 1.0).unwrap(),
        effect,
    }
}

fn area(n: u128) -> LightArea {
    area_with(n, AreaEffect::MagicDarkness)
}

fn changed_area(n: u128) -> LightArea {
    area_with(n, AreaEffect::Ambient(Ambient::default()))
}

/// Chão embaixo e a camada de Iluminação com as luzes e áreas `ids`.
fn document_with_items(ids: &[u128]) -> MapDocument {
    let mut layer = lighting(LIGHTS);
    let lights = layer.lights_mut().unwrap();
    lights.extend(ids.iter().map(|&n| light(n)));
    let areas = layer.areas_mut().unwrap();
    areas.extend(ids.iter().map(|&n| area(n)));
    let mut document = document_with_layers(1);
    document.layers_mut().push(layer);
    document
}

fn add_lights(layer: LayerId, ids: &[u128]) -> EditCommand {
    let lights = ids.iter().map(|&n| light(n)).collect();
    EditCommand::AddLights { layer, lights }
}

fn remove_lights(layer: LayerId, ids: &[u128]) -> EditCommand {
    let ids = ids.iter().map(|&n| light_id(n)).collect();
    EditCommand::RemoveLights { layer, ids }
}

fn restore_lights(layer: LayerId, entries: &[(usize, u128)]) -> EditCommand {
    let lights = entries.iter().map(|&(i, n)| (i, light(n))).collect();
    EditCommand::RestoreLights { layer, lights }
}

fn replace_lights(layer: LayerId, ids: &[u128]) -> EditCommand {
    let lights = ids.iter().map(|&n| light_at(n, 5.0)).collect();
    EditCommand::ReplaceLights { layer, lights }
}

fn add_areas(layer: LayerId, ids: &[u128]) -> EditCommand {
    let areas = ids.iter().map(|&n| area(n)).collect();
    EditCommand::AddAreas { layer, areas }
}

fn remove_areas(layer: LayerId, ids: &[u128]) -> EditCommand {
    let ids = ids.iter().map(|&n| area_id(n)).collect();
    EditCommand::RemoveAreas { layer, ids }
}

fn restore_areas(layer: LayerId, entries: &[(usize, u128)]) -> EditCommand {
    let areas = entries.iter().map(|&(i, n)| (i, area(n))).collect();
    EditCommand::RestoreAreas { layer, areas }
}

fn replace_areas(layer: LayerId, ids: &[u128]) -> EditCommand {
    let areas = ids.iter().map(|&n| changed_area(n)).collect();
    EditCommand::ReplaceAreas { layer, areas }
}

/// Os oito comandos, todos válidos num documento com a luz 1 e a área 1.
fn eight_commands(layer: LayerId) -> [EditCommand; 8] {
    [
        add_lights(layer, &[2]),
        remove_lights(layer, &[1]),
        restore_lights(layer, &[(0, 2)]),
        replace_lights(layer, &[1]),
        add_areas(layer, &[2]),
        remove_areas(layer, &[1]),
        restore_areas(layer, &[(0, 2)]),
        replace_areas(layer, &[1]),
    ]
}

fn light_ids(document: &MapDocument) -> Vec<LightId> {
    let layer = document.layer(layer_id(LIGHTS)).unwrap();
    layer.lights().iter().map(|light| light.id).collect()
}

fn area_ids(document: &MapDocument) -> Vec<AreaId> {
    let layer = document.layer(layer_id(LIGHTS)).unwrap();
    layer.areas().iter().map(|area| area.id).collect()
}

/// Aplica, confere o inverso, desfaz e confere que refazer repete o estado.
fn assert_round_trip(before: &MapDocument, command: &EditCommand, inverse: &EditCommand) {
    let mut document = before.clone();
    let got = command.clone().apply(&mut document).unwrap();
    assert_eq!(&got, inverse);
    let after = document.clone();
    assert_ne!(&after, before);
    let redo = got.apply(&mut document).unwrap();
    assert_eq!(&document, before);
    redo.apply(&mut document).unwrap();
    assert_eq!(document, after);
}

fn assert_refused(mut document: MapDocument, command: EditCommand, expected: CommandError) {
    let before = document.clone();
    assert_eq!(command.apply(&mut document), Err(expected));
    assert_eq!(document, before);
}

#[test]
fn setting_the_lighting_changes_the_map_and_inverse_restores_it() {
    let before = document_with_items(&[1]);
    let settings = LightingSettings {
        enabled: true,
        ..before.lighting()
    };
    let mut document = before.clone();
    let command = EditCommand::SetLighting { settings };
    let inverse = command.apply(&mut document).unwrap();
    assert_eq!(document.lighting(), settings);
    let previous = EditCommand::SetLighting {
        settings: before.lighting(),
    };
    assert_eq!(inverse, previous);
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn adding_lights_puts_them_on_top_and_inverse_removes_them() {
    let before = document_with_items(&[1]);
    let layer = layer_id(LIGHTS);
    let mut document = before.clone();
    add_lights(layer, &[2, 3]).apply(&mut document).unwrap();
    assert_eq!(light_ids(&document), [1, 2, 3].map(light_id));
    assert_eq!(area_ids(&document), [area_id(1)]);
    assert_round_trip(
        &before,
        &add_lights(layer, &[2, 3]),
        &remove_lights(layer, &[2, 3]),
    );
}

#[test]
fn adding_areas_puts_them_on_top_and_inverse_removes_them() {
    let before = document_with_items(&[1]);
    let layer = layer_id(LIGHTS);
    let mut document = before.clone();
    add_areas(layer, &[2, 3]).apply(&mut document).unwrap();
    assert_eq!(area_ids(&document), [1, 2, 3].map(area_id));
    assert_eq!(light_ids(&document), [light_id(1)]);
    assert_round_trip(
        &before,
        &add_areas(layer, &[2, 3]),
        &remove_areas(layer, &[2, 3]),
    );
}

#[test]
fn removing_lights_out_of_order_restores_each_in_its_place() {
    let before = document_with_items(&[1, 2, 3]);
    let layer = layer_id(LIGHTS);
    let mut document = before.clone();
    let inverse = remove_lights(layer, &[3, 1, 3])
        .apply(&mut document)
        .unwrap();
    assert_eq!(light_ids(&document), [light_id(2)]);
    assert_eq!(inverse, restore_lights(layer, &[(0, 1), (2, 3)]));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn removing_the_middle_area_and_undoing_keeps_the_order() {
    let layer = layer_id(LIGHTS);
    assert_round_trip(
        &document_with_items(&[1, 2, 3]),
        &remove_areas(layer, &[2]),
        &restore_areas(layer, &[(1, 2)]),
    );
}

#[test]
fn replacing_lights_keeps_the_order_and_inverse_is_exact() {
    let layer = layer_id(LIGHTS);
    let previous = EditCommand::ReplaceLights {
        layer,
        lights: vec![light(3), light(1)],
    };
    assert_round_trip(
        &document_with_items(&[1, 2, 3]),
        &replace_lights(layer, &[3, 1]),
        &previous,
    );
}

#[test]
fn replacing_areas_keeps_the_order_and_inverse_is_exact() {
    let layer = layer_id(LIGHTS);
    let before = document_with_items(&[1, 2, 3]);
    let mut document = before.clone();
    replace_areas(layer, &[3]).apply(&mut document).unwrap();
    assert_eq!(area_ids(&document), [1, 2, 3].map(area_id));
    let previous = EditCommand::ReplaceAreas {
        layer,
        areas: vec![area(3)],
    };
    assert_round_trip(&before, &replace_areas(layer, &[3]), &previous);
}

#[test]
fn lighting_commands_on_a_floor_layer_are_refused_expecting_lighting() {
    for command in eight_commands(LayerId::FIRST) {
        let expected = CommandError::WrongLayerKind {
            id: LayerId::FIRST,
            expected: "lighting",
        };
        assert_refused(document_with_items(&[1]), command, expected);
    }
}

#[test]
fn lighting_commands_on_a_locked_layer_are_refused() {
    let id = layer_id(LIGHTS);
    let mut document = document_with_items(&[1]);
    let lock = EditCommand::SetLayerLocked { id, locked: true };
    lock.apply(&mut document).unwrap();
    for command in eight_commands(id) {
        let expected = CommandError::LayerLocked { id };
        assert_refused(document.clone(), command, expected);
    }
}

#[test]
fn lighting_commands_on_a_missing_layer_are_refused() {
    for command in eight_commands(layer_id(99)) {
        let expected = CommandError::LayerNotFound { id: layer_id(99) };
        assert_refused(document_with_items(&[1]), command, expected);
    }
}

#[test]
fn removing_or_replacing_a_missing_light_or_area_is_refused() {
    let layer = layer_id(LIGHTS);
    let light = CommandError::LightNotFound { id: light_id(9) };
    for command in [
        remove_lights(layer, &[1, 9]),
        replace_lights(layer, &[1, 9]),
    ] {
        assert_refused(document_with_items(&[1]), command, light);
    }
    let area = CommandError::AreaNotFound { id: area_id(9) };
    for command in [remove_areas(layer, &[1, 9]), replace_areas(layer, &[1, 9])] {
        assert_refused(document_with_items(&[1]), command, area);
    }
}

#[test]
fn repeated_ids_in_the_list_or_in_the_layer_are_refused() {
    let layer = layer_id(LIGHTS);
    let cases = [
        (add_lights(layer, &[2, 2]), 2),
        (add_lights(layer, &[2, 1]), 1),
        (restore_lights(layer, &[(0, 2), (1, 2)]), 2),
        (restore_lights(layer, &[(0, 1)]), 1),
        (replace_lights(layer, &[1, 1]), 1),
        (add_areas(layer, &[2, 2]), 2),
        (add_areas(layer, &[1]), 1),
        (restore_areas(layer, &[(0, 1)]), 1),
        (replace_areas(layer, &[1, 1]), 1),
    ];
    for (command, n) in cases {
        let id = Uuid::from_u128(n);
        let expected = CommandError::DuplicateId { id };
        assert_refused(document_with_items(&[1]), command, expected);
    }
}

#[test]
fn an_id_used_by_another_lighting_layer_is_refused() {
    let mut document = document_with_items(&[1]);
    document.layers_mut().push(lighting(8));
    for command in [add_lights(layer_id(8), &[1]), add_areas(layer_id(8), &[1])] {
        let id = Uuid::from_u128(1);
        assert_refused(document.clone(), command, CommandError::DuplicateId { id });
    }
}

#[test]
fn restoring_past_the_end_of_the_layer_is_refused() {
    let layer = layer_id(LIGHTS);
    let cases = [
        (restore_lights(layer, &[(2, 2)]), 2, 1),
        (restore_areas(layer, &[(0, 2), (3, 3)]), 3, 2),
    ];
    for (command, index, len) in cases {
        let expected = CommandError::IndexOutOfRange { index, len };
        assert_refused(document_with_items(&[1]), command, expected);
    }
}
