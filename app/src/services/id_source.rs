//! A porta que sorteia os ids: os do documento (camadas, formas…), que o core
//! só carrega, e os da biblioteca local (mapas, pastas e tags).

use daidalos_api::library::{FolderId, MapId, TagId};
use daidalos_core::document::{
    AreaId, GroupId, LayerId, LightId, NoteId, ObjectId, OpeningId, ShapeId, WallId,
};
use uuid::Uuid;

/// Gera ids novos do documento e da biblioteca; o fake é o `SequentialIdSource`
/// dos testes.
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
    /// Um id de parede que o documento ainda não usa.
    fn wall_id(&self) -> WallId;
    /// Um id de porta ou janela que a parede ainda não usa.
    fn opening_id(&self) -> OpeningId;
    /// Um id de objeto que o documento ainda não usa.
    fn object_id(&self) -> ObjectId;
    /// Um id de ponto de luz que o documento ainda não usa.
    fn light_id(&self) -> LightId;
    /// Um id de área de luz que o documento ainda não usa.
    fn area_id(&self) -> AreaId;
    /// Um id de nota que o documento ainda não usa.
    fn note_id(&self) -> NoteId;
    /// Um id de grupo que o documento ainda não usa.
    fn group_id(&self) -> GroupId;
    /// Um id de mapa que a biblioteca ainda não usa.
    fn map_id(&self) -> MapId;
    /// Um id de pasta que a biblioteca ainda não usa.
    fn folder_id(&self) -> FolderId;
    /// Um id de tag que a biblioteca ainda não usa.
    fn tag_id(&self) -> TagId;
}

/// [`IdSource`] por UUID v7 (ordenado pelo tempo): o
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

    fn wall_id(&self) -> WallId {
        WallId::from_uuid(Uuid::now_v7())
    }

    fn opening_id(&self) -> OpeningId {
        OpeningId::from_uuid(Uuid::now_v7())
    }

    fn object_id(&self) -> ObjectId {
        ObjectId::from_uuid(Uuid::now_v7())
    }

    fn light_id(&self) -> LightId {
        LightId::from_uuid(Uuid::now_v7())
    }

    fn area_id(&self) -> AreaId {
        AreaId::from_uuid(Uuid::now_v7())
    }

    fn note_id(&self) -> NoteId {
        NoteId::from_uuid(Uuid::now_v7())
    }

    fn group_id(&self) -> GroupId {
        GroupId::from_uuid(Uuid::now_v7())
    }

    fn map_id(&self) -> MapId {
        MapId::new(Uuid::now_v7().to_string())
    }

    fn folder_id(&self) -> FolderId {
        FolderId::new(Uuid::now_v7().to_string())
    }

    fn tag_id(&self) -> TagId {
        TagId::new(Uuid::now_v7().to_string())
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
    fn light_and_area_ids_are_fresh_version_7() {
        let ids = UuidV7IdSource;
        assert_ne!(ids.light_id(), ids.light_id());
        assert_eq!(ids.light_id().as_uuid().get_version_num(), 7);
        assert_eq!(ids.area_id().as_uuid().get_version_num(), 7);
    }

    #[test]
    fn note_ids_are_fresh_version_7() {
        let ids = UuidV7IdSource;
        assert_ne!(ids.note_id(), ids.note_id());
        assert_eq!(ids.note_id().as_uuid().get_version_num(), 7);
    }

    #[test]
    fn group_ids_are_fresh_version_7() {
        let ids = UuidV7IdSource;
        assert_ne!(ids.group_id(), ids.group_id());
        assert_eq!(ids.group_id().as_uuid().get_version_num(), 7);
    }

    #[test]
    fn library_ids_are_fresh_version_7_text() {
        let ids = UuidV7IdSource;
        let texts = [
            ids.map_id().to_string(),
            ids.folder_id().to_string(),
            ids.tag_id().to_string(),
        ];
        for text in &texts {
            assert_eq!(
                Uuid::parse_str(text).unwrap().get_version_num(),
                7,
                "{text}"
            );
        }
        assert_ne!(ids.map_id(), ids.map_id());
    }

    #[test]
    fn layer_ids_are_version_7() {
        assert_eq!(UuidV7IdSource.layer_id().as_uuid().get_version_num(), 7);
    }
}
