use serde::Deserialize;
use thiserror::Error;

use super::color::Color;
use super::grid::GridSettings;
use super::map_document::{DocumentName, SchemaVersion};

/// `schema_version` que este código não sabe ler, citando a versão achada.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::MigrationError;
///
/// assert_eq!(
///     MigrationError::FromTheFuture { found: 9 }.to_string(),
///     "map document schema_version must be <= 1, got 9",
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MigrationError {
    /// Versão mais nova que [`SchemaVersion::CURRENT`]: o arquivo veio de um
    /// app mais novo.
    #[error("map document schema_version must be <= {current}, got {found}", current = SchemaVersion::CURRENT.get())]
    FromTheFuture {
        /// A versão achada no documento.
        found: u32,
    },
    /// Versão que nunca existiu (hoje, só a 0).
    #[error("map document schema_version must be 1..={current}, got {found}", current = SchemaVersion::CURRENT.get())]
    Unknown {
        /// A versão achada no documento.
        found: u32,
    },
}

/// O documento como está gravado, em qualquer versão conhecida. Quando o
/// schema 2 mudar a forma, este tipo passa a aceitar as duas e `upgrade` faz
/// a ponte.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawMapDocument {
    pub(super) schema_version: u32,
    pub(super) name: DocumentName,
    pub(super) grid: GridSettings,
    pub(super) background: Color,
}

/// Aplica os passos de migração até [`SchemaVersion::CURRENT`]. Hoje não há
/// passo: o schema 1 passa como está.
pub(super) fn upgrade(raw: RawMapDocument) -> Result<RawMapDocument, MigrationError> {
    let found = raw.schema_version;
    if found == 0 {
        return Err(MigrationError::Unknown { found });
    }
    if found > SchemaVersion::CURRENT.get() {
        return Err(MigrationError::FromTheFuture { found });
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_at(schema_version: u32) -> RawMapDocument {
        RawMapDocument {
            schema_version,
            name: DocumentName::new("Taverna").unwrap(),
            grid: GridSettings::default(),
            background: Color::rgb(0, 0, 0),
        }
    }

    #[test]
    fn schema_1_passes_unchanged() {
        assert_eq!(upgrade(raw_at(1)), Ok(raw_at(1)));
    }

    #[test]
    fn future_version_refuses_citing_it() {
        let refused = upgrade(raw_at(2)).unwrap_err();
        assert_eq!(refused, MigrationError::FromTheFuture { found: 2 });
        assert_eq!(
            refused.to_string(),
            "map document schema_version must be <= 1, got 2"
        );
    }

    #[test]
    fn version_zero_is_unknown() {
        let refused = upgrade(raw_at(0)).unwrap_err();
        assert_eq!(refused, MigrationError::Unknown { found: 0 });
        assert_eq!(
            refused.to_string(),
            "map document schema_version must be 1..=1, got 0"
        );
    }
}
