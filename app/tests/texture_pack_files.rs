//! O pacote inicial de texturas (`app/assets/textures/`): os 10 PNG 256 x 256 e o crédito.
//! Lê só o cabeçalho (assinatura + IHDR), sem decodificar a imagem.

use std::fs;
use std::path::{Path, PathBuf};

const PACK_IDS: [&str; 10] = [
    "pedra-lisa",
    "pedra-musgosa",
    "laje-escura",
    "tabua-de-carvalho",
    "terra-batida",
    "grama-curta",
    "areia-fina",
    "agua-rasa",
    "tijolo-velho",
    "cascalho",
];
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const SIDE: u32 = 256;

fn assets_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn read_u32_be(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn check_png_header(name: &str, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 24 || bytes[..8] != PNG_SIGNATURE {
        return Err(format!(
            "{name}: sem a assinatura PNG nos 8 primeiros bytes"
        ));
    }
    let (width, height) = (read_u32_be(&bytes[16..20]), read_u32_be(&bytes[20..24]));
    if (width, height) != (SIDE, SIDE) {
        return Err(format!(
            "{name}: esperado {SIDE}x{SIDE}, veio {width}x{height}"
        ));
    }
    Ok(())
}

fn check_texture_pack(dir: &Path) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().extension().and_then(|ext| ext.to_str()) != Some("png") {
            return Err(format!(
                "{name}: a pasta de texturas só aceita arquivos .png"
            ));
        }
    }
    for id in PACK_IDS {
        let name = format!("{id}.png");
        let bytes = fs::read(dir.join(&name)).map_err(|err| format!("{name}: {err}"))?;
        check_png_header(&name, &bytes)?;
    }
    Ok(())
}

fn check_credits(credits: &str) -> Result<(), String> {
    if credits.contains("app/assets/textures/") {
        return Ok(());
    }
    Err("CREDITS.md sem a linha do pacote de textures (`app/assets/textures/`)".to_owned())
}

fn scratch_dir(label: &str) -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!(
        "daidalos-texture-pack-{label}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = PNG_SIGNATURE.to_vec();
    bytes.extend_from_slice(&[0, 0, 0, 13, b'I', b'H', b'D', b'R']);
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

#[test]
fn pacote_inicial_tem_as_10_texturas_em_png_256x256() {
    let result = check_texture_pack(&assets_dir().join("textures"));
    assert_eq!(result, Ok(()));
}

#[test]
fn arquivo_que_nao_e_png_na_pasta_e_recusado_citando_o_nome() {
    let dir = scratch_dir("extensao").expect("pasta temporária do teste");
    fs::write(dir.join("notas.txt"), b"x").expect("escrita na pasta temporária");
    let err = check_texture_pack(&dir).expect_err("a pasta com .txt deve ser recusada");
    assert!(
        err.contains("notas.txt"),
        "a mensagem deve citar o arquivo: {err}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn png_de_outro_tamanho_e_recusado_citando_nome_e_medidas() {
    let err = check_png_header("pedra-lisa.png", &png_header(128, 256)).expect_err("128x256");
    assert!(
        err.contains("pedra-lisa.png") && err.contains("128x256"),
        "{err}"
    );
}

#[test]
fn arquivo_sem_assinatura_png_e_recusado() {
    let err = check_png_header("cascalho.png", &[0u8; 32]).expect_err("sem assinatura");
    assert!(err.contains("cascalho.png"), "{err}");
}

#[test]
fn creditos_do_app_citam_o_pacote_de_textures() {
    let credits = fs::read_to_string(assets_dir().join("CREDITS.md")).expect("CREDITS.md existe");
    assert_eq!(check_credits(&credits), Ok(()));
}

#[test]
fn credito_ausente_falha_citando_textures() {
    let err = check_credits("# Créditos\n\n## Fontes\n").expect_err("sem a linha do pacote");
    assert!(err.contains("textures"), "{err}");
}
