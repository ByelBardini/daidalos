use daidalos_core::document::{Color, LightRadius, LightSource, ObjectSize};

use super::*;

fn parsed(json: &str) -> KitManifest {
    KitManifest::parse(json).unwrap()
}

fn refused(json: &str) -> ManifestProblem {
    KitManifest::parse(json).unwrap_err()
}

#[test]
fn empty_object_gives_every_default() {
    let manifest = parsed("{}");
    assert_eq!(manifest.name, None);
    assert_eq!(manifest.pixels_per_cell.get(), 200);
    assert!(manifest.objects.is_empty() && manifest.textures.is_empty());
}

#[test]
fn readme_manifest_is_read_whole() {
    let manifest = parsed(
        r##"{
          "nome": "Masmorra gelada",
          "px_por_celula": 256,
          "objetos": {
            "moveis/trono.png": { "nome": "Trono de gelo", "celulas": [2, 3] },
            "luzes/tocha.png": { "luz": { "cor": "#ffb45c", "raio": 6 } },
            "pilar.png": { "bloqueia_luz": true }
          },
          "texturas": { "texturas/gelo.png": { "nome": "Gelo rachado" } }
        }"##,
    );
    assert_eq!(manifest.name.as_deref(), Some("Masmorra gelada"));
    assert_eq!(manifest.pixels_per_cell.get(), 256);
    let throne = &manifest.objects["moveis/trono.png"];
    assert_eq!(throne.name.as_deref(), Some("Trono de gelo"));
    assert_eq!(throne.cells, Some(ObjectSize::new(2.0, 3.0).unwrap()));
    assert!(manifest.objects["pilar.png"].blocks_light);
    assert!(!throne.blocks_light);
    assert_eq!(
        manifest.textures["texturas/gelo.png"],
        Some("Gelo rachado".to_owned())
    );
}

