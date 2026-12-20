use std::fs;
use std::path::{Path, PathBuf};

use image::{ImageReader, Rgb, RgbImage};

use super::*;

const SCALES: [(u32, u32, u32); 4] = [
    (100, 288, 144),
    (125, 360, 180),
    (150, 432, 216),
    (200, 576, 288),
];

/// Pasta temporária de um teste, apagada no fim.
struct ArtDir(PathBuf);

impl ArtDir {
    fn new(name: &str) -> Self {
        let id = std::process::id();
        Self(std::env::temp_dir().join(format!("xtask-installer-{name}-{id}")))
    }
}

impl Drop for ArtDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_path(relative: &str) -> PathBuf {
    crate::mockup::workspace_root().unwrap().join(relative)
}

fn generated(name: &str) -> ArtDir {
    let dir = ArtDir::new(name);
    write_art(&repo_path("app/assets/brand/png"), &dir.0).unwrap();
    dir
}

fn open_rgb(path: &Path) -> RgbImage {
    ImageReader::open(path).unwrap().decode().unwrap().to_rgb8()
}

fn nsis_source(name: &str) -> String {
    fs::read_to_string(repo_path("app/installer").join(name)).unwrap_or_default()
}

fn is_nsis(file: &Path) -> bool {
    file.extension()
        .is_some_and(|ext| ext == "nsi" || ext == "nsh")
}

/// Todo `.nsi`/`.nsh` do instalador, com o nome.
fn nsis_sources() -> Vec<(String, String)> {
    let entries = fs::read_dir(repo_path("app/installer"))
        .into_iter()
        .flatten();
    entries
        .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
        .filter(|name| is_nsis(Path::new(name)))
        .map(|name| (name.clone(), nsis_source(&name)))
        .collect()
}

#[test]
fn art_has_one_24_bit_bmp_per_display_scale() {
    let dir = generated("sizes");
    for (scale, width, height) in SCALES {
        let bytes = fs::read(dir.0.join(format!("hero-{scale}.bmp"))).unwrap();
        assert_eq!(&bytes[..2], b"BM", "escala {scale}");
        assert_eq!(u16::from_le_bytes([bytes[28], bytes[29]]), 24);
        let art = open_rgb(&dir.0.join(format!("hero-{scale}.bmp")));
        assert_eq!(art.dimensions(), (width, height), "escala {scale}");
    }
}

#[test]
fn art_shows_the_brand_over_the_panel_color() {
    let dir = generated("colors");
    let art = open_rgb(&dir.0.join("hero-200.bmp"));
    assert_eq!(*art.get_pixel(0, 0), Rgb([0x0c, 0x0e, 0x11]));
    let gold = Rgb([0xc5, 0xa4, 0x6d]);
    let gold_rows: Vec<u32> = art
        .enumerate_pixels()
        .filter(|(_, _, pixel)| **pixel == gold)
        .map(|(_, y, _)| y)
        .collect();
    // A asa em cima e o nome embaixo, como na tela aprovada.
    assert!(gold_rows.iter().any(|&y| y < 144), "sem a asa em cima");
    assert!(gold_rows.iter().any(|&y| y > 200), "sem o nome embaixo");
}

#[test]
fn committed_art_matches_the_scales() {
    for (scale, width, height) in SCALES {
        let path = repo_path(&format!("app/installer/art/hero-{scale}.bmp"));
        let size = ImageReader::open(&path)
            .ok()
            .and_then(|reader| reader.into_dimensions().ok());
        assert_eq!(size, Some((width, height)), "{}", path.display());
    }
}

#[test]
fn run_refuses_arguments_quoting_them() {
    let error = run(&["fora".to_owned()]).unwrap_err().to_string();
    assert!(error.contains("fora"), "{error}");
}

#[test]
fn template_includes_the_hooks_and_every_staged_file() {
    let template = nsis_source("installer.nsi");
    assert!(template.contains("!include \"{{installer_hooks}}\""));
    assert!(template.contains("{{#each staged_files}}"));
    assert!(template.contains("File \"{{this.source}}\""));
}

