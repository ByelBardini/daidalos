use super::*;
use crate::i18n::Translator;

fn character(text: &str) -> Key {
    Key::Character(text.to_owned())
}

#[test]
fn bar_has_the_fifteen_working_tools_in_order() {
    let expected = [
        EditorTool::Select,
        EditorTool::Hand,
        EditorTool::Brush,
        EditorTool::PaintCell,
        EditorTool::Eraser,
        EditorTool::Rectangle,
        EditorTool::Ellipse,
        EditorTool::Polygon,
        EditorTool::Wall,
        EditorTool::OpeningTool,
        EditorTool::ObjectTool,
        EditorTool::Scatter,
        EditorTool::Light,
        EditorTool::AreaLight,
        EditorTool::Note,
    ];
    assert_eq!(EditorTool::ALL.as_slice(), expected);
}

#[test]
fn shortcut_is_case_insensitive() {
    assert_eq!(EditorTool::from_shortcut('l'), Some(EditorTool::Ellipse));
    assert_eq!(EditorTool::from_shortcut('L'), Some(EditorTool::Ellipse));
    assert_eq!(EditorTool::from_shortcut('v'), Some(EditorTool::Select));
}

#[test]
fn every_shortcut_picks_its_tool() {
    let expected = [
        ('v', EditorTool::Select),
        ('h', EditorTool::Hand),
        ('b', EditorTool::Brush),
        ('c', EditorTool::PaintCell),
        ('e', EditorTool::Eraser),
        ('r', EditorTool::Rectangle),
        ('l', EditorTool::Ellipse),
        ('p', EditorTool::Polygon),
        ('w', EditorTool::Wall),
        ('d', EditorTool::OpeningTool),
        ('o', EditorTool::ObjectTool),
        ('s', EditorTool::Scatter),
        ('i', EditorTool::Light),
        ('a', EditorTool::AreaLight),
        ('n', EditorTool::Note),
    ];
    for (key, tool) in expected {
        assert_eq!(EditorTool::from_shortcut(key), Some(tool), "key {key}");
    }
}

#[test]
fn shortcuts_of_tools_that_left_pick_nothing() {
    for key in ['g', 'f', 'x', ' '] {
        assert_eq!(EditorTool::from_shortcut(key), None, "key {key:?}");
    }
}

#[test]
fn select_is_the_default() {
    assert_eq!(EditorTool::default(), EditorTool::Select);
}

#[test]
fn ctrl_alt_or_meta_keep_the_tool() {
    for modifier in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::META] {
        assert_eq!(
            EditorTool::from_key_press(&character("r"), modifier),
            None,
            "{modifier:?}"
        );
    }
}

#[test]
fn shift_still_picks_the_tool() {
    let picked = EditorTool::from_key_press(&character("R"), Modifiers::SHIFT);
    assert_eq!(picked, Some(EditorTool::Rectangle));
}

#[test]
fn named_keys_and_long_text_pick_nothing() {
    assert_eq!(
        EditorTool::from_key_press(&Key::Escape, Modifiers::empty()),
        None
    );
    assert_eq!(
        EditorTool::from_key_press(&character("rv"), Modifiers::empty()),
        None
    );
}

#[test]
fn shortcuts_are_unique() {
    for tool in EditorTool::ALL {
        let Some(key) = tool.shortcut() else { continue };
        assert_eq!(EditorTool::from_shortcut(key), Some(tool), "key {key}");
    }
}

#[test]
fn painting_shapes_walls_objects_light_and_notes_start_a_group() {
    let starters: Vec<EditorTool> = EditorTool::ALL
        .into_iter()
        .filter(|tool| tool.starts_group())
        .collect();
    let expected = [
        EditorTool::Brush,
        EditorTool::Rectangle,
        EditorTool::Wall,
        EditorTool::ObjectTool,
        EditorTool::Light,
        EditorTool::Note,
    ];
    assert_eq!(starters, expected);
}

#[test]
fn the_three_shapes_are_shapes() {
    let shapes: Vec<EditorTool> = EditorTool::ALL
        .into_iter()
        .filter(|tool| tool.is_shape())
        .collect();
    let expected = [
        EditorTool::Rectangle,
        EditorTool::Ellipse,
        EditorTool::Polygon,
    ];
    assert_eq!(shapes, expected);
}

#[test]
fn the_wall_tools_are_not_shapes_and_have_their_icons() {
    let walls: Vec<EditorTool> = EditorTool::ALL
        .into_iter()
        .filter(|tool| tool.is_wall_tool())
        .collect();
    assert_eq!(walls, [EditorTool::Wall, EditorTool::OpeningTool]);
    assert!(walls.iter().all(|tool| !tool.is_shape()));
    assert_eq!(EditorTool::Wall.icon(), IconName::Wall);
    assert_eq!(EditorTool::OpeningTool.icon(), IconName::Door);
    assert_eq!(EditorTool::Wall.name_key(), "editor-tool-wall");
    assert_eq!(EditorTool::OpeningTool.name_key(), "editor-tool-opening");
}

#[test]
fn only_brush_cell_and_eraser_have_paint_values() {
    let painting: Vec<(EditorTool, PaintTool)> = EditorTool::ALL
        .into_iter()
        .filter_map(|tool| tool.paint_tool().map(|paint| (tool, paint)))
        .collect();
    let expected = [
        (EditorTool::Brush, PaintTool::Brush),
        (EditorTool::PaintCell, PaintTool::Cell),
        (EditorTool::Eraser, PaintTool::Eraser),
    ];
    assert_eq!(painting, expected);
    assert_eq!(EditorTool::Brush.icon(), IconName::TextureBrush);
    assert_eq!(EditorTool::PaintCell.icon(), IconName::PaintCell);
    assert_eq!(EditorTool::Eraser.icon(), IconName::Eraser);
}

#[test]
fn every_tool_has_name_and_hint_in_fluent() {
    let translator = Translator::pt_br().expect("the embedded pt-BR files load");
    for tool in EditorTool::ALL {
        for key in [tool.name_key(), tool.hint_key()] {
            assert_ne!(translator.tr(key), key, "missing Fluent key {key}");
        }
    }
}
