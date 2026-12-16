use daidalos_core::document::{Color, ObjectSize};

use super::*;

fn plan_of(paths: &[&str], manifest: Option<&str>) -> KitPlan {
    let paths: Vec<String> = paths.iter().map(|path| (*path).to_owned()).collect();
    KitPlan::from_folder("Masmorra Gelada", &paths, manifest)
}

fn only(path: &str) -> PlannedAsset {
    let mut plan = plan_of(&[path], None);
    assert_eq!(plan.entries.len(), 1, "{path}");
    plan.entries.remove(0)
}

fn size_of(width: u32, height: u32) -> Option<(f32, f32)> {
    let plan = plan_of(&["a.png"], None);
    let size = plan.object_size(&plan.entries[0], OriginalPixels { width, height });
    size.map(|size| (size.width(), size.height()))
}

fn assert_size(pixels: (u32, u32), expected: (f32, f32)) {
    let (width, height) = size_of(pixels.0, pixels.1).unwrap();
    let close = (width - expected.0).abs() < 1e-4 && (height - expected.1).abs() < 1e-4;
    assert!(
        close,
        "{pixels:?}: {width} x {height}, expected {expected:?}"
    );
}

#[test]
fn folder_without_manifest_gives_folder_name_and_200_pixels_without_problem() {
    let plan = plan_of(&[], None);
    assert_eq!(plan.name, "Masmorra Gelada");
    assert_eq!(plan.pixels_per_cell().get(), 200);
    assert_eq!(plan.problem, None);
}

#[test]
fn folder_name_is_trimmed_cut_at_80_characters_and_never_blank() {
    let long = "a".repeat(90);
    let cases = [
        ("  Gelo ", "Gelo".to_owned()),
        (long.as_str(), "a".repeat(80)),
        ("  ", "Kit".to_owned()),
    ];
    for (folder, expected) in cases {
        assert_eq!(
            KitPlan::from_folder(folder, &[], None).name,
            expected,
            "{folder:?}"
        );
    }
}

#[test]
fn image_at_the_root_is_an_object_without_group_named_by_its_stem() {
    let entry = only("trono.png");
    assert_eq!(entry.kind, KitAssetKind::Object);
    assert_eq!(entry.group, None);
    assert_eq!(entry.name, "trono");
    assert_eq!(entry.path, "trono.png");
    assert_eq!(
        (entry.cells, entry.light, entry.blocks_light),
        (None, None, false)
    );
}

#[test]
fn subfolders_become_the_group() {
    assert_eq!(only("moveis/trono.webp").group.as_deref(), Some("moveis"));
    let bench = only("moveis/madeira/banco.jpg");
    assert_eq!(bench.group.as_deref(), Some("moveis / madeira"));
    assert_eq!(bench.kind, KitAssetKind::Object);
}

#[test]
fn texturas_folder_holds_textures_whatever_the_case() {
    let ice = only("texturas/gelo.png");
    assert_eq!((ice.kind, ice.group), (KitAssetKind::Texture, None));
    let slab = only("Texturas/pisos/laje.PNG");
    assert_eq!(slab.kind, KitAssetKind::Texture);
    assert_eq!(slab.group.as_deref(), Some("pisos"));
    assert_eq!(slab.name, "laje");
}

#[test]
fn file_called_texturas_and_nested_texturas_folder_are_objects() {
    assert_eq!(only("texturas.png").kind, KitAssetKind::Object);
    assert_eq!(only("moveis/texturas/a.png").kind, KitAssetKind::Object);
}

#[test]
fn non_images_and_hidden_paths_stay_out() {
    let outside = [
        "leia-me.txt",
        ".DS_Store",
        ".ocultas/a.png",
        "kit.json",
        "moveis/.b.png",
        "png",
    ];
    for path in outside {
        assert!(plan_of(&[path], None).entries.is_empty(), "{path}");
    }
}

#[test]
fn jpeg_extension_is_an_image() {
    assert_eq!(only("banco.JPEG").name, "banco");
}

#[test]
fn order_is_root_then_groups_then_names_whatever_the_input_order() {
    let expected = [
        "Arca.png",
        "trono.png",
        "Armas/lanca.png",
        "moveis/banco.png",
        "moveis/Cama.png",
    ];
    let mut paths = expected;
    for _ in 0..expected.len() {
        paths.rotate_left(1);
        let plan = plan_of(&paths, None);
        let got: Vec<&str> = plan
            .entries
            .iter()
            .map(|entry| entry.path.as_str())
            .collect();
        assert_eq!(got, expected);
    }
}

#[test]
fn order_uses_the_manifest_name() {
    let manifest = r#"{"objetos":{"a.png":{"nome":"Zimbro"}}}"#;
    let plan = plan_of(&["a.png", "b.png"], Some(manifest));
    let got: Vec<&str> = plan
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(got, ["b", "Zimbro"]);
}

#[test]
fn long_file_stem_is_cut_at_80_characters() {
    let entry = only(&format!("{}.png", "a".repeat(90)));
    assert_eq!(entry.name, "a".repeat(80));
}

const FULL_MANIFEST: &str = r##"{
  "nome": "Masmorra gelada",
  "px_por_celula": 256,
  "objetos": {
    "moveis/trono.png": { "nome": "Trono de gelo", "celulas": [2, 3] },
    "luzes/tocha.png": { "luz": { "cor": "#ffb45c", "raio": 6 } },
    "pilar.png": { "bloqueia_luz": true }
  },
  "texturas": {
    "texturas/gelo.png": { "nome": "Gelo rachado" }
  }
}"##;

