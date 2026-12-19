use thiserror::Error;
use uuid::Uuid;

use crate::document::{AreaId, LayerId, LightId, NoteId, ObjectId, ShapeId, WallId};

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
    /// Nenhuma parede da camada tem este id.
    #[error("wall {id} not found in the layer")]
    WallNotFound {
        /// O id procurado.
        id: WallId,
    },
    /// Nenhum objeto da camada tem este id.
    #[error("object {id} not found in the layer")]
    ObjectNotFound {
        /// O id procurado.
        id: ObjectId,
    },
    /// Nenhuma luz da camada tem este id.
    #[error("light {id} not found in the layer")]
    LightNotFound {
        /// O id procurado.
        id: LightId,
    },
    /// Nenhuma área de luz da camada tem este id.
    #[error("light area {id} not found in the layer")]
    AreaNotFound {
        /// O id procurado.
        id: AreaId,
    },
    /// Nenhuma nota da camada tem este id.
    #[error("note {id} not found in the layer")]
    NoteNotFound {
        /// O id procurado.
        id: NoteId,
    },
    /// O comando é de outro tipo de camada (forma só no Chão, parede só nas
    /// Paredes, objeto só nos Objetos, luz e área só na Iluminação, nota só
    /// nas Notas).
    #[error("layer {id} cannot take this edit: expected a {expected} layer")]
    WrongLayerKind {
        /// A camada recusada.
        id: LayerId,
        /// O tipo que o comando pede: `floor`, `walls`, `objects`, `lighting` ou `notes`.
        expected: &'static str,
    },
    /// Posição repetida ou fora da camada de `len` itens, ao mudar a ordem
    /// (formas, paredes e objetos).
    #[error("item position must be distinct and below {len}, got {index}")]
    ObjectPositionOutOfRange {
        /// A posição pedida.
        index: usize,
        /// Quantos itens a camada tem.
        len: usize,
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
    /// O id (de camada, forma, parede, abertura, objeto, luz, área ou nota) já existe
    /// no documento.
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
    fn wrong_layer_kind_cites_the_layer_and_the_expected_kind() {
        let refused = CommandError::WrongLayerKind {
            id: LayerId::FIRST,
            expected: "walls",
        };
        assert_eq!(
            refused.to_string(),
            "layer 00000000-0000-7000-8000-000000000001 cannot take this edit: expected a walls layer"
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
