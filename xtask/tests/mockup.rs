//! `cargo xtask mockup` de ponta a ponta sobre as telas de exemplo: compila o
//! crate temporário com o `daidalos-app` real e grava o `index.html`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/telas")
}

fn run_mockup(args: &[&Path]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("mockup")
        .args(args)
        .output()
}

#[test]
fn mockup_writes_an_index_with_the_real_title_bar() {
    let output_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/xtask-mockup-test");
    let output = run_mockup(&[&fixtures(), &output_dir]).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "xtask falhou:\n{stderr}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let index = PathBuf::from(stdout.lines().last().unwrap());
    assert!(
        index.ends_with("index.html"),
        "última linha: {}",
        index.display()
    );
    let page = std::fs::read_to_string(&index).unwrap();
    assert!(
        page.contains("Mapa sem nome"),
        "o TitleBar real não apareceu"
    );
    assert!(page.contains("<section id=\"moldura\" class=\"mockup-screen\">"));
    let brand_inlined = page.contains("src=\"data:image/svg+xml;base64,");
    assert!(brand_inlined, "a marca do TitleBar não virou data:");
}

#[test]
fn mockup_without_screens_folder_fails_citing_the_path() {
    let missing = fixtures().join("nao-existe");
    let output = run_mockup(&[&missing]).unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("nao-existe"), "{stderr}");
}
