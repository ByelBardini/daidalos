use super::*;
use crate::document::{
    GroupId, ObjectAssetId, ObjectId, ObjectRef, ObjectScale, ObjectSize, PlacedObject, Rotation,
};

fn barrel(id: u128, group: Option<GroupId>) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(id)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").unwrap(),
        },
        position: point(2.0, 2.0),
        size: ObjectSize::new(1.0, 1.0).unwrap(),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group,
    }
}

fn two_barrels(group: Option<GroupId>) -> MapDocument {
    let id = LayerId::from_uuid(Uuid::from_u128(3));
    let mut layer = Layer::objects_layer(id, LayerName::new("Objetos").unwrap());
    *layer.objects_mut().unwrap() = vec![barrel(1, group), barrel(2, group)];
    crypt_with(vec![layer])
}

#[test]
fn items_sharing_a_group_id_are_not_refused_as_duplicates() {
    let map = two_barrels(Some(GroupId::from_uuid(Uuid::from_u128(9))));
    assert_eq!(read(&serde_json::to_string(&map).unwrap()).unwrap(), map);
}

#[test]
fn schema_10_opens_as_current_without_tint_or_group() {
    let current = serde_json::to_string(&two_barrels(None)).unwrap();
    let old = current.replace(r#""schema_version":12"#, r#""schema_version":10"#);
    let migrated = read(&old).unwrap();
    assert_eq!(migrated, two_barrels(None));
    let written = serde_json::to_string(&migrated).unwrap();
    assert!(written.starts_with(r#"{"schema_version":12,"#), "{written}");
}