#[test]
fn light_takes_color_and_radius_and_keeps_intensity_and_softness() {
    let manifest = parsed(r##"{"objetos":{"t.png":{"luz":{"cor":"#ffb45c","raio":6}}}}"##);
    let light = manifest.objects["t.png"].light.unwrap();
    assert_eq!(light.color, Color::rgb(0xff, 0xb4, 0x5c));
    assert_eq!(light.radius, LightRadius::new(6.0).unwrap());
    assert!((light.intensity.get() - 0.9).abs() < f32::EPSILON);
    assert!((light.softness.get() - 0.5).abs() < f32::EPSILON);
}

#[test]
fn light_without_fields_is_the_default_light() {
    let manifest = parsed(r#"{"objetos":{"t.png":{"luz":{}}}}"#);
    assert_eq!(manifest.objects["t.png"].light, Some(LightSource::DEFAULT));
}

#[test]
fn names_lose_the_spaces_at_the_ends() {
    let manifest = parsed(r#"{"nome":"  Gelo  "}"#);
    assert_eq!(manifest.name.as_deref(), Some("Gelo"));
}

#[test]
fn utf8_bom_from_notepad_is_accepted() {
    let manifest = parsed("\u{feff}{\"nome\":\"Gelo\"}");
    assert_eq!(manifest.name.as_deref(), Some("Gelo"));
}

#[test]
fn trailing_comma_is_refused_with_the_line_number() {
    let problem = refused("{\n  \"nome\": \"Gelo\",\n  \"px_por_celula\": 256,\n}");
    assert!(
        matches!(problem, ManifestProblem::Json { line: 4, .. }),
        "{problem}"
    );
}

#[test]
fn unknown_fields_are_refused_citing_the_field_at_every_level() {
    const CASES: [(&str, &str); 4] = [
        (r#"{"autor":"eu"}"#, "autor"),
        (r#"{"objetos":{"a.png":{"tamanho":2}}}"#, "tamanho"),
        (r#"{"objetos":{"a.png":{"luz":{"forca":1}}}}"#, "forca"),
        (r#"{"texturas":{"a.png":{"escala":2}}}"#, "escala"),
    ];
    for (json, field) in CASES {
        let problem = refused(json);
        assert!(problem.to_string().contains(field), "{json}: {problem}");
    }
}

#[test]
fn pixels_per_cell_accepts_both_ends_of_the_range() {
    assert_eq!(parsed(r#"{"px_por_celula":10}"#).pixels_per_cell.get(), 10);
    assert_eq!(
        parsed(r#"{"px_por_celula":1000}"#).pixels_per_cell.get(),
        1000
    );
}

#[test]
fn pixels_per_cell_outside_the_range_is_refused_citing_the_value() {
    for value in [9, 1001, -5] {
        let problem = refused(&format!(r#"{{"px_por_celula":{value}}}"#));
        assert_eq!(problem, ManifestProblem::PixelsPerCell { value });
    }
}

#[test]
fn cells_outside_the_range_are_refused_citing_the_value() {
    const CASES: [(&str, &str); 3] = [
        ("[0, 3]", "got 0"),
        ("[3, 41]", "got 41"),
        ("[0.05, 1]", "got 0.05"),
    ];
    for (cells, cited) in CASES {
        let problem = refused(&format!(
            r#"{{"objetos":{{"a.png":{{"celulas":{cells}}}}}}}"#
        ));
        assert!(matches!(problem, ManifestProblem::Cells { .. }), "{cells}");
        let text = problem.to_string();
        assert!(text.contains(cited) && text.contains("a.png"), "{text}");
    }
}

#[test]
fn color_that_is_not_hex_is_refused_citing_the_text() {
    let problem = refused(r#"{"objetos":{"a.png":{"luz":{"cor":"azul"}}}}"#);
    assert!(matches!(problem, ManifestProblem::Color { .. }));
    assert!(problem.to_string().contains("\"azul\""), "{problem}");
}

#[test]
fn radius_outside_the_core_range_is_refused_citing_the_value() {
    let problem = refused(r#"{"objetos":{"a.png":{"luz":{"raio":41}}}}"#);
    assert!(matches!(problem, ManifestProblem::Radius { .. }));
    assert!(problem.to_string().contains("got 41"), "{problem}");
}

#[test]
fn blank_control_or_too_long_names_are_refused_in_every_place() {
    let long = "a".repeat(81);
    for name in ["   ", "", "a\\nb", long.as_str()] {
        for json in [
            format!(r#"{{"nome":"{name}"}}"#),
            format!(r#"{{"objetos":{{"a.png":{{"nome":"{name}"}}}}}}"#),
            format!(r#"{{"texturas":{{"a.png":{{"nome":"{name}"}}}}}}"#),
        ] {
            let problem = refused(&json);
            assert!(matches!(problem, ManifestProblem::Name { .. }), "{json}");
        }
    }
}

#[test]
fn name_of_exactly_80_characters_is_accepted() {
    let name = "ã".repeat(80);
    let manifest = parsed(&format!(r#"{{"nome":"{name}"}}"#));
    assert_eq!(manifest.name, Some(name));
}

fn tagged(tags: &str) -> String {
    format!(r#"{{"objetos":{{"a.png":{{"tags":{tags}}}}}}}"#)
}

fn tags_of(json: &str) -> Vec<String> {
    let mut manifest = parsed(json);
    let rules = manifest.objects.remove("a.png").unwrap();
    rules.tags.into_iter().map(String::from).collect()
}

fn numbered_tags(count: usize) -> String {
    let tags: Vec<String> = (0..count).map(|index| format!("\"t{index}\"")).collect();
    format!("[{}]", tags.join(","))
}

#[test]
fn tags_are_trimmed_and_joined_ignoring_case_keeping_the_first_spelling() {
    let json = tagged(r#"[" Gelo ","Trono","GELO","gelo"]"#);
    assert_eq!(tags_of(&json), ["Gelo", "Trono"]);
}

#[test]
fn object_without_the_tags_field_has_none() {
    let without = tags_of(r#"{"objetos":{"a.png":{}}}"#);
    assert_eq!(without, Vec::<String>::new());
}

#[test]
fn twenty_tags_are_accepted_and_repeats_do_not_count() {
    assert_eq!(tags_of(&tagged(&numbered_tags(20))).len(), 20);
    let repeated = numbered_tags(20).replace(']', r#","T0"]"#);
    assert_eq!(tags_of(&tagged(&repeated)).len(), 20);
}

#[test]
fn twenty_one_tags_are_refused_citing_the_field_and_the_count() {
    let problem = refused(&tagged(&numbered_tags(21)));
    let text = problem.to_string();
    assert!(text.contains("objetos.a.png.tags"), "{text}");
    assert!(text.contains("at most 20 tags, got 21"), "{text}");
}

#[test]
fn blank_or_too_long_tag_is_refused_citing_the_field_and_the_value() {
    let long = "a".repeat(41);
    for tag in ["", "   ", long.as_str()] {
        let problem = refused(&tagged(&format!(r#"["ok","{tag}"]"#)));
        let text = problem.to_string();
        assert!(text.contains("objetos.a.png.tags"), "{text}");
        assert!(text.contains(&format!("{tag:?}")), "{text}");
    }
}

#[test]
fn texture_does_not_take_tags() {
    let problem = refused(r#"{"texturas":{"a.png":{"tags":["gelo"]}}}"#);
    assert!(
        problem.to_string().contains("unknown field `tags`"),
        "{problem}"
    );
}