#[test]
fn full_manifest_names_the_kit_and_each_asset() {
    let paths = [
        "moveis/trono.png",
        "luzes/tocha.png",
        "pilar.png",
        "texturas/gelo.png",
    ];
    let plan = plan_of(&paths, Some(FULL_MANIFEST));
    assert_eq!(plan.name, "Masmorra gelada");
    assert_eq!(plan.pixels_per_cell().get(), 256);
    assert_eq!(plan.problem, None);
    let find = |path: &str| {
        plan.entries
            .iter()
            .find(|entry| entry.path == path)
            .unwrap()
    };
    assert_eq!(find("moveis/trono.png").name, "Trono de gelo");
    assert_eq!(
        find("moveis/trono.png").cells,
        Some(ObjectSize::new(2.0, 3.0).unwrap())
    );
    let light = find("luzes/tocha.png").light.unwrap();
    assert_eq!(light.color, Color::rgb(0xff, 0xb4, 0x5c));
    assert!((light.radius.get() - 6.0).abs() < f32::EPSILON);
    assert!(find("pilar.png").blocks_light);
    assert_eq!(find("texturas/gelo.png").name, "Gelo rachado");
}

#[test]
fn object_rules_do_not_apply_to_a_texture() {
    let manifest = r#"{"objetos":{"texturas/gelo.png":{"nome":"X","bloqueia_luz":true}}}"#;
    let plan = plan_of(&["texturas/gelo.png"], Some(manifest));
    assert_eq!(plan.entries[0].name, "gelo");
    assert!(!plan.entries[0].blocks_light);
}

#[test]
fn entry_citing_a_missing_file_is_ignored_and_the_rest_applies() {
    let manifest = r#"{"objetos":{"sumiu.png":{"nome":"X"},"a.png":{"nome":"Arca"}}}"#;
    let plan = plan_of(&["a.png"], Some(manifest));
    assert_eq!(plan.problem, None);
    assert_eq!(plan.entries.len(), 1);
    assert_eq!(plan.entries[0].name, "Arca");
}

#[test]
fn trailing_comma_gives_the_default_plan_and_a_problem_with_the_line() {
    let manifest = "{\n  \"nome\": \"Outro\",\n}";
    let plan = plan_of(&["a.png"], Some(manifest));
    assert_eq!(plan.name, "Masmorra Gelada");
    assert_eq!(plan.entries.len(), 1);
    assert!(matches!(
        plan.problem,
        Some(ManifestProblem::Json { line: 3, .. })
    ));
}

#[test]
fn invalid_manifest_gives_the_default_plan_and_a_problem_citing_the_value() {
    const CASES: [(&str, &str); 6] = [
        (r#""autor": "eu""#, "autor"),
        (r#""px_por_celula": 9"#, "got 9"),
        (r#""px_por_celula": 1001"#, "got 1001"),
        (r#""objetos": {"a.png": {"celulas": [0, 3]}}"#, "got 0"),
        (r#""objetos": {"a.png": {"luz": {"cor": "azul"}}}"#, "azul"),
        (r#""objetos": {"a.png": {"nome": "   "}}"#, "\"   \""),
    ];
    for (field, cited) in CASES {
        let manifest = format!(r#"{{"nome": "Outro", {field}}}"#);
        let plan = plan_of(&["a.png"], Some(&manifest));
        assert_eq!(plan.name, "Masmorra Gelada", "{field}");
        assert_eq!(plan.pixels_per_cell().get(), 200, "{field}");
        assert_eq!(plan.entries[0].name, "a", "{field}");
        let problem = plan.problem.unwrap().to_string();
        assert!(problem.contains(cited), "{field}: {problem}");
    }
}

#[test]
fn size_comes_from_the_original_pixels() {
    assert_size((400, 200), (2.0, 1.0));
}

#[test]
fn size_uses_the_manifest_pixels_per_cell() {
    let plan = plan_of(&["a.png"], Some(r#"{"px_por_celula":100}"#));
    let pixels = OriginalPixels {
        width: 400,
        height: 200,
    };
    assert_eq!(
        plan.object_size(&plan.entries[0], pixels),
        ObjectSize::new(4.0, 2.0).ok()
    );
}

#[test]
fn manifest_cells_beat_the_pixels() {
    let plan = plan_of(
        &["a.png"],
        Some(r#"{"objetos":{"a.png":{"celulas":[2,3]}}}"#),
    );
    let pixels = OriginalPixels {
        width: 400,
        height: 200,
    };
    assert_eq!(
        plan.object_size(&plan.entries[0], pixels),
        ObjectSize::new(2.0, 3.0).ok()
    );
}

#[test]
fn too_big_shrinks_keeping_the_proportion() {
    assert_size((16_000, 8_000), (40.0, 20.0));
    assert_size((8_000, 16_000), (20.0, 40.0));
}

#[test]
fn too_small_grows_to_the_minimum() {
    assert_size((10, 10), (0.1, 0.1));
    assert_size((10, 30), (0.1, 0.3));
}

#[test]
fn proportion_that_fits_neither_end_has_no_size() {
    assert_eq!(size_of(16_000, 20), None);
    assert_eq!(size_of(20, 16_000), None);
}

#[test]
fn proportion_of_exactly_400_to_1_fits() {
    assert_size((8_000, 20), (40.0, 0.1));
}

#[test]
fn zero_or_absurd_pixels_have_no_size() {
    assert_eq!(size_of(0, 10), None);
    assert_eq!(size_of(10, 0), None);
    assert_eq!(size_of(70_000, 70_000), None);
}
