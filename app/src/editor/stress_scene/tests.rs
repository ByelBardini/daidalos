use daidalos_core::document::{GridSettings, Layer};
use daidalos_core::geometry::PixelsPerCell;
use daidalos_core::lighting::{light_scene, nudge_off_walls};
use dioxus::prelude::*;

use super::*;
use crate::editor::camera::{Camera, ViewportSize};
use crate::editor::viewport::{Viewport, ViewportProps};

fn inside_map(cell: CellCoord, last: i32) -> bool {
    (0..=last).contains(&cell.x()) && (0..=last).contains(&cell.y())
}

#[test]
fn seed_7_has_the_spec_sizes() {
    let scene = StressScene::generate(7);
    assert_eq!(scene.objects().len(), 3_000);
    assert_eq!(scene.walls().len(), 300);
}

#[test]
fn every_object_is_centred_on_a_cell_of_the_200_by_200_map() {
    let scene = StressScene::generate(7);
    let on_a_cell_centre =
        |value: f32| (0.5..200.0).contains(&value) && (value.fract() - 0.5).abs() < 1e-6;
    let outside: Vec<_> = scene
        .objects()
        .iter()
        .map(|object| object.position)
        .filter(|at| !(on_a_cell_centre(at.x()) && on_a_cell_centre(at.y())))
        .collect();
    assert!(outside.is_empty(), "{outside:?}");
}

#[test]
fn objects_are_the_whole_pack_at_the_pack_sizes() {
    let scene = StressScene::generate(7);
    let mut used = std::collections::HashSet::new();
    for object in scene.objects() {
        let in_pack = match &object.asset {
            ObjectRef::Builtin { id } => ObjectPack::find_id(id),
            ObjectRef::Upload { .. } => None,
        }
        .expect("object of the pack");
        assert_eq!(object.size, in_pack.size(), "{}", in_pack.id);
        used.insert(in_pack.id);
    }
    assert_eq!(used.len(), ObjectPack::all().len());
}

#[test]
fn object_ids_are_unique() {
    let scene = StressScene::generate(7);
    let ids: std::collections::HashSet<_> =
        scene.objects().iter().map(|object| object.id).collect();
    assert_eq!(ids.len(), 3_000);
}

#[test]
fn every_wall_corner_is_on_the_map() {
    let scene = StressScene::generate(7);
    let outside: Vec<_> = scene
        .walls()
        .iter()
        .filter(|wall| {
            !wall
                .corners
                .iter()
                .all(|&corner| inside_map(corner, STRESS_SCENE_CELLS))
        })
        .collect();
    assert!(outside.is_empty(), "{outside:?}");
}

#[test]
fn every_wall_has_2_to_4_corners() {
    let scene = StressScene::generate(7);
    let counts: Vec<usize> = scene
        .walls()
        .iter()
        .map(|wall| wall.corners.len())
        .collect();
    assert!(
        counts.iter().all(|count| (2..=4).contains(count)),
        "{counts:?}"
    );
    assert!(counts.contains(&2) && counts.contains(&4), "{counts:?}");
}

#[test]
fn every_wall_segment_is_orthogonal() {
    let scene = StressScene::generate(7);
    for wall in scene.walls() {
        for pair in wall.corners.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            assert!(from.x() == to.x() || from.y() == to.y(), "{wall:?}");
            assert_ne!(from, to, "{wall:?}");
        }
    }
}

#[test]
fn same_seed_gives_the_same_scene() {
    assert_eq!(StressScene::generate(7), StressScene::generate(7));
}

#[test]
fn different_seeds_give_different_scenes() {
    assert_ne!(StressScene::generate(7), StressScene::generate(8));
}

#[test]
fn seed_zero_does_not_stall_the_generator() {
    let scene = StressScene::generate(0);
    let first = scene.objects()[0].position;
    assert!(
        scene
            .objects()
            .iter()
            .any(|object| object.position != first)
    );
}

fn visible_lights(origin: f32, zoom: f32) -> usize {
    let document = StressScene::generate(7).lit_document();
    let width = 956.0 / zoom;
    let height = 720.0 / zoom;
    document
        .layers()
        .iter()
        .flat_map(Layer::lights)
        .filter(|light| {
            let (x, y) = (light.position.x(), light.position.y());
            (origin..origin + width).contains(&x) && (origin..origin + height).contains(&y)
        })
        .count()
}

