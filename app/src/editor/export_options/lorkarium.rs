//! O que o formulário escolhe para o `.lkmap`: a conta e os tetos são do core.

use daidalos_core::document::{LayerId, MapDocument};
use daidalos_core::export::{LorkariumError, LorkariumSummary, lorkarium_summary};
use thiserror::Error;

use super::{ExportForm, FormatChoice, PixelsRefused};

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
    /// Se os objetos da camada `layer` viram token.
    #[must_use]
    pub fn makes_tokens(&self, layer: LayerId) -> bool {
        self.tokens.contains(&layer)
    }

    /// Marca ou desmarca os objetos da camada como tokens.
    pub fn set_tokens(&mut self, layer: LayerId, tokens: bool) {
        self.tokens.retain(|&chosen| chosen != layer);
        if tokens {
            self.tokens.push(layer);
        }
    }

    /// As camadas de tokens que valem: as marcadas que saem, só no Lorkarium.
    pub(super) fn token_layers(&self) -> Vec<LayerId> {
        if self.choices.format != FormatChoice::Lorkarium {
            return Vec::new();
        }
        let tokens = self.tokens.iter().copied();
        tokens.filter(|&layer| self.includes(layer)).collect()
    }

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
    use crate::editor::export_options::ExportMemory;
    use crate::editor::export_options::fixtures::{add_notes, room_map};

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
    fn only_included_layers_of_the_lorkarium_format_become_tokens() {
        let map = room_map(10, 6);
        let mut form = form(&map);
        form.set_tokens(LayerId::THIRD, true);
        assert_eq!(form.token_layers(), [LayerId::THIRD]);
        form.set_layer(LayerId::THIRD, false);
        assert_eq!(form.token_layers(), Vec::<LayerId>::new());
        form.set_layer(LayerId::THIRD, true);
        form.choices.format = FormatChoice::Png;
        assert_eq!(form.token_layers(), Vec::<LayerId>::new());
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
