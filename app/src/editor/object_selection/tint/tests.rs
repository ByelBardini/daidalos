use daidalos_core::document::{ObjectId, ObjectScale, ObjectSize, Rotation};
use daidalos_core::geometry::WorldPoint;
use uuid::Uuid;

use super::*;
use crate::editor::frame::ObjectChoice;
use crate::services::ObjectPack;

const RED: Color = Color::rgb(255, 0, 0);
const BLUE: Color = Color::rgb(0, 0, 255);

#[expect(
    clippy::unnecessary_wraps,
    reason = "os testes comparam com a tinta opcional do objeto"
)]
fn tint(color: Color, strength: f32) -> Option<Tint> {
    let strength = TintStrength::new(strength).expect("in range");
    Some(Tint { color, strength })
}

fn object(id: u128, tint: Option<Tint>) -> PlacedObject {
    let barrel = ObjectPack::find("barril").expect("in the pack");
    let choice = ObjectChoice::of_pack(barrel).expect("valid id");
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(id)),
        asset: choice.asset,
        position: WorldPoint::new(0.0, 0.0).expect("finite"),
        size: ObjectSize::new(1.0, 1.0).expect("valid size"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint,
        group: None,
    }
}

/// As tintas que o comando deixa nos dois objetos selecionados.
fn retinted(edit: TintEdit, tints: [Option<Tint>; 2]) -> Option<Vec<Option<Tint>>> {
    let objects = [object(1, tints[0]), object(2, tints[1])];
    let selected = [objects[0].id, objects[1].id];
    let layer = ObjectLayerSelection {
        objects: &objects,
        selected: &selected,
    };
    let command = edit.command(LayerId::THIRD, layer)?;
    let EditCommand::ReplaceObjects { objects, .. } = command else {
        unreachable!("the tint only replaces objects: {command:?}");
    };
    Some(objects.iter().map(|object| object.tint).collect())
}

#[test]
fn the_first_color_enters_at_sixty_percent() {
    assert_eq!(TintEdit::Color(RED).applied(None), tint(RED, 0.6));
}

#[test]
fn changing_the_color_keeps_the_strength() {
    assert_eq!(
        TintEdit::Color(BLUE).applied(tint(RED, 0.3)),
        tint(BLUE, 0.3)
    );
}

#[test]
fn strength_zero_and_clear_take_the_tint_off() {
    for edit in [TintEdit::Strength(0.0), TintEdit::Clear] {
        assert_eq!(edit.applied(tint(RED, 0.3)), None, "{edit:?}");
    }
}

#[test]
fn strength_on_an_untinted_object_uses_white() {
    let white = Color::rgb(255, 255, 255);
    assert_eq!(TintEdit::Strength(1.0).applied(None), tint(white, 0.01));
}

#[test]
fn a_mixed_selection_keeps_the_other_value_of_each() {
    let tints = [tint(RED, 0.3), None];
    let colored = retinted(TintEdit::Color(BLUE), tints);
    assert_eq!(colored, Some(vec![tint(BLUE, 0.3), tint(BLUE, 0.6)]));
    let tints = [tint(RED, 0.3), tint(BLUE, 0.9)];
    let stronger = retinted(TintEdit::Strength(50.0), tints);
    assert_eq!(stronger, Some(vec![tint(RED, 0.5), tint(BLUE, 0.5)]));
}

#[test]
fn a_choice_that_changes_nothing_is_no_step() {
    assert_eq!(retinted(TintEdit::Clear, [None, None]), None);
    let same = [tint(RED, 0.3), tint(RED, 0.9)];
    assert_eq!(retinted(TintEdit::Color(RED), same), None);
}

#[test]
fn the_row_shows_what_all_share() {
    let shown = |tints: [Option<Tint>; 2]| {
        let row = ObjectTint::of(&[object(1, tints[0]), object(2, tints[1])]);
        (row.color, row.mixed_color, row.percent, row.tinted)
    };
    let red = tint(RED, 0.6);
    assert_eq!(shown([red, red]), (Some(RED), false, Some(60.0), true));
    assert_eq!(shown([None, None]), (None, false, Some(0.0), false));
    assert_eq!(shown([red, None]), (None, true, None, true));
    let blue = tint(BLUE, 0.6);
    assert_eq!(shown([red, blue]), (None, true, Some(60.0), true));
    let weak = tint(RED, 0.2);
    assert_eq!(shown([red, weak]), (Some(RED), false, None, true));
}
