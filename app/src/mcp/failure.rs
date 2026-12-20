//! O erro de uma ferramenta: um texto em inglês que cita o valor recusado e o
//! que se esperava. Vai ao modelo como resultado com `isError`.

use std::fmt;

use daidalos_core::library::MAX_FOLDER_DEPTH;
use rmcp::model::{ContentBlock, IntoContents};

use crate::services::LibraryFailure;

/// Por que a ferramenta não fez o que foi pedido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolFailure {
    message: String,
}

impl ToolFailure {
    /// A mensagem pronta, que já cita o valor e o esperado.
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// O campo recusado: `reason` diz a forma esperada.
    pub(crate) fn invalid(field: &str, value: &dyn fmt::Debug, reason: &dyn fmt::Display) -> Self {
        Self::new(format!("invalid {field} {value:?}: {reason}"))
    }

    /// A recusa da biblioteca sobre `subject` (ex.: `map_id "m-1"`).
    pub(crate) fn library(failure: LibraryFailure, subject: &str) -> Self {
        let reason = match failure {
            LibraryFailure::NotFound => "not found, expected the id of an item that exists and \
                is not in the trash (see list_maps, list_folders, list_trash)"
                .to_owned(),
            LibraryFailure::VersionConflict => "the map changed elsewhere, expected the current \
                doc_version; call the tool again"
                .to_owned(),
            LibraryFailure::TagExists => {
                "a tag with this name already exists, expected a new name".to_owned()
            }
            LibraryFailure::FolderIntoItself => "a folder cannot move into itself or a \
                descendant, expected another parent_id"
                .to_owned(),
            LibraryFailure::FolderTooDeep => format!(
                "folders nest at most {MAX_FOLDER_DEPTH} levels, expected a shallower parent_id"
            ),
            LibraryFailure::Storage => "the local library cannot be read or written, expected a \
                readable database; try again"
                .to_owned(),
            LibraryFailure::Unexpected => "the library could not build the request".to_owned(),
        };
        Self::new(format!("{subject}: {reason}"))
    }

    /// A mesma recusa com o índice (a partir de 0) da operação da lista.
    #[allow(
        dead_code,
        reason = "para as ferramentas de edição, que recebem listas"
    )]
    pub(crate) fn at_operation(self, index: usize) -> Self {
        Self::new(format!("operation {index}: {}", self.message))
    }
}

impl fmt::Display for ToolFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl IntoContents for ToolFailure {
    fn into_contents(self) -> Vec<ContentBlock> {
        vec![ContentBlock::text(self.message)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_field_cites_the_value_and_the_shape() {
        let failure = ToolFailure::invalid("name", &"  ", &"expected 1..=80 characters");
        assert_eq!(
            failure.to_string(),
            r#"invalid name "  ": expected 1..=80 characters"#
        );
    }

    #[test]
    fn a_library_refusal_cites_the_subject() {
        let failure = ToolFailure::library(LibraryFailure::NotFound, r#"map_id "m-9""#);
        assert!(
            failure
                .to_string()
                .starts_with(r#"map_id "m-9": not found"#),
            "{failure}"
        );
    }

    #[test]
    fn a_batch_refusal_carries_the_operation_index() {
        let failure = ToolFailure::new("bad width").at_operation(2);
        assert_eq!(failure.to_string(), "operation 2: bad width");
    }

    #[test]
    fn the_refusal_reaches_the_model_as_text() {
        let contents = ToolFailure::new("nope").into_contents();
        assert_eq!(contents, vec![ContentBlock::text("nope")]);
    }
}
