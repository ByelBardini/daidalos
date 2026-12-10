use daidalos_core::document::{
    AreaEffect, Darkness, DocumentName, LightRadius, LightSource, MapDocument,
};
use daidalos_core::geometry::PixelsPerCell;
use dioxus::prelude::{Key, Modifiers};
use uuid::Uuid;

use super::*;
use crate::editor::area_drawing::{AreaBrush, AreaEffectKind};
use crate::test_support::SequentialIdSource;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

/// A origem na tela é a do mundo: 1 célula = 70 px.
fn camera() -> Camera {
    Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT)
}

fn screen(x: f32, y: f32) -> ScreenPoint {
    camera().world_to_screen(point(x, y)).expect("on screen")
}

/// Ids altos, longe dos que a `SequentialIdSource` das cópias sorteia.
fn light(id: u128, x: f32, y: f32) -> PointLight {
    PointLight {
        id: LightId::from_uuid(Uuid::from_u128(1000 + id)),
        position: point(x, y),
        source: LightSource::DEFAULT,
    }
}

fn rect(min: (f32, f32), max: (f32, f32)) -> WorldRect {
    WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1))
}

fn area(id: u128) -> LightArea {
    let geometry = ShapeGeometry::rect(rect((1.0, 1.0), (5.0, 4.0))).expect("has area");
    AreaBrush::default().area(AreaId::from_uuid(Uuid::from_u128(id)), geometry)
}

struct Layer {
    lights: Vec<PointLight>,
    areas: Vec<LightArea>,
    selected: LightingPick,
}

impl Layer {
    /// Uma luz em (2, 2), dentro da área, e outra em (8, 2).
    fn room() -> Self {
        Self {
            lights: vec![light(1, 2.0, 2.0), light(2, 8.0, 2.0)],
            areas: vec![area(3)],
            selected: LightingPick::default(),
        }
    }

    fn with_everything(mut self) -> Self {
        self.selected = LightingPick {
            lights: self.lights.iter().map(|light| light.id).collect(),
            areas: self.areas.iter().map(|area| area.id).collect(),
        };
        self
    }

    fn view(&self) -> LightingLayerSelection<'_> {
        LightingLayerSelection {
            lights: &self.lights,
            areas: &self.areas,
            selected: &self.selected,
        }
    }

    fn press(&self, x: f32, y: f32, shift: bool) -> (LightingGesture, Option<LightingPick>) {
        LightingGesture::press(self.view(), camera(), (screen(x, y), point(x, y)), shift)
    }
}

#[test]
fn the_marker_is_picked_before_the_area_under_it() {
    let room = Layer::room();
    let (_, pick) = room.press(2.05, 2.0, false);
    assert_eq!(pick.expect("changes").lights, vec![room.lights[0].id]);
    let (_, pick) = room.press(3.0, 3.0, false);
    assert_eq!(pick.expect("changes").areas, vec![room.areas[0].id]);
}

#[test]
fn shift_adds_and_takes_out() {
    let mut room = Layer::room();
    room.selected.areas = vec![room.areas[0].id];
    let (_, pick) = room.press(8.0, 2.0, true);
    let pick = pick.expect("changes");
    assert_eq!((pick.lights.len(), pick.areas.len()), (1, 1));

    let (gesture, pick) = room.press(3.0, 3.0, true);
    assert!(gesture.is_idle());
    assert!(pick.expect("changes").is_empty());
}

#[test]
fn a_box_takes_lights_inside_it_and_areas_it_touches() {
    let room = Layer::room();
    let (mut gesture, _) = room.press(6.0, 0.0, false);
    gesture.drag(point(9.0, 3.0), false, false).expect("inside");
    let released = gesture.release(LayerId::FOURTH, room.view());
    let second = LightingPick {
        lights: vec![room.lights[1].id],
        areas: Vec::new(),
    };
    assert_eq!(released, Some(LightingRelease::Select(second)));
}

#[test]
fn moving_takes_lights_and_areas_in_one_batch() {
    let room = Layer::room().with_everything();
    let (mut gesture, _) = room.press(2.0, 2.0, false);
    gesture.drag(point(3.0, 2.0), true, false).expect("inside");
    let released = gesture.release(LayerId::FOURTH, room.view());
    assert!(
        matches!(
            &released,
            Some(LightingRelease::Command(EditCommand::Batch(commands))) if commands.len() == 2
        ),
        "{released:?}"
    );
    let change = gesture.preview(room.view()).expect("changed");
    assert_eq!(change.lights[1].position, point(9.0, 2.0));
    assert_eq!(
        change.areas[0].geometry.bounds(),
        rect((2.0, 1.0), (6.0, 4.0))
    );
}