#[test]
fn lit_document_has_the_lighting_on_and_100_lights() {
    let document = StressScene::generate(7).lit_document();
    assert!(document.lighting().enabled);
    let lights: usize = document
        .layers()
        .iter()
        .map(|layer| layer.lights().len())
        .sum();
    assert_eq!(lights, 100);
    let scene = light_scene(&document).expect("lighting on");
    assert_eq!(scene.lights.len(), 100);
}

#[test]
fn same_seed_gives_the_same_lights() {
    let lights = |seed| -> Vec<PointLight> {
        let document = StressScene::generate(seed).lit_document();
        document
            .layers()
            .iter()
            .flat_map(Layer::lights)
            .copied()
            .collect()
    };
    assert_eq!(lights(7), lights(7));
    assert_ne!(lights(7), lights(8));
}

#[test]
fn blockers_come_from_the_catalog() {
    let scene = StressScene::generate(7);
    for object in scene.objects() {
        let in_pack = match &object.asset {
            ObjectRef::Builtin { id } => ObjectPack::find_id(id),
            ObjectRef::Upload { .. } => None,
        }
        .expect("object of the pack");
        assert_eq!(
            object.blocks_light,
            in_pack.blocks_light(),
            "{}",
            in_pack.id
        );
        assert_eq!(object.light, None);
    }
    assert!(scene.objects().iter().any(|object| object.blocks_light));
}

#[test]
fn lit_document_holds_the_same_walls_and_objects() {
    let scene = StressScene::generate(7);
    let document = scene.lit_document();
    let walls: usize = document
        .layers()
        .iter()
        .map(|layer| layer.walls().len())
        .sum();
    let objects: Vec<_> = document.layers().iter().flat_map(Layer::objects).collect();
    assert_eq!(walls, 300);
    assert!(objects.iter().copied().eq(scene.objects()));
}

#[test]
fn viewport_lights_the_stress_scene() {
    let camera = Camera::new(
        WorldPoint::new(-1.0, -1.0).expect("finite"),
        PixelsPerCell::new(17.5).expect("in range"),
    );
    let props = ViewportProps::builder()
        .camera(camera)
        .size(ViewportSize::new(956.0, 718.0).expect("valid size"))
        .grid(GridSettings::default())
        .scene(Some(Rc::new(StressScene::generate(7))))
        .build();
    let mut dom = VirtualDom::new_with_props(Viewport, props);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let at = |class: &str| html.find(class).expect(class);
    assert!(at("class=\"stress-scene\"") < at("class=\"lighting\""));
    assert!(at("class=\"lighting\"") < at("class=\"viewport-grid\""));
    assert!(html.contains("class=\"lighting-light\""));
}

/// Medição (spec §9): `cargo test --release -p daidalos-app --lib
/// stress_scene -- --ignored --nocapture`.
#[test]
#[ignore = "medição de tempo, rodar em release"]
fn measure_light_scene_after_an_edit() {
    let document = StressScene::generate(7).lit_document();
    let mut millis: Vec<f64> = (0..21)
        .map(|_| {
            let start = std::time::Instant::now();
            let scene = light_scene(std::hint::black_box(&document));
            std::hint::black_box(scene);
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    millis.sort_by(f64::total_cmp);
    println!(
        "light_scene: median {:.2} ms, min {:.2}, max {:.2}",
        millis[10], millis[0], millis[20]
    );
    // A prévia da dispersão encosta cada objeto aceso, um por vez (até 500).
    let at = WorldPoint::new(100.0, 100.0).expect("finite");
    let start = std::time::Instant::now();
    for _ in 0..500 {
        std::hint::black_box(nudge_off_walls(std::hint::black_box(at), at, &document));
    }
    println!(
        "500 nudge_off_walls: {:.2} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    println!(
        "lights in view: 100% {}, 25% {}, 14% {}",
        visible_lights(90.0, 70.0),
        visible_lights(-1.0, 17.5),
        visible_lights(-1.0, 10.0)
    );
}
