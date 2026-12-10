use super::*;
use crate::document::{MapDocument, Opening, OpeningKind, PlacedObject, Wall};
use crate::lighting::test_support::{crate_box, hide_all, map_with, opening, point, wall};

fn lit_from(map: &MapDocument, origin: (f32, f32)) -> Vec<WorldPoint> {
    let blockers = LightBlockers::from_document(map);
    let radius = LightRadius::new(5.0).unwrap();
    visibility_polygon(point(origin.0, origin.1), radius, &blockers)
}

fn from_center(walls: Vec<Wall>, objects: Vec<PlacedObject>) -> Vec<WorldPoint> {
    lit_from(&map_with(walls, objects), (0.0, 0.0))
}

/// Paridade de cruzamentos de um raio para +x.
fn is_lit(polygon: &[WorldPoint], x: f32, y: f32) -> bool {
    let next = polygon.iter().cycle().skip(1);
    let crossings = polygon.iter().zip(next).filter(|(a, b)| {
        (a.y() > y) != (b.y() > y) && x < a.x() + (y - a.y()) / (b.y() - a.y()) * (b.x() - a.x())
    });
    crossings.count() % 2 == 1
}

/// Parede vertical em x = 2, de y = -2 a 2.
fn across(openings: Vec<Opening>) -> Vec<Wall> {
    vec![wall(1, &[(2.0, -2.0), (2.0, 2.0)], openings)]
}

fn assert_full_square(lit: &[WorldPoint]) {
    assert_eq!(lit.len(), 4, "{lit:?}");
    for corner in lit {
        let off = (corner.x().abs() - 5.0)
            .abs()
            .max((corner.y().abs() - 5.0).abs());
        assert!(off < 1e-2, "{corner:?}");
    }
}

#[test]
fn without_blockers_the_light_fills_the_radius_square() {
    assert_full_square(&from_center(vec![], vec![]));
}

#[test]
fn a_wall_casts_a_shadow_behind_it_only() {
    let lit = from_center(across(vec![]), vec![]);
    assert!(is_lit(&lit, 1.9, 0.0));
    assert!(!is_lit(&lit, 3.0, 0.0));
    assert!(!is_lit(&lit, 4.9, 4.0));
    assert!(is_lit(&lit, 3.0, 4.0));
    assert!(is_lit(&lit, -4.0, 0.0));
}

#[test]
fn a_door_blocks_the_light() {
    let lit = from_center(across(vec![opening(OpeningKind::Door)]), vec![]);
    assert!(!is_lit(&lit, 3.0, 0.0));
}

#[test]
fn a_window_gap_lets_the_light_through() {
    let lit = from_center(across(vec![opening(OpeningKind::Window)]), vec![]);
    assert!(is_lit(&lit, 3.0, 0.0));
    assert!(!is_lit(&lit, 3.0, 1.5));
    assert!(!is_lit(&lit, 3.0, -1.5));
}

#[test]
fn a_turned_blocking_object_casts_the_shadow_of_its_turned_box() {
    // 0,2 × 3 deitado por 90°: vira uma barra vertical em x = 2
    let lit = from_center(vec![], vec![crate_box((2.0, 0.0), (3.0, 0.2), 90.0)]);
    assert!(!is_lit(&lit, 3.0, 0.0));
    assert!(!is_lit(&lit, 3.0, 1.8));
    assert!(is_lit(&lit, 1.0, 2.0));
}

#[test]
fn an_object_without_the_flag_does_not_block() {
    let mut open = crate_box((2.0, 0.0), (1.0, 1.0), 0.0);
    open.blocks_light = false;
    assert_full_square(&from_center(vec![], vec![open]));
}

#[test]
fn the_box_holding_the_origin_is_ignored() {
    let own = crate_box((0.3, 0.0), (1.0, 1.0), 0.0);
    assert_full_square(&from_center(vec![], vec![own]));
}

#[test]
fn a_wall_through_the_origin_is_ignored() {
    let under = wall(1, &[(-3.0, 0.0), (3.0, 0.0)], vec![]);
    assert_full_square(&from_center(vec![under], vec![]));
}

#[test]
fn walls_crossing_in_an_x_do_not_leak() {
    let walls = vec![
        wall(1, &[(1.0, -2.0), (3.0, 2.0)], vec![]),
        wall(2, &[(3.0, -2.0), (1.0, 2.0)], vec![]),
    ];
    let lit = from_center(walls, vec![]);
    for y in [-1.5, -0.5, -0.01, 0.0, 0.01, 0.5, 1.5] {
        assert!(!is_lit(&lit, 3.5, y), "leak at y = {y}");
    }
}

#[test]
fn a_closed_room_keeps_the_light_inside_through_the_corners() {
    const OUTSIDE: [(f32, f32); 5] = [
        (1.2, 1.2),
        (-1.2, -1.2),
        (1.2, -1.2),
        (-3.0, 0.0),
        (0.0, 4.0),
    ];
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let room = wall(1, &[&corners[..], &corners[..1]].concat(), vec![]);
    let lit = from_center(vec![room], vec![]);
    for (x, y) in OUTSIDE {
        assert!(!is_lit(&lit, x, y), "leak at ({x}, {y})");
    }
    assert!(is_lit(&lit, 0.9, 0.9));
}

#[test]
fn a_wall_beyond_the_radius_square_changes_nothing() {
    let far = wall(1, &[(9.0, -2.0), (9.0, 2.0)], vec![]);
    assert_full_square(&from_center(vec![far], vec![]));
}

#[test]
fn a_wall_leaving_the_square_shadows_up_to_the_edge() {
    let long = wall(1, &[(2.0, -20.0), (2.0, 20.0)], vec![]);
    let lit = from_center(vec![long], vec![]);
    assert!(!is_lit(&lit, 4.9, 4.9));
    assert!(!is_lit(&lit, 4.9, -4.9));
    assert!(is_lit(&lit, 1.9, 4.9));
}

#[test]
fn a_hidden_layer_does_not_block() {
    let mut map = map_with(
        across(vec![]),
        vec![crate_box((-2.0, 0.0), (1.0, 1.0), 0.0)],
    );
    hide_all(&mut map);
    assert_full_square(&lit_from(&map, (0.0, 0.0)));
}

#[test]
fn the_same_input_gives_the_same_polygon() {
    let map = map_with(
        across(vec![]),
        vec![crate_box((-2.0, 1.0), (1.0, 1.0), 30.0)],
    );
    assert_eq!(lit_from(&map, (0.0, 0.0)), lit_from(&map, (0.0, 0.0)));
}

#[test]
fn far_from_the_world_origin_the_shadow_is_the_same() {
    let map = map_with(
        vec![wall(1, &[(1002.0, 998.0), (1002.0, 1002.0)], vec![])],
        vec![],
    );
    let lit = lit_from(&map, (1000.0, 1000.0));
    assert!(!is_lit(&lit, 1003.0, 1000.0));
    assert!(is_lit(&lit, 1001.9, 1000.0));
}

#[test]
fn the_notch_before_a_crossing_stays_lit() {
    let walls = vec![
        wall(1, &[(1.0, -2.0), (3.0, 2.0)], vec![]),
        wall(2, &[(3.0, -2.0), (1.0, 2.0)], vec![]),
    ];
    assert!(is_lit(&from_center(walls, vec![]), 1.8, 0.0));
}
