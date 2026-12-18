//! A nota selecionada na camada ativa: uma por vez.

use daidalos_core::document::{Layer, Note, NoteId};

use super::MapEditing;

impl MapEditing {
    /// A nota selecionada, da camada ativa.
    pub(crate) const fn note_selection(&self) -> Option<NoteId> {
        self.note_selection
    }

    /// Seleciona `id`, se é uma nota da camada ativa, no lugar de qualquer
    /// outra seleção.
    pub(crate) fn select_note(&mut self, id: NoteId) {
        self.clear_selection();
        self.note_selection = Some(id);
        self.keep_selection_in_active_layer();
    }

    /// As notas da camada ativa (vazio nas outras ou sem camada).
    pub(crate) fn active_notes(&self) -> &[Note] {
        self.active_layer_ref().map_or(&[], Layer::notes)
    }

    /// Esquece a nota selecionada que não está em `notes`.
    pub(super) fn keep_note_in(&mut self, notes: &[Note]) {
        self.note_selection = self
            .note_selection
            .filter(|id| notes.iter().any(|note| note.id == *id));
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{
        DocumentName, LayerId, LayerName, MapDocument, NoteIcon, NoteText,
    };
    use daidalos_core::geometry::WorldPoint;
    use uuid::Uuid;

    use super::*;

    fn note(number: u128) -> Note {
        Note {
            id: NoteId::from_uuid(Uuid::from_u128(number)),
            position: WorldPoint::new(2.0, 2.0).expect("finite"),
            text: NoteText::default(),
            icon: NoteIcon::Note,
            color: daidalos_core::document::Color::rgb(0xd8, 0xb2, 0x5a),
        }
    }

    /// Nota 1 na camada "Notas" (ativa) e nota 2 numa segunda camada de Notas.
    fn two_layers() -> MapEditing {
        let name = DocumentName::new("Cripta").expect("valid name");
        let mut editing = MapEditing::new(MapDocument::new(name));
        let add = EditCommand::AddNotes {
            layer: LayerId::FIFTH,
            notes: vec![note(1)],
        };
        editing.execute(add).unwrap();
        let name = LayerName::new("Segredos").expect("valid name");
        let layer = Layer::notes_layer(other_layer(), name);
        editing
            .execute(EditCommand::AddLayer { index: 5, layer })
            .unwrap();
        let add = EditCommand::AddNotes {
            layer: other_layer(),
            notes: vec![note(2)],
        };
        editing.execute(add).unwrap();
        editing.set_active_layer(LayerId::FIFTH);
        editing
    }

    fn other_layer() -> LayerId {
        LayerId::from_uuid(Uuid::from_u128(900))
    }

    #[test]
    fn the_active_notes_are_only_those_of_the_active_layer() {
        let editing = two_layers();
        assert_eq!(editing.active_notes(), [note(1)]);
    }

    #[test]
    fn a_note_of_the_active_layer_is_selected() {
        let mut editing = two_layers();
        editing.select_note(note(1).id);
        assert_eq!(editing.note_selection(), Some(note(1).id));
        assert!(editing.has_selection());
    }

    #[test]
    fn a_note_of_another_notes_layer_is_not_selected() {
        let mut editing = two_layers();
        editing.select_note(note(2).id);
        assert_eq!(editing.note_selection(), None);
    }

    #[test]
    fn changing_the_active_layer_clears_the_note() {
        let mut editing = two_layers();
        editing.select_note(note(1).id);
        editing.set_active_layer(other_layer());
        assert_eq!(editing.note_selection(), None);
    }

    #[test]
    fn undoing_the_creation_drops_the_selection_of_the_note() {
        let name = DocumentName::new("Cripta").expect("valid name");
        let mut editing = MapEditing::new(MapDocument::new(name));
        editing.set_active_layer(LayerId::FIFTH);
        let add = EditCommand::AddNotes {
            layer: LayerId::FIFTH,
            notes: vec![note(1)],
        };
        editing.execute(add).unwrap();
        editing.select_note(note(1).id);
        editing.undo().unwrap();
        assert_eq!(editing.note_selection(), None);
    }
}
