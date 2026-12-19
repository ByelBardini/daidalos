use std::path::PathBuf;

use super::*;

/// Faixa horizontal do meio, coberta por toda folha e todo vidro.
const CORE_ROWS: std::ops::Range<u32> = 70..90;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let id = std::process::id();
        Self(std::env::temp_dir().join(format!("xtask-opening-{name}-{id}")))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn drawn(name: &str) -> RgbaImage {
    let sprite = SPRITES.iter().find(|sprite| sprite.name == name);
    (sprite.expect("known sprite").draw)()
}

fn alpha(art: &RgbaImage, x: u32, y: u32) -> u8 {
    art.get_pixel(x, y).0[3]
}

fn holes_in_the_core(art: &RgbaImage) -> usize {
    CORE_ROWS
        .flat_map(|y| (0..art.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| alpha(art, x, y) < 255)
        .count()
}

#[test]
fn writes_one_png_per_sprite_with_the_names_of_the_plan() {
    let dir = TempDir::new("names");
    write_art(&dir.0).unwrap();
    let mut names: Vec<String> = fs::read_dir(&dir.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "janela-grades.png",
            "janela-venezianas.png",
            "janela-vidro.png",
            "porta-dupla.png",
            "porta-grade.png",
            "porta-madeira.png",
            "porta-reforcada.png",
        ]
    );
}

#[test]
fn every_sprite_is_280_by_160_with_transparent_corners() {
    for sprite in &SPRITES {
        let art = (sprite.draw)();
        assert_eq!(art.dimensions(), (280, 160), "{}", sprite.name);
        for (x, y) in [(0, 0), (279, 0), (0, 159), (279, 159)] {
            assert_eq!(alpha(&art, x, y), 0, "{} at {x},{y}", sprite.name);
        }
    }
}

#[test]
fn every_sprite_but_the_grate_has_an_opaque_core_from_end_to_end() {
    for sprite in SPRITES.iter().filter(|one| one.name != "porta-grade") {
        let holes = holes_in_the_core(&(sprite.draw)());
        assert_eq!(holes, 0, "{}", sprite.name);
    }
}

#[test]
fn grate_has_see_through_gaps_between_its_bars() {
    let art = drawn("porta-grade");
    assert!(holes_in_the_core(&art) > 200);
    assert_eq!(alpha(&art, 140, 80), 255);
}

#[test]
fn double_door_is_a_single_leaf_with_the_handle_only_on_the_right() {
    let art = drawn("porta-dupla");
    assert!((100..180).all(|x| alpha(&art, x, 80) == 255));
    assert_eq!(alpha(&art, 254, 130), 255);
    assert!(alpha(&art, 25, 130) < 128);
}

#[test]
fn two_runs_write_the_same_bytes() {
    let (first, second) = (TempDir::new("first"), TempDir::new("second"));
    write_art(&first.0).unwrap();
    write_art(&second.0).unwrap();
    for sprite in &SPRITES {
        let file = format!("{}.png", sprite.name);
        let bytes = |dir: &TempDir| fs::read(dir.0.join(&file)).unwrap();
        assert!(bytes(&first) == bytes(&second), "{file}");
    }
}

#[test]
fn versioned_sprites_match_the_generator() {
    let root = crate::mockup::workspace_root().unwrap();
    for sprite in &SPRITES {
        let path = root.join(format!("app/assets/openings/{}.png", sprite.name));
        let saved = image::open(&path).map(|art| art.to_rgba8()).ok();
        assert!(saved == Some((sprite.draw)()), "{}", path.display());
    }
}

#[test]
fn argument_is_refused_quoting_it() {
    let error = run(&["extra".to_owned()]).unwrap_err();
    assert!(error.to_string().contains("extra"), "{error}");
}
