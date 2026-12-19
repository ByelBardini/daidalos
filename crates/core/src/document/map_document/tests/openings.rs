use super::*;

const WALL_WITH_SCHEMA_11_DOOR: &str = r##"{"id":"00000000-0000-0000-0000-000000000001","points":[[0.0,0.0],[6.0,0.0]],"closed":false,"thickness":0.2,"paint":{"kind":"color","color":"#5b564d"},"openings":[{"id":"00000000-0000-0000-0000-000000000002","kind":"door","segment":0,"center":0.5,"width":1.0}]}"##;

#[test]
fn schema_11_door_opens_as_12_with_the_default_sprite() {
    let wall = WALL_WITH_SCHEMA_11_DOOR;
    let layer = format!(
        r#"{{"id":"00000000-0000-7000-8000-000000000002","name":"Paredes","visible":true,"locked":false,"opacity":1.0,"content":{{"kind":"walls","walls":[{wall}]}}}}"#
    );
    let json = FLOOR_ONLY_JSON
        .replace(r#""schema_version":12"#, r#""schema_version":11"#)
        .replace(r#""layers":["#, &format!(r#""layers":[{layer},"#));
    let migrated = read(&json).unwrap();
    let door = &migrated.layers()[0].walls()[0].openings()[0];
    assert_eq!(door.sprite, OpeningSprite::DoorWood);
    assert!(!door.open && !door.flip_x && !door.flip_y);
    assert_eq!(migrated.schema_version().get(), 12);
}
