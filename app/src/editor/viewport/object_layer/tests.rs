use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, ContentHash, DocumentName, GridSettings, LayerId, MapDocument, ObjectAssetId, ObjectId,
    ObjectRef, ObjectScale, ObjectSize, Opacity, PlacedObject, Rotation, Tint, TintStrength,
};
use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
use dioxus::prelude::*;
use uuid::Uuid;

use crate::editor::camera::{Camera, ViewportSize};
use crate::editor::viewport::{Viewport, ViewportProps};
use crate::services::{InMemoryObjectStore, ObjectPack, ObjectStore};

fn builtin(id: &str) -> ObjectRef {
    ObjectRef::Builtin {
        id: ObjectAssetId::new(id).expect("valid id"),
    }
}

fn object(n: u128, asset: ObjectRef, x: f32, y: f32) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(n)),
        asset,
        position: WorldPoint::new(x, y).expect("finite"),
        size: ObjectSize::new(2.0, 1.0).expect("valid size"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

fn map_with(objects: Vec<PlacedObject>) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").expect("valid name"));
    EditCommand::AddObjects {
        layer: LayerId::THIRD,
        objects,
    }
    .apply(&mut map)
    .expect("the objects layer takes them");
    map
}

fn render(map: MapDocument, store: Option<Arc<dyn ObjectStore>>) -> String {
    let origin = WorldPoint::new(0.0, 0.0).expect("finite");
    let zoom = PixelsPerCell::new(70.0).expect("in range");
    let props = ViewportProps::builder()
        .camera(Camera::new(origin, zoom))
        .size(ViewportSize::new(956.0, 718.0).expect("valid size"))
        .grid(GridSettings::default())
        .document(Some(Rc::new(map)))
        .build();
    let mut dom = VirtualDom::new_with_props(Viewport, props);
    if let Some(store) = store {
        dom.insert_any_root_context(Box::new(store));
    }
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn count(html: &str, needle: &str) -> usize {
    html.matches(needle).count()
}

#[test]
fn turned_and_mirrored_object_is_placed_by_the_camera() {
    let mut table = object(1, builtin("mesa-larga"), 4.0, 3.0);
    table.rotation = Rotation::new(90.0).expect("finite");
    table.flip_x = true;
    let html = render(map_with(vec![table]), None);
    let expected = "translate(280 210) rotate(90) scale(-140 70) translate(-0.5 -0.5)";
    assert!(html.contains(expected), "{html}");
    assert!(html.contains(r##"href="#obj-b-mesa-larga""##), "{html}");
}

#[test]
fn object_scale_and_vertical_mirror_change_the_size_on_screen() {
    let mut table = object(1, builtin("mesa-larga"), 4.0, 3.0);
    table.scale = ObjectScale::new(0.5).expect("in range");
    table.flip_y = true;
    let html = render(map_with(vec![table]), None);
    assert!(html.contains("scale(70 -35)"), "{html}");
}

#[test]
fn two_objects_of_one_asset_share_a_single_image() {
    let html = render(
        map_with(vec![
            object(1, builtin("barril"), 2.0, 2.0),
            object(2, builtin("barril"), 5.0, 2.0),
        ]),
        None,
    );
    assert_eq!(count(&html, "<image"), 1, "{html}");
    assert_eq!(count(&html, "<use"), 2, "{html}");
    assert!(html.contains(r#"id="obj-b-barril""#), "{html}");
    assert!(html.contains("href=\"data:image/png;base64,"), "{html}");
}

#[test]
fn object_out_of_the_view_is_not_drawn_nor_defined() {
    let html = render(
        map_with(vec![object(1, builtin("barril"), 100.0, 2.0)]),
        None,
    );
    assert_eq!(count(&html, "<use"), 0, "{html}");
    assert_eq!(count(&html, "<image"), 0, "{html}");
}

#[test]
fn object_crossing_the_edge_of_the_view_is_drawn() {
    let html = render(
        map_with(vec![object(1, builtin("barril"), -0.5, 2.0)]),
        None,
    );
    assert_eq!(count(&html, "<use"), 1, "{html}");
}

#[test]
fn hidden_layer_draws_no_object() {
    let mut map = map_with(vec![object(1, builtin("barril"), 2.0, 2.0)]);
    EditCommand::SetLayerVisible {
        id: LayerId::THIRD,
        visible: false,
    }
    .apply(&mut map)
    .expect("the layer exists");
    let html = render(map, None);
    assert_eq!(count(&html, "<use"), 0, "{html}");
    assert_eq!(count(&html, "<image"), 0, "{html}");
}

#[test]
fn layer_opacity_goes_to_the_group() {
    let mut map = map_with(vec![object(1, builtin("barril"), 2.0, 2.0)]);
    EditCommand::SetLayerOpacity {
        id: LayerId::THIRD,
        opacity: Opacity::new(0.5).expect("in range"),
    }
    .apply(&mut map)
    .expect("the layer exists");
    let html = render(map, None);
    assert!(
        html.contains(r#"<g class="map-layer" opacity="0.5"><use"#),
        "{html}"
    );
}

#[test]
fn imported_object_in_the_store_is_embedded() {
    let store = InMemoryObjectStore::default();
    let barrel = ObjectPack::find("barril").expect("in the pack");
    let hash = store.import(barrel.bytes, "Meu", 1.0).expect("valid").hash;
    let asset = ObjectRef::Upload { hash: hash.clone() };
    let map = map_with(vec![object(1, asset, 2.0, 2.0)]);
    let html = render(map, Some(Arc::new(store)));
    assert!(html.contains(&format!("obj-u-{}", hash.as_str())), "{html}");
    assert!(!html.contains("data-object-missing"), "{html}");
}

#[test]
fn missing_upload_is_a_dashed_box_with_a_question_mark() {
    let hash = ContentHash::from_hex(&"ab".repeat(32)).expect("valid hex");
    let map = map_with(vec![object(1, ObjectRef::Upload { hash }, 2.0, 2.0)]);
    let html = render(map, Some(Arc::new(InMemoryObjectStore::default())));
    assert!(html.contains(r#"data-object-missing="true""#), "{html}");
    assert!(html.contains(r#"class="object-missing__box""#), "{html}");
    assert!(html.contains(">?</text>"), "{html}");
    assert!(html.contains(r#"width="140" height="70""#), "{html}");
    assert_eq!(count(&html, "<use"), 0, "{html}");
}

#[test]
fn builtin_outside_the_pack_is_missing_too() {
    let html = render(
        map_with(vec![object(1, builtin("nao-existe"), 2.0, 2.0)]),
        None,
    );
    assert!(html.contains(r#"data-object-missing="true""#), "{html}");
}

fn tinted(n: u128, x: f32, color: (u8, u8, u8), strength: f32) -> PlacedObject {
    let mut barrel = object(n, builtin("barril"), x, 2.0);
    barrel.tint = Some(Tint {
        color: Color::rgb(color.0, color.1, color.2),
        strength: TintStrength::new(strength).expect("in range"),
    });
    barrel
}

#[test]
fn tinted_object_gets_the_filter_of_its_color() {
    let html = render(map_with(vec![tinted(1, 2.0, (255, 0, 0), 1.0)]), None);
    let matrix = "values=\"1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0\"";
    assert!(html.contains(matrix), "{html}");
    assert!(
        html.contains("color-interpolation-filters=\"sRGB\""),
        "{html}"
    );
    assert!(html.contains("type=\"matrix\""), "{html}");
    assert_eq!(count(&html, "filter=\"url(#tint-"), 1, "{html}");
}

#[test]
fn objects_with_the_same_tint_share_one_filter() {
    let map = map_with(vec![
        tinted(1, 2.0, (0, 0, 255), 0.5),
        tinted(2, 5.0, (0, 0, 255), 0.5),
    ]);
    let html = render(map, None);
    assert_eq!(count(&html, "<filter"), 1, "{html}");
    assert_eq!(count(&html, "filter=\"url(#tint-"), 2, "{html}");
}

#[test]
fn different_tints_get_one_filter_each() {
    let map = map_with(vec![
        tinted(1, 2.0, (0, 0, 255), 0.5),
        tinted(2, 5.0, (0, 0, 255), 0.6),
        tinted(3, 8.0, (0, 255, 0), 0.5),
    ]);
    let html = render(map, None);
    assert_eq!(count(&html, "<filter"), 3, "{html}");
}

#[test]
fn object_without_tint_has_no_filter_at_all() {
    let html = render(map_with(vec![object(1, builtin("barril"), 2.0, 2.0)]), None);
    assert!(!html.contains("filter"), "{html}");
}

#[test]
fn missing_tinted_object_is_the_marker_without_filter() {
    let mut ghost = tinted(1, 2.0, (255, 0, 0), 1.0);
    ghost.asset = builtin("nao-existe");
    let html = render(map_with(vec![ghost]), None);
    assert!(html.contains(r#"data-object-missing="true""#), "{html}");
    assert!(!html.contains("filter"), "{html}");
}
