//! O que o formulário escolhe para o `.lkmap`: a conta e os tetos são do core.

use daidalos_core::document::MapDocument;
use daidalos_core::export::{LorkariumError, LorkariumSummary, lorkarium_summary};
use thiserror::Error;

use super::{ExportForm, PixelsRefused};

/// Por que o `.lkmap` não sai com as escolhas de agora.
#[derive(Debug, Error)]
pub enum LorkariumRefusal {
    /// "outro" fora da faixa.
    #[error(transparent)]
    Pixels(#[from] PixelsRefused),
    /// O que o core recusa: nada desenhado ou um teto do Lorkarium.
    #[error(transparent)]
    Map(#[from] LorkariumError),
}

impl ExportForm {
    /// O que o `.lkmap` levaria, pelas regras do core.
    ///
    /// # Errors
    ///
    /// [`LorkariumRefusal`] quando "outro" está fora da faixa ou o mapa não
    /// cabe no Lorkarium.
    pub fn lorkarium_summary(
        &self,
        map: &MapDocument,
    ) -> Result<LorkariumSummary, LorkariumRefusal> {
        let pixels_per_cell = self.pixels_per_cell()?;
        let options = self.core_options(map, pixels_per_cell);
        Ok(lorkarium_summary(map, &options)?)
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::LayerId;

    use super::*;
    use crate::editor::export_options::fixtures::{add_notes, room_map};
    use crate::editor::export_options::{ExportMemory, FormatChoice};

    fn form(map: &MapDocument) -> ExportForm {
        let memory = ExportMemory {
            format: FormatChoice::Lorkarium,
            ..ExportMemory::default()
        };
        ExportForm::new(map, memory)
    }

    #[test]
    fn choosing_lorkarium_leaves_the_master_image_and_the_notes_out() {
        let mut map = room_map(10, 6);
        add_notes(&mut map, &["armadilha"]);
        let mut form = form(&map);
        form.set_master(true);
        let options = form.options(&map).expect("the map fits");
        assert!(!options.layers.contains(&LayerId::FIFTH), "{options:?}");
    }

    #[test]
    fn a_map_over_100_cells_cannot_be_exported_to_lorkarium() {
        let map = room_map(118, 78);
        assert!(form(&map).options(&map).is_none());
        assert!(matches!(
            form(&map).lorkarium_summary(&map),
            Err(LorkariumRefusal::Map(LorkariumError::TooManyCells {
                columns: 120,
                rows: 80
            }))
        ));
    }
}
