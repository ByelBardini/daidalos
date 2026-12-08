use super::*;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn brush(radius: f32, density: u8) -> ScatterSettings {
    ScatterSettings::new(radius, density, 0.6..=1.1, true).unwrap()
}

fn bent_path() -> [WorldPoint; 3] {
    [point(0.0, 0.0), point(4.0, 0.0), point(4.0, 3.0)]
}

fn distance(from: WorldPoint, to: WorldPoint) -> f32 {
    (from.x() - to.x()).hypot(from.y() - to.y())
}

fn distance_to_segment(point: WorldPoint, from: WorldPoint, to: WorldPoint) -> f32 {
    let (dx, dy) = (to.x() - from.x(), to.y() - from.y());
    let along = (point.x() - from.x()) * dx + (point.y() - from.y()) * dy;
    let fraction = (along / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    distance(point, from.offset(dx * fraction, dy * fraction).unwrap())
}

#[test]
fn same_seed_gives_the_same_list() {
    let first = scatter_along(&bent_path(), &brush(1.5, 3), 4, 7);
    assert_eq!(first, scatter_along(&bent_path(), &brush(1.5, 3), 4, 7));
}

#[test]
fn another_seed_gives_another_list() {
    let first = scatter_along(&bent_path(), &brush(1.5, 3), 4, 7);
    assert_ne!(first, scatter_along(&bent_path(), &brush(1.5, 3), 4, 8));
}

#[test]
fn single_point_stamps_once_with_the_density() {
    let placed = scatter_along(&[point(2.0, 2.0)], &brush(1.0, 3), 1, 1);
    assert_eq!(placed.len(), 3);
}

#[test]
fn stamps_every_radius_travelled_across_segments() {
    // 7 células de traço, carimbos em 0, 1.5, 3, 4.5 (já na dobra) e 6
    let placed = scatter_along(&bent_path(), &brush(1.5, 1), 1, 1);
    assert_eq!(placed.len(), 5);
}

#[test]
fn short_moves_add_up_to_a_stamp() {
    let path = [0.0, 0.4, 0.8, 1.0].map(|x| point(x, 0.0));
    assert_eq!(scatter_along(&path, &brush(1.0, 1), 1, 1).len(), 2);
}

#[test]
fn repeated_points_add_no_stamp() {
    let path = [point(0.0, 0.0); 4];
    assert_eq!(scatter_along(&path, &brush(1.0, 2), 1, 1).len(), 2);
}

#[test]
fn every_position_is_within_the_radius_of_the_stroke() {
    let [start, bend, end] = bent_path();
    for placed in scatter_along(&bent_path(), &brush(1.5, 10), 3, 11) {
        let away = distance_to_segment(placed.position, start, bend).min(distance_to_segment(
            placed.position,
            bend,
            end,
        ));
        assert!(away <= 1.5 + 1e-4, "{placed:?} is {away} cells away");
    }
}

#[test]
fn positions_spread_over_the_whole_disc() {
    let center = point(0.0, 0.0);
    let placed = scatter_along(&[center], &brush(10.0, 10), 1, 5);
    assert!(
        placed
            .iter()
            .any(|one| distance(one.position, center) > 5.0)
    );
    assert!(placed.iter().any(|one| one.position.x() < 0.0));
    assert!(placed.iter().any(|one| one.position.x() > 0.0));
    assert!(placed.iter().any(|one| one.position.y() < 0.0));
    assert!(placed.iter().any(|one| one.position.y() > 0.0));
}

#[test]
fn extended_stroke_keeps_what_was_already_placed() {
    let [start, bend, end] = bent_path();
    let short = scatter_along(&[start, bend], &brush(1.5, 3), 4, 21);
    let long = scatter_along(&[start, bend, end], &brush(1.5, 3), 4, 21);
    assert!(long.len() > short.len());
    assert_eq!(long[..short.len()], short[..]);
}

#[test]
fn choices_scales_and_rotations_stay_in_range_and_vary() {
    let placed = scatter_along(&bent_path(), &brush(0.5, 10), 3, 3);
    for choice in 0..3 {
        assert!(placed.iter().any(|one| one.choice == choice));
    }
    assert!(placed.iter().all(|one| one.choice < 3));
    assert!(
        placed
            .iter()
            .all(|one| (0.6..=1.1).contains(&one.scale.get()))
    );
    assert!(placed.iter().any(|one| one.scale.get() < 0.7));
    assert!(placed.iter().any(|one| one.scale.get() > 1.0));
    assert!(placed.iter().any(|one| one.rotation.degrees() > 180.0));
}

#[test]
fn without_random_rotation_every_object_stays_upright_in_the_same_place() {
    let upright = ScatterSettings::new(1.5, 3, 0.6..=1.1, false).unwrap();
    let placed = scatter_along(&bent_path(), &upright, 2, 9);
    let turned = scatter_along(&bent_path(), &brush(1.5, 3), 2, 9);
    assert!(placed.iter().all(|one| one.rotation.degrees() == 0.0));
    let positions =
        |list: &[ScatterPlacement]| list.iter().map(|one| one.position).collect::<Vec<_>>();
    assert_eq!(positions(&placed), positions(&turned));
}

#[test]
fn equal_scale_bounds_fix_the_scale() {
    let fixed = ScatterSettings::new(1.0, 5, 2.0..=2.0, true).unwrap();
    let placed = scatter_along(&bent_path(), &fixed, 1, 2);
    assert!(
        placed
            .iter()
            .all(|one| (one.scale.get() - 2.0).abs() < 1e-6)
    );
}

#[test]
fn no_choice_or_no_path_places_nothing() {
    assert_eq!(scatter_along(&bent_path(), &brush(1.0, 3), 0, 1), []);
    assert_eq!(scatter_along(&[], &brush(1.0, 3), 2, 1), []);
}

#[test]
fn huge_stroke_stops_at_the_limit() {
    for far in [1e6, 1e30, f32::MAX] {
        let path = [point(-far, 0.0), point(far, 0.0)];
        let placed = scatter_along(&path, &brush(0.5, 3), 1, 1);
        assert_eq!(placed.len(), MAX_SCATTER_PER_STROKE, "path up to {far}");
    }
}

#[test]
fn accepts_the_range_edges() {
    assert!(ScatterSettings::new(0.5, 1, 0.1..=10.0, true).is_ok());
    assert!(ScatterSettings::new(10.0, 10, 1.0..=1.0, false).is_ok());
}

#[test]
fn refuses_a_radius_outside_the_range_citing_it() {
    for radius in [0.4, 10.5, f32::NAN] {
        let refused = ScatterSettings::new(radius, 3, 1.0..=1.0, true).unwrap_err();
        assert!(matches!(refused, ScatterError::RadiusOutOfRange { .. }));
        assert!(refused.to_string().ends_with(&format!("got {radius}")));
    }
}

#[test]
fn refuses_a_density_outside_the_range_citing_it() {
    for density in [0, 11] {
        let refused = ScatterSettings::new(1.0, density, 1.0..=1.0, true);
        assert_eq!(
            refused,
            Err(ScatterError::DensityOutOfRange { value: density })
        );
    }
}

#[test]
fn refuses_an_inverted_scale_range_citing_both_ends() {
    let refused = ScatterSettings::new(1.0, 3, 1.5..=0.5, true).unwrap_err();
    assert_eq!(
        refused,
        ScatterError::ScaleRangeInverted { min: 1.5, max: 0.5 }
    );
    assert!(refused.to_string().contains("1.5..=0.5"));
}

#[test]
fn refuses_a_scale_outside_the_object_range() {
    for (scales, value) in [(0.05..=1.0, 0.05), (1.0..=11.0, 11.0)] {
        let refused = ScatterSettings::new(1.0, 3, scales, true);
        let expected = ScatterError::Scale(ObjectError::ScaleOutOfRange { value });
        assert_eq!(refused, Err(expected));
    }
}
