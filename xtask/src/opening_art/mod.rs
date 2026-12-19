//! `cargo xtask opening-art`: os sprites de porta e janela, um PNG de
//! 280 x 160 com alfa por desenho, gerados por código (sem material de
//! terceiros). Cada imagem é só a folha (ou o vidro), sem batentes, com a
//! dobradiça à esquerda e a maçaneta embaixo; os 70 px de cada ponta não
//! esticam, então a ferragem mora neles. Os arquivos gravados são versionados
//! em `app/assets/openings/`.

mod canvas;
mod doors;
mod windows;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use image::{ImageFormat, RgbaImage};

/// Um sprite: o nome do arquivo e quem o desenha.
struct Sprite {
    name: &'static str,
    draw: fn() -> RgbaImage,
}

const SPRITES: [Sprite; 7] = [
    Sprite {
        name: "porta-madeira",
        draw: doors::wood,
    },
    Sprite {
        name: "porta-reforcada",
        draw: doors::reinforced,
    },
    Sprite {
        name: "porta-dupla",
        draw: doors::double,
    },
    Sprite {
        name: "porta-grade",
        draw: doors::grate,
    },
    Sprite {
        name: "janela-vidro",
        draw: windows::glass,
    },
    Sprite {
        name: "janela-grades",
        draw: windows::bars,
    },
    Sprite {
        name: "janela-venezianas",
        draw: windows::shutter,
    },
];

pub(crate) fn run(args: &[String]) -> Result<()> {
    if !args.is_empty() {
        bail!("opening-art não recebe argumentos, veio {args:?}");
    }
    let root = crate::mockup::workspace_root()?;
    write_art(&root.join("app/assets/openings"))
}

/// Grava `<nome>.png` de cada sprite em `out_dir`.
pub(crate) fn write_art(out_dir: &Path) -> Result<()> {
    fs::create_dir_all(out_dir).with_context(|| format!("não criei {}", out_dir.display()))?;
    for sprite in &SPRITES {
        let path = out_dir.join(format!("{}.png", sprite.name));
        (sprite.draw)()
            .save_with_format(&path, ImageFormat::Png)
            .with_context(|| format!("não gravei {}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