#[test]
fn template_answers_the_updater_flags() {
    let template = nsis_source("installer.nsi");
    assert!(template.contains("${GetOptions} $0 \"/P\""));
    assert!(template.contains("${GetOptions} $0 \"/R\""));
}

/// O pedido de saída do MCP: o único arquivo das pastas de dados (a nova e a
/// antiga) que o instalador cria e apaga por conta própria.
const STOP_FILE: &str = r"$PROFILE\.daidalos\mcp.stop";
const OLD_STOP_FILE: &str = r"$APPDATA\daidalos\mcp.stop";

/// As linhas, de qualquer arquivo do instalador, que citam a pasta de dados, já
/// com o apelido do `mcp.stop` expandido para nenhum apagamento passar por ele.
fn lines_touching_data() -> Vec<String> {
    let mut touching = Vec::new();
    for (name, source) in nsis_sources() {
        let lines = source
            .lines()
            .map(|line| line.trim().replace("${DD_MCP_STOP_FILE}", STOP_FILE))
            .map(|line| line.replace("${DD_MCP_OLD_STOP_FILE}", OLD_STOP_FILE));
        let data_lines =
            lines.filter(|line| line.contains("$APPDATA") || line.contains("$PROFILE"));
        touching.extend(data_lines.map(|line| format!("{name}: {line}")));
    }
    touching.sort();
    touching
}

/// Tudo o que o instalador faz com as pastas de dados, em ordem.
fn expected_data_lines() -> [String; 12] {
    let delete = format!("app-closed.nsh: Delete \"{STOP_FILE}\"");
    let delete_old = format!("app-closed.nsh: Delete \"{OLD_STOP_FILE}\"");
    [
        format!("app-closed.nsh: !define DD_MCP_OLD_STOP_FILE \"{OLD_STOP_FILE}\""),
        format!("app-closed.nsh: !define DD_MCP_STOP_FILE \"{STOP_FILE}\""),
        r#"app-closed.nsh: CreateDirectory "$APPDATA\daidalos""#.to_owned(),
        r#"app-closed.nsh: CreateDirectory "$PROFILE\.daidalos""#.to_owned(),
        delete_old.clone(),
        delete_old,
        delete.clone(),
        delete,
        format!("app-closed.nsh: FileOpen $R9 \"{OLD_STOP_FILE}\" w"),
        format!("app-closed.nsh: FileOpen $R9 \"{STOP_FILE}\" w"),
        r#"installer.nsi: RMDir /r "$APPDATA\daidalos""#.to_owned(),
        r#"installer.nsi: RMDir /r "$PROFILE\.daidalos""#.to_owned(),
    ]
}

#[test]
fn only_the_checked_box_of_the_uninstaller_removes_the_data() {
    assert_eq!(lines_touching_data(), expected_data_lines());

    let template = nsis_source("installer.nsi");
    let uninstall = template.split("Section \"Uninstall\"").nth(1).unwrap_or("");
    let guarded = uninstall
        .split("${If} $ddDeleteData = ${BST_CHECKED}")
        .nth(1)
        .and_then(|after| after.split("${EndIf}").next())
        .unwrap_or("");
    assert!(guarded.contains("RMDir /r \"$APPDATA\\daidalos\""));
    assert!(guarded.contains("RMDir /r \"$PROFILE\\.daidalos\""));
}

#[test]
fn uninstaller_box_starts_unchecked() {
    let page = nsis_source("page-uninstall.nsh");
    assert!(page.contains("Apagar também meus mapas, texturas e objetos"));
    assert!(!page.contains("${NSD_Check}"));
}

#[test]
fn nsis_files_with_accents_start_with_a_bom() {
    let sources = nsis_sources();
    assert!(!sources.is_empty(), "sem arquivos em app/installer");
    for (name, source) in sources {
        assert!(
            source.is_ascii() || source.starts_with('\u{feff}'),
            "{name} tem acento e não tem BOM"
        );
    }
}
