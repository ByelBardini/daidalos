use daidalos_core::commands::{EditCommand, History};
use daidalos_core::document::LayerId;
use daidalos_core::geometry::CellCoord;

use super::fixtures::{add_notes, hide_grid, room_map, run};
use super::*;

fn form(map: &MapDocument) -> ExportForm {
    ExportForm::new(map, ExportMemory::default())
}

#[test]
fn a_hidden_layer_starts_unchecked() {
    let mut map = room_map(10, 6);
    run(
        &mut map,
        EditCommand::SetLayerVisible {
            id: LayerId::SECOND,
            visible: false,
        },
    );
    let form = form(&map);
    assert!(form.includes(LayerId::FIRST));
    assert!(!form.includes(LayerId::SECOND));
}

#[test]
fn session_memory_fills_format_and_pixels() {
    let memory = ExportMemory {
        format: FormatChoice::Webp,
        pixels_per_cell: PixelsPerCell::clamped(90.0),
        ..ExportMemory::default()
    };
    let map = room_map(10, 6);
    let form = ExportForm::new(&map, memory);
    assert_eq!(form.choices.format, FormatChoice::Webp);
    assert_eq!(form.custom_pixels(), "90");
    assert_eq!(form.chosen_preset(), None);
    let options = form.options(&map).expect("a room exports");
    assert_eq!(options.pixels_per_cell.get(), 90.0);
}

#[test]
fn typed_pixels_outside_the_range_are_refused_citing_the_value() {
    let map = room_map(10, 6);
    let mut form = form(&map);
    for text in ["9", "401", "70,5", "abc"] {
        form.type_pixels(text);
        let refused = form.pixels_per_cell().expect_err(text);
        assert_eq!(
            refused.to_string(),
            format!("pixels per cell must be a whole number in 10..=400, got {text:?}")
        );
        assert_eq!(form.options(&map), None, "{text}");
    }
    for text in ["10", "400"] {
        form.type_pixels(text);
        assert!(form.options(&map).is_some(), "{text}");
    }
}

#[test]
fn emptying_the_typed_value_goes_back_to_a_preset() {
    let map = room_map(10, 6);
    let mut form = form(&map);
    form.choose_preset(140);
    form.type_pixels("90");
    assert_eq!(form.chosen_preset(), None);
    form.type_pixels("");
    assert_eq!(form.chosen_preset(), Some(140));
    let memory = ExportMemory {
        pixels_per_cell: PixelsPerCell::clamped(90.0),
        ..ExportMemory::default()
    };
    let mut custom = ExportForm::new(&map, memory);
    custom.type_pixels("");
    assert_eq!(custom.chosen_preset(), Some(70));
}

#[test]
fn pixels_change_the_summary() {
    let map = room_map(10, 6);
    let mut form = form(&map);
    let size = form.summary(&map).expect("a room").size;
    assert_eq!((size.width, size.height), (840, 560));
    form.choose_preset(140);
    let size = form.summary(&map).expect("a room").size;
    assert_eq!((size.width, size.height), (1680, 1120));
}

#[test]
fn unchecking_the_only_drawn_layer_leaves_nothing_to_export() {
    let map = room_map(10, 6);
    let mut form = form(&map);
    form.set_layer(LayerId::FIRST, false);
    assert_eq!(
        form.summary(&map),
        Err(ExportRefusal::Region(RegionError::Empty))
    );
    form.set_layer(LayerId::FIRST, true);
    assert!(form.options(&map).is_some());
}

#[test]
fn over_the_format_limit_there_are_no_options() {
    let map = room_map(94, 88);
    let mut form = form(&map);
    form.choose_preset(200);
    assert!(form.options(&map).is_some(), "PNG only warns");
    form.choices.format = FormatChoice::Webp;
    let verdict = form.summary(&map).expect("a region").verdict;
    assert_eq!(verdict, SizeVerdict::OverFormat { max_side: 16_383 });
    assert_eq!(form.options(&map), None);
}

#[test]
fn a_marked_area_starts_chosen_and_removing_it_falls_back_to_content() {
    let mut map = room_map(10, 6);
    let area = ExportArea::new(CellCoord::new(0, 0), 4, 3).expect("a valid area");
    let mut history = History::default();
    history
        .execute(&mut map, EditCommand::SetExportArea { area: Some(area) })
        .expect("marks");
    let form = form(&map);
    assert_eq!(form.area(&map), AreaChoice::Marked);
    assert_eq!(form.summary(&map).expect("the area").area, area);
    history.undo(&mut map).expect("undoes");
    assert_eq!(form.area(&map), AreaChoice::Content);
    assert_eq!(form.summary(&map).expect("the content").area.columns(), 12);
}

#[test]
fn remembering_keeps_what_the_format_does_not_use() {
    let map = room_map(10, 6);
    let mut form = form(&map);
    form.choices.format = FormatChoice::Jpeg;
    form.choices.quality = Quality::new(60).expect("in range");
    let jpeg = form.options(&map).expect("exports");
    let memory = ExportMemory::default().remember(&jpeg);
    assert_eq!(memory.quality.get(), 60);
    form.choices = memory;
    form.choices.format = FormatChoice::Png;
    let png = form.options(&map).expect("exports");
    let after = memory.remember(&png);
    assert_eq!(after.format, FormatChoice::Png);
    assert_eq!(after.quality.get(), 60);
}

#[test]
fn the_grid_box_follows_the_map() {
    let map = room_map(10, 6);
    assert!(form(&map).options(&map).expect("exports").grid);
    let hidden = hide_grid(&map);
    assert!(!form(&hidden).options(&hidden).expect("exports").grid);
}

#[test]
fn an_export_with_the_grid_is_not_remembered_over_a_hidden_map_grid() {
    let map = room_map(10, 6);
    let with_grid = form(&map).options(&map).expect("exports");
    let memory = ExportMemory::default().remember(&with_grid);
    let hidden = hide_grid(&map);
    let next = ExportForm::new(&hidden, memory);
    assert!(!next.options(&hidden).expect("exports").grid);
}

#[test]
fn checking_the_grid_over_a_hidden_map_grid_holds_for_that_export_only() {
    let map = hide_grid(&room_map(10, 6));
    let mut checked = form(&map);
    checked.set_grid(true);
    let options = checked.options(&map).expect("exports");
    assert!(options.grid);
    let memory = ExportMemory::default().remember(&options);
    assert!(!ExportForm::new(&map, memory).grid());
    assert!(!map.grid().visible);
}

#[test]
fn the_master_image_follows_the_map_grid() {
    let mut map = room_map(10, 6);
    add_notes(&mut map, &["Armadilha"]);
    let hidden = hide_grid(&map);
    let mut form = form(&hidden);
    form.set_master(true);
    assert!(!form.options(&hidden).expect("exports").grid);
}
