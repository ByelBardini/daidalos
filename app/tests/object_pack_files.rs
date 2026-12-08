//! O set inicial de objetos (`app/assets/objects/`): os 63 PNG com alfa e o crédito.
//! Lê só o cabeçalho (assinatura + IHDR), sem decodificar a imagem.

use std::fs;
use std::path::{Path, PathBuf};

const PIXELS_PER_CELL: u32 = 200;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const RGBA_COLOR_TYPE: u8 = 6;

/// Id do objeto, largura e altura em células.
type PackEntry = (&'static str, u32, u32);

const OBJECT_PACK: [PackEntry; 63] = [
    // masmorra
    ("barril", 1, 1),
    ("bau", 1, 1),
    ("caixote", 1, 1),
    ("mesa-de-pedra", 2, 1),
    ("sarcofago", 1, 2),
    ("altar", 2, 1),
    ("estatua", 1, 1),
    ("pilar", 1, 1),
    ("braseiro", 1, 1),
    ("ossos", 1, 1),
    ("caveira", 1, 1),
    ("entulho", 1, 1),
    ("tocha", 1, 1),
    // taverna
    ("mesa-redonda", 1, 1),
    ("mesa-comprida", 3, 1),
    ("cadeira", 1, 1),
    ("banco", 2, 1),
    ("cama", 1, 2),
    ("estante", 2, 1),
    ("balcao", 3, 1),
    ("lareira", 2, 1),
    ("tapete", 3, 2),
    ("caneca", 1, 1),
    ("vela", 1, 1),
    ("tonel-deitado", 2, 1),
    ("prato-de-comida", 1, 1),
    ("mesa-larga", 3, 2),
    // natureza
    ("arvore", 2, 2),
    ("pinheiro", 2, 2),
    ("arbusto", 1, 1),
    ("pedregulho", 1, 1),
    ("pedra-pequena", 1, 1),
    ("tronco-caido", 3, 1),
    ("toco", 1, 1),
    ("cogumelos", 1, 1),
    ("flores", 1, 1),
    ("moita", 1, 1),
    ("vitoria-regia", 1, 1),
    ("galhos", 1, 1),
    // acampamento
    ("fogueira", 1, 1),
    ("barraca", 2, 2),
    ("saco-de-dormir", 1, 2),
    ("mochila", 1, 1),
    ("lenha", 1, 1),
    ("caldeirao", 1, 1),
    ("carroca", 2, 3),
    ("suporte-de-armas", 2, 1),
    ("lanterna", 1, 1),
    ("saco", 1, 1),
    ("corda", 1, 1),
    ("alvo-de-treino", 1, 1),
    // cidade
    ("poco", 2, 2),
    ("barraca-de-feira", 3, 2),
    ("banca-de-peixe", 2, 1),
    ("fonte", 3, 3),
    ("poste", 1, 1),
    ("placa", 1, 1),
    ("barco-a-remo", 2, 4),
    ("ancora", 1, 1),
    ("rede", 1, 1),
    ("caixas-empilhadas", 1, 1),
    ("bebedouro", 2, 1),
    ("canteiro", 2, 1),
];

fn assets_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn read_u32_be(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn check_object_png(name: &str, bytes: &[u8], size: (u32, u32)) -> Result<(), String> {
    if bytes.len() < 26 || bytes[..8] != PNG_SIGNATURE {
        return Err(format!(
            "{name}: sem a assinatura PNG nos 8 primeiros bytes"
        ));
    }
    let found = (read_u32_be(&bytes[16..20]), read_u32_be(&bytes[20..24]));
    if found != size {
        return Err(format!(
            "{name}: esperado {}x{}, veio {}x{}",
            size.0, size.1, found.0, found.1
        ));
    }
    if bytes[25] != RGBA_COLOR_TYPE {
        return Err(format!(
            "{name}: tipo de cor {}, esperado {RGBA_COLOR_TYPE} (RGBA)",
            bytes[25]
        ));
    }
    Ok(())
}

fn check_only_pack_files(dir: &Path) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let listed = OBJECT_PACK
            .iter()
            .any(|(id, ..)| name == format!("{id}.png"));
        if !listed {
            return Err(format!("{name}: não está na lista do set de objetos"));
        }
    }
    Ok(())
}

fn check_object_pack(dir: &Path) -> Result<(), String> {
    check_only_pack_files(dir)?;
    for (id, cells_wide, cells_high) in OBJECT_PACK {
        let name = format!("{id}.png");
        let bytes = fs::read(dir.join(&name)).map_err(|err| format!("{name}: {err}"))?;
        let size = (cells_wide * PIXELS_PER_CELL, cells_high * PIXELS_PER_CELL);
        check_object_png(&name, &bytes, size)?;
    }
    Ok(())
}

fn check_object_credits(credits: &str) -> Result<(), String> {
    if credits.contains("app/assets/objects/") {
        return Ok(());
    }
    Err("CREDITS.md sem a linha do set de objects (`app/assets/objects/`)".to_owned())
}

fn png_header(width: u32, height: u32, color_type: u8) -> Vec<u8> {
    let mut bytes = PNG_SIGNATURE.to_vec();
    bytes.extend_from_slice(&[0, 0, 0, 13, b'I', b'H', b'D', b'R']);
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, color_type]);
    bytes
}

#[test]
fn set_inicial_tem_os_63_objetos_em_png_rgba_no_tamanho_declarado() {
    let result = check_object_pack(&assets_dir().join("objects"));
    assert_eq!(result, Ok(()));
}

#[test]
fn arquivo_fora_da_lista_na_pasta_e_recusado_citando_o_nome() {
    let dir = std::env::temp_dir().join(format!("daidalos-object-pack-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("pasta temporária do teste");
    fs::write(dir.join("dragao.png"), b"x").expect("escrita na pasta temporária");
    let err = check_object_pack(&dir).expect_err("dragao.png não é do set");
    let _ = fs::remove_dir_all(&dir);
    assert!(err.contains("dragao.png"), "{err}");
}

#[test]
fn png_de_outro_tamanho_e_recusado_citando_nome_e_medidas() {
    let err = check_object_png("cama.png", &png_header(200, 200, 6), (200, 400))
        .expect_err("200x200 no lugar de 200x400");
    assert!(err.contains("cama.png") && err.contains("200x200"), "{err}");
}

#[test]
fn png_sem_canal_alfa_e_recusado_citando_o_tipo_de_cor() {
    let err = check_object_png("bau.png", &png_header(200, 200, 2), (200, 200))
        .expect_err("RGB sem alfa");
    assert!(
        err.contains("bau.png") && err.contains("tipo de cor 2"),
        "{err}"
    );
}

#[test]
fn creditos_do_app_citam_o_set_de_objects() {
    let credits = fs::read_to_string(assets_dir().join("CREDITS.md")).expect("CREDITS.md existe");
    assert_eq!(check_object_credits(&credits), Ok(()));
}

#[test]
fn credito_ausente_falha_citando_objects() {
    let err = check_object_credits("# Créditos\n").expect_err("sem a linha do set");
    assert!(err.contains("objects"), "{err}");
}
