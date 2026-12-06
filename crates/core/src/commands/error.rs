use thiserror::Error;
use uuid::Uuid;

use crate::document::{LayerId, ShapeId};

/// Por que um comando foi recusado. Comando recusado não muda o documento.
///
/// # Examples
///
/// ```
/// use daidalos_core::commands::CommandError;
/// use daidalos_core::document::LayerId;
///
/// assert_eq!(
///     CommandError::LayerNotFound { id: LayerId::FIRST }.to_string(),
///     "layer 00000000-0000-7000-8000-000000000001 not found in the map document",
/// );
/// assert_eq!(
///     CommandError::IndexOutOfRange { index: 5, len: 1 }.to_string(),
///     "layer index must be 0..=1, got 5",
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CommandError {
    /// Nenhuma camada do documento tem este id.
    #[error("layer {id} not found in the map document")]
    LayerNotFound {
        /// O id procurado.
        id: LayerId,
    },
    /// A camada está travada e recusa edição de forma.
    #[error("layer {id} is locked: unlock it before editing its shapes")]
    LayerLocked {
        /// O id da camada travada.
        id: LayerId,
    },
    /// Nenhuma forma da camada tem este id.
    #[error("shape {id} not found in the layer")]
    ShapeNotFound {
        /// O id procurado.
        id: ShapeId,
    },
    /// Posição de camada fora da lista. `len` é o tamanho da lista em que a
    /// camada entra (no mover, a lista sem ela), então a faixa é `0..=len`.
    #[error("layer index must be 0..={len}, got {index}")]
    IndexOutOfRange {
        /// A posição pedida.
        index: usize,
        /// O tamanho da lista em que a camada entra.
        len: usize,
    },
    /// O id (de camada ou de forma) já existe no documento.
    #[error("id {id} already exists in the map document")]
    DuplicateId {
        /// O id repetido.
        id: Uuid,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_id_cites_the_id() {
        let refused = CommandError::DuplicateId {
            id: Uuid::from_u128(9),
        };
        assert_eq!(
            refused.to_string(),
            "id 00000000-0000-0000-0000-000000000009 already exists in the map document"
        );
    }

    #[test]
    fn layer_locked_cites_the_id() {
        let refused = CommandError::LayerLocked { id: LayerId::FIRST };
        assert!(
            refused
                .to_string()
                .starts_with("layer 00000000-0000-7000-8000-000000000001 is locked"),
            "{refused}"
        );
    }
}
