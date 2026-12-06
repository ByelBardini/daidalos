//! A porta que sorteia os ids do documento (camadas e formas): o core só os
//! carrega, e o app é quem os gera.

use daidalos_core::document::{LayerId, ShapeId};
use uuid::Uuid;

/// Gera ids novos de camada e de forma; o fake é o `SequentialIdSource` dos testes.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use daidalos_app::services::{IdSource, UuidV7IdSource};
///
/// let ids: Arc<dyn IdSource> = Arc::new(UuidV7IdSource);
/// assert_ne!(ids.shape_id(), ids.shape_id());
/// ```
pub trait IdSource: Send + Sync {
    /// Um id de camada que o documento ainda não usa.
    fn layer_id(&self) -> LayerId;
    /// Um id de forma que o documento ainda não usa.
    fn shape_id(&self) -> ShapeId;
}

/// [`IdSource`] por UUID v7 (ordenado pelo tempo, como os ids do server): o
/// único lugar do app que chama `Uuid::now_v7`.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{IdSource, UuidV7IdSource};
///
/// assert_eq!(UuidV7IdSource.layer_id().as_uuid().get_version_num(), 7);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct UuidV7IdSource;

impl IdSource for UuidV7IdSource {
    fn layer_id(&self) -> LayerId {
        LayerId::from_uuid(Uuid::now_v7())
    }

    fn shape_id(&self) -> ShapeId {
        ShapeId::from_uuid(Uuid::now_v7())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_shape_ids_in_a_row_differ_and_are_version_7() {
        let first = UuidV7IdSource.shape_id().as_uuid();
        let second = UuidV7IdSource.shape_id().as_uuid();
        assert_ne!(first, second);
        assert_eq!(first.get_version_num(), 7);
        assert_eq!(second.get_version_num(), 7);
    }

    #[test]
    fn layer_ids_are_version_7() {
        assert_eq!(UuidV7IdSource.layer_id().as_uuid().get_version_num(), 7);
    }
}
