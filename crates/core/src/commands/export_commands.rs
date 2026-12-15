//! A área de exportação como passo do desfazer: é do mapa, não de uma camada,
//! então não há trava nem id a conferir.

use super::EditCommand;
use crate::document::{ExportArea, MapDocument};

pub(super) fn set_export_area(document: &mut MapDocument, area: Option<ExportArea>) -> EditCommand {
    let previous = document.export_area();
    document.set_export_area(area);
    EditCommand::SetExportArea { area: previous }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::document_with_layers;
    use super::*;
    use crate::geometry::CellCoord;

    fn marked(columns: u32) -> ExportArea {
        ExportArea::new(CellCoord::new(-1, 2), columns, 18).unwrap()
    }

    fn assert_round_trip(before: &MapDocument, area: Option<ExportArea>) {
        let mut document = before.clone();
        let inverse = EditCommand::SetExportArea { area }
            .apply(&mut document)
            .unwrap();
        assert_eq!(document.export_area(), area);
        inverse.apply(&mut document).unwrap();
        assert_eq!(&document, before);
    }

    #[test]
    fn set_export_area_marks_swaps_and_removes_and_the_inverse_restores_the_document() {
        let unmarked = document_with_layers(1);
        assert_round_trip(&unmarked, Some(marked(24)));
        let mut with_area = unmarked.clone();
        with_area.set_export_area(Some(marked(24)));
        assert_round_trip(&with_area, Some(marked(30)));
        assert_round_trip(&with_area, None);
    }

    #[test]
    fn set_export_area_ignores_locked_layers_and_a_map_without_layers() {
        let mut locked = document_with_layers(2);
        for layer in locked.layers_mut() {
            layer.set_locked(true);
        }
        assert_round_trip(&locked, Some(marked(24)));
        assert_round_trip(&document_with_layers(1), Some(marked(24)));
        let mut empty = document_with_layers(1);
        empty.layers_mut().clear();
        assert_round_trip(&empty, Some(marked(24)));
    }
}
