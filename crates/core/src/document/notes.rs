mod icon;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::color::Color;
use super::ids::{LayerId, NoteId};
use super::map_document::MapDocument;
use crate::geometry::WorldPoint;

pub use icon::{NoteIcon, OutlineStep};

/// O texto de uma nota: puro, com 0..=2000 `char`, guardado como veio.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::NoteText;
///
/// assert_eq!(NoteText::new("Armadilha de fosso")?.as_str(), "Armadilha de fosso");
/// assert!(NoteText::new("").is_ok());
/// # Ok::<(), daidalos_core::document::NoteTextError>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NoteText(String);

/// Texto de nota comprido demais, citando o tamanho.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{NoteText, NoteTextError};
///
/// let refused = NoteText::new(&"a".repeat(2001));
/// assert_eq!(refused, Err(NoteTextError::Length { length: 2001 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NoteTextError {
    /// Mais de [`NoteText::MAX_CHARS`] caracteres.
    #[error("note text must be 0..={max} chars, got {length}", max = NoteText::MAX_CHARS)]
    Length {
        /// Quantos caracteres (`char`) o texto tem.
        length: usize,
    },
}

impl NoteText {
    /// Tamanho máximo, em `char`.
    pub const MAX_CHARS: usize = 2000;

    /// Aceita o texto como está, inclusive vazio e com espaço nas pontas.
    ///
    /// # Errors
    ///
    /// [`NoteTextError::Length`] acima de 2.000 `char`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::NoteText;
    ///
    /// assert!(NoteText::new(&"é".repeat(2000)).is_ok());
    /// ```
    pub fn new(text: &str) -> Result<Self, NoteTextError> {
        let length = text.chars().count();
        if length > Self::MAX_CHARS {
            return Err(NoteTextError::Length { length });
        }
        Ok(Self(text.to_owned()))
    }

    /// O texto.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::NoteText;
    ///
    /// assert_eq!(NoteText::default().as_str(), "");
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for NoteText {
    type Error = NoteTextError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<NoteText> for String {
    fn from(text: NoteText) -> Self {
        text.0
    }
}

/// Uma anotação do mestre: um pino numa posição do mundo, com texto, ícone e cor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Note, NoteIcon, NoteId, NoteText};
/// use daidalos_core::geometry::WorldPoint;
/// use uuid::Uuid;
///
/// let note = Note {
///     id: NoteId::from_uuid(Uuid::from_u128(1)),
///     position: WorldPoint::new(4.5, 2.5)?,
///     text: NoteText::new("Cofre do rei")?,
///     icon: NoteIcon::Treasure,
///     color: Color::rgb(0x8f, 0xae, 0x6b),
/// };
/// assert!(serde_json::to_string(&note)?.contains(r#""icon":"treasure""#));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    /// O id, único dentro do documento.
    pub id: NoteId,
    /// Onde o pino está, em células.
    pub position: WorldPoint,
    /// O que o mestre escreveu; pode estar vazio.
    pub text: NoteText,
    /// O desenho do pino.
    pub icon: NoteIcon,
    /// A cor do pino.
    pub color: Color,
}

/// Uma nota com o número do pino dela e a camada em que está.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument, NumberedNote, numbered_notes};
///
/// let map = MapDocument::new(DocumentName::new("Taverna")?);
/// let numbered: Vec<NumberedNote<'_>> = numbered_notes(&map);
/// assert!(numbered.is_empty());
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberedNote<'a> {
    /// O número do pino, a partir de 1.
    pub number: usize,
    /// A camada de Notas que guarda a nota.
    pub layer: LayerId,
    /// A nota.
    pub note: &'a Note,
}

/// As notas do mapa na ordem dos números: camadas de baixo para cima, ocultas
/// inclusive (ocultar uma não renumera as outras), e dentro da camada a ordem
/// do vetor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument, numbered_notes};
///
/// let map = MapDocument::new(DocumentName::new("Taverna")?);
/// assert!(numbered_notes(&map).is_empty());
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[must_use]
pub fn numbered_notes(map: &MapDocument) -> Vec<NumberedNote<'_>> {
    let layers = map.layers().iter();
    let notes = layers.flat_map(|layer| layer.notes().iter().map(|note| (layer.id(), note)));
    notes
        .zip(1..)
        .map(|((layer, note), number)| NumberedNote {
            number,
            layer,
            note,
        })
        .collect()
}

#[cfg(test)]
mod tests;