#[test]
fn releasing_without_moving_gives_no_command() {
    let room = Layer::room().with_everything();
    let (gesture, _) = room.press(2.0, 2.0, false);
    assert_eq!(gesture.release(LayerId::FOURTH, room.view()), None);
}

#[test]
fn only_areas_alone_have_handles() {
    let mut room = Layer::room();
    room.selected.areas = vec![room.areas[0].id];
    let corner = screen(5.0, 4.0);
    assert_eq!(
        room.view().handle_under(camera(), corner),
        Some(SelectionHandle::BottomRight)
    );
    let (mut gesture, _) = room.press(5.0, 4.0, false);
    gesture.drag(point(7.0, 5.0), true, false).expect("inside");
    let change = gesture.preview(room.view()).expect("resized");
    assert_eq!(
        change.areas[0].geometry.bounds(),
        rect((1.0, 1.0), (7.0, 5.0))
    );

    let everything = room.with_everything();
    assert_eq!(everything.view().handle_under(camera(), corner), None);
}

#[test]
fn an_edit_changes_only_its_value_and_only_the_ones_that_differ() {
    let mut room = Layer::room();
    room.lights[1].source.radius = LightRadius::new(8.0).expect("in range");
    let room = room.with_everything();
    let eight = LightEdit::Radius(LightRadius::new(8.0).expect("in range"));
    let command = restyled_lights(LayerId::FOURTH, room.view(), eight);
    let mut changed = room.lights[0];
    changed.source.radius = LightRadius::new(8.0).expect("in range");
    let only_the_first = EditCommand::ReplaceLights {
        layer: LayerId::FOURTH,
        lights: vec![changed],
    };
    assert_eq!(command, Some(only_the_first));
    assert_eq!(
        LightMix::of(&room.lights),
        LightMix {
            radius: true,
            ..LightMix::default()
        }
    );
}

#[test]
fn darkness_and_color_leave_magic_darkness_alone() {
    let mut room = Layer::room();
    room.areas.push(LightArea {
        effect: AreaEffect::MagicDarkness,
        ..area(4)
    });
    assert!(AreaMix::of(&room.areas).kind);
    let room = room.with_everything();
    let darker = AreaEdit::Darkness(Darkness::new(0.5).expect("in range"));
    let command = restyled_areas(LayerId::FOURTH, room.view(), darker);
    assert!(
        matches!(
            &command,
            Some(EditCommand::ReplaceAreas { areas, .. })
                if areas.len() == 1 && areas[0].id == room.areas[0].id
        ),
        "{command:?}"
    );
    let same = AreaEdit::Kind(AreaEffectKind::Ambient);
    let ambient = Layer {
        areas: vec![area(3)],
        ..room
    };
    assert_eq!(restyled_areas(LayerId::FOURTH, ambient.view(), same), None);
}

#[test]
fn duplicating_shifts_by_half_a_cell_and_selects_the_copies() {
    let room = Layer::room().with_everything();
    let ids = SequentialIdSource::default();
    let (command, pick) = LightingAction::Duplicate
        .edit(LayerId::FOURTH, room.view(), Some(&ids))
        .expect("something selected");
    let mut after = crate::editor::map_editing::MapEditing::new(MapDocument::new(
        DocumentName::new("Cripta").expect("valid name"),
    ));
    after.execute(command).expect("the copies apply");
    let copies = after.document().layer(LayerId::FOURTH).expect("lighting");
    assert_eq!(copies.lights()[0].position, point(2.5, 2.5));
    assert_eq!(pick.lights.len(), 2);
    assert!(!pick.lights.contains(&room.lights[0].id));
}

#[test]
fn nothing_selected_has_no_action() {
    let room = Layer::room();
    let delete = LightingAction::Delete.edit(LayerId::FOURTH, room.view(), None);
    assert_eq!(delete, None);
    let plain_d = Key::Character("d".to_owned());
    assert_eq!(LightingAction::from_key(&plain_d, Modifiers::empty()), None);
}
