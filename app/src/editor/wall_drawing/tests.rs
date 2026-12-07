use super::*;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn draft(points: &[(f32, f32)]) -> WallDraft {
    let mut draft = WallDraft::default();
    for &(x, y) in points {
        assert_eq!(draft.click(point(x, y), 200.0), WallStep::Continue);
    }
    draft
}

const THREE: [(f32, f32); 3] = [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)];

#[test]
fn enter_finishes_an_open_wall_with_three_points() {
    let mut wall = draft(&THREE);
    let step = wall.key(&Key::Enter);
    let expected = vec![point(0.0, 0.0), point(4.0, 0.0), point(4.0, 3.0)];
    assert_eq!(step, Some(WallStep::Finish(expected)));
    assert!(!wall.is_drawing());
}

#[test]
fn fifth_click_on_the_first_point_closes_four_points() {
    let mut wall = draft(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)]);
    let step = wall.click(point(0.0, 0.0), 8.0);
    assert!(matches!(step, WallStep::Close(points) if points.len() == 4));
}

#[test]
fn farther_than_8_px_is_just_another_point() {
    let mut wall = draft(&THREE);
    assert_eq!(wall.click(point(0.2, 0.0), 9.0), WallStep::Continue);
    assert_eq!(wall.points().len(), 4);
}

#[test]
fn double_click_finishes_without_the_repeated_point() {
    let mut wall = draft(&THREE);
    assert_eq!(wall.click(point(4.0, 3.0), 350.0), WallStep::Continue);
    assert!(matches!(wall.finish(), WallStep::Finish(points) if points.len() == 3));
}

#[test]
fn one_point_and_enter_does_nothing() {
    let mut wall = draft(&[(0.0, 0.0)]);
    assert_eq!(wall.key(&Key::Enter), Some(WallStep::Invalid));
    assert_eq!(wall.points().len(), 1);
}

#[test]
fn closing_with_two_points_is_refused_and_the_draft_stays() {
    let mut wall = draft(&[(0.0, 0.0), (4.0, 0.0)]);
    assert_eq!(wall.click(point(0.0, 0.0), 0.0), WallStep::Invalid);
    assert_eq!(wall.points().len(), 2);
}

#[test]
fn backspace_takes_points_until_there_is_nothing_to_draw() {
    let mut wall = draft(&[(0.0, 0.0), (4.0, 0.0)]);
    wall.key(&Key::Backspace);
    assert_eq!(wall.points(), &[point(0.0, 0.0)]);
    wall.key(&Key::Backspace);
    assert_eq!(wall.key(&Key::Backspace), None);
}

#[test]
fn escape_gives_up() {
    let mut wall = draft(&THREE);
    assert_eq!(wall.key(&Key::Escape), Some(WallStep::Continue));
    assert!(!wall.is_drawing());
}
