//! `cargo xtask installer-art`: a marca do instalador NSIS, um BMP de 24 bits
//! por escala de tela. A composição é a da tela aprovada do instalador: a asa
//! em cima e o nome (recortado da assinatura, em ouro) embaixo, sobre a cor da
//! moldura. Os arquivos gravados são versionados em `app/installer/art/`.

use std::fs;
use std::ops::Range;
use std::path::Path;

use anyhow::{Context, Result, bail};
use image::imageops::{self, FilterType};
use image::{ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

/// `--color-panel`, o fundo das janelas do instalador (`ui.nsh`, `DD_BG`).
const PANEL: Rgb<u8> = Rgb([0x0c, 0x0e, 0x11]);
/// `--color-primary`.
const GOLD: Rgb<u8> = Rgb([0xc5, 0xa4, 0x6d]);

/// As escalas de tela do Windows que têm arte própria, em %.
const SCALES: [u32; 4] = [100, 125, 150, 200];

/// Medidas a 100%.
const HERO_WIDTH: u32 = 288;
const HERO_HEIGHT: u32 = 144;
const MARK_SIZE: u32 = 72;
const WORD_WIDTH: u32 = 184;
const GAP: u32 = 10;

pub(crate) fn run(args: &[String]) -> Result<()> {
    if !args.is_empty() {
        bail!("installer-art não recebe argumentos, veio {args:?}");
    }
    let root = crate::mockup::workspace_root()?;
    write_art(
        &root.join("app/assets/brand/png"),
        &root.join("app/installer/art"),
    )
}

/// Compõe a marca de `brand_dir` e grava `hero-<escala>.bmp` em `out_dir`.
pub(crate) fn write_art(brand_dir: &Path, out_dir: &Path) -> Result<()> {
    let mark = flatten(&open_rgba(&brand_dir.join("daidalos-icon-512.png"))?, None);
    let lockup = open_rgba(&brand_dir.join("daidalos-lockup.png"))?;
    let word = flatten(&crop_word(&lockup)?, Some(GOLD));
    fs::create_dir_all(out_dir).with_context(|| format!("não criei {}", out_dir.display()))?;
    for scale in SCALES {
        let path = out_dir.join(format!("hero-{scale}.bmp"));
        compose_hero(&mark, &word, scale)
            .save_with_format(&path, ImageFormat::Bmp)
            .with_context(|| format!("não gravei {}", path.display()))?;
    }
    Ok(())
}

fn open_rgba(path: &Path) -> Result<RgbaImage> {
    let image = image::open(path).with_context(|| format!("não li {}", path.display()))?;
    Ok(image.to_rgba8())
}

/// A asa e o nome centrados num fundo do tamanho do espaço da marca.
fn compose_hero(mark: &RgbImage, word: &RgbImage, scale: u32) -> RgbImage {
    let px = |value: u32| value * scale / 100;
    let mark_size = px(MARK_SIZE);
    let mark = imageops::resize(mark, mark_size, mark_size, FilterType::Lanczos3);
    let word_width = px(WORD_WIDTH);
    let word_height = (word.height() * word_width / word.width()).max(1);
    let word = imageops::resize(word, word_width, word_height, FilterType::Lanczos3);

    let mut hero = RgbImage::from_pixel(px(HERO_WIDTH), px(HERO_HEIGHT), PANEL);
    let content_height = mark_size + px(GAP) + word_height;
    let top = hero.height().saturating_sub(content_height) / 2;
    let mark_left = (hero.width() - mark_size) / 2;
    imageops::replace(&mut hero, &mark, mark_left.into(), top.into());
    let word_left = (hero.width() - word_width) / 2;
    let word_top = top + mark_size + px(GAP);
    imageops::replace(&mut hero, &word, word_left.into(), word_top.into());
    hero
}

/// Compõe sobre a cor da moldura; com `ink`, a forma ganha essa cor e só o
/// alfa da origem conta. Feito antes de reduzir, para o filtro não puxar a cor
/// escondida dos pixels transparentes.
fn flatten(source: &RgbaImage, ink: Option<Rgb<u8>>) -> RgbImage {
    RgbImage::from_fn(source.width(), source.height(), |x, y| {
        let Rgba([red, green, blue, alpha]) = *source.get_pixel(x, y);
        let color = ink.unwrap_or(Rgb([red, green, blue]));
        let mixed = |channel: usize| blend(color.0[channel], PANEL.0[channel], alpha);
        Rgb([mixed(0), mixed(1), mixed(2)])
    })
}

fn blend(over: u8, under: u8, alpha: u8) -> u8 {
    let alpha = u16::from(alpha);
    let sum = u16::from(over) * alpha + u16::from(under) * (255 - alpha) + 127;
    u8::try_from(sum / 255).unwrap_or(u8::MAX)
}

/// O nome da assinatura: o que há depois do primeiro vão ao lado do ícone.
fn crop_word(lockup: &RgbaImage) -> Result<RgbaImage> {
    let inked = |x: u32, y: u32| lockup.get_pixel(x, y).0[3] > 8;
    let column_has_ink = |x: u32| (0..lockup.height()).any(|y| inked(x, y));
    let icon_start = (0..lockup.width()).find(|&x| column_has_ink(x));
    let columns = icon_start
        .and_then(|start| (start..lockup.width()).find(|&x| !column_has_ink(x)))
        .and_then(|gap| ink_span(gap..lockup.width(), column_has_ink))
        .context("a assinatura não tem um nome à direita do ícone")?;
    let row_has_ink = |y: u32| columns.clone().any(|x| inked(x, y));
    let rows = ink_span(0..lockup.height(), row_has_ink).context("o nome está vazio")?;
    let (width, height) = (columns.end - columns.start, rows.end - rows.start);
    Ok(imageops::crop_imm(lockup, columns.start, rows.start, width, height).to_image())
}

/// Do primeiro ao último índice com tinta.
fn ink_span(range: Range<u32>, has_ink: impl Fn(u32) -> bool) -> Option<Range<u32>> {
    let first = range.clone().find(|&index| has_ink(index))?;
    let last = range.rev().find(|&index| has_ink(index))?;
    Some(first..last + 1)
}

#[cfg(test)]
mod tests;
