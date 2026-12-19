//! As quatro portas, vistas de cima: dobradiça à esquerda, maçaneta embaixo.
//! A folha ocupa a largura toda; o que é ferragem redonda fica nas pontas, que
//! não esticam.

use image::{Rgba, RgbaImage};

use super::canvas::{Area, Canvas, area, solid};

const LEAF: Area = area(0, 40, 280, 120);
const OAK: Rgba<u8> = solid(0x8b, 0x6a, 0x46);
const DARK_OAK: Rgba<u8> = solid(0x76, 0x58, 0x39);
const OUTLINE: Rgba<u8> = solid(0x3d, 0x2c, 0x1b);
const SEAM: Rgba<u8> = solid(0x5c, 0x42, 0x2b);
const IRON: Rgba<u8> = solid(0x2f, 0x2f, 0x33);
const BAND: Rgba<u8> = solid(0x3a, 0x3b, 0x40);
const STUD: Rgba<u8> = solid(0x8a, 0x8d, 0x96);
const ROD: Rgba<u8> = solid(0x55, 0x57, 0x5e);
const BRASS: Rgba<u8> = solid(0xc9, 0xa2, 0x4a);
const BRASS_DARK: Rgba<u8> = solid(0x6e, 0x55, 0x22);
const BRASS_LIGHT: Rgba<u8> = solid(0xf0, 0xd8, 0x93);

pub(super) fn wood() -> RgbaImage {
    let mut canvas = Canvas::new();
    planks(&mut canvas, OAK);
    hinges(&mut canvas);
    knob(&mut canvas);
    canvas.finish()
}

pub(super) fn reinforced() -> RgbaImage {
    let mut canvas = Canvas::new();
    planks(&mut canvas, DARK_OAK);
    for center in [84, 140, 196] {
        canvas.framed(area(center - 9, 40, center + 9, 120), 2, (IRON, BAND));
    }
    canvas.fill(area(0, 40, 280, 46), IRON);
    canvas.fill(area(0, 114, 280, 120), IRON);
    hinges(&mut canvas);
    for x in [12, 34, 56, 224, 246, 268] {
        canvas.disc((x, 43), 2, STUD);
        canvas.disc((x, 117), 2, STUD);
    }
    knob(&mut canvas);
    canvas.finish()
}

/// Uma folha só da porta dupla; quem desenha no mapa repete e espelha.
pub(super) fn double() -> RgbaImage {
    let mut canvas = Canvas::new();
    planks(&mut canvas, OAK);
    canvas.framed(area(18, 52, 262, 108), 3, (SEAM, OAK));
    canvas.grain(area(21, 55, 259, 105));
    canvas.fill(area(21, 78, 259, 81), SEAM);
    hinges(&mut canvas);
    canvas.framed(area(270, 40, 280, 120), 2, (IRON, BAND));
    canvas.fill(area(249, 114, 259, 128), BRASS_DARK);
    canvas.disc((254, 130), 11, BRASS_DARK);
    canvas.disc((254, 130), 8, BRASS);
    canvas.disc((254, 130), 4, BRASS_DARK);
    canvas.finish()
}

/// Grade de ferro: o trilho e as barras redondas, com vãos entre elas.
pub(super) fn grate() -> RgbaImage {
    let mut canvas = Canvas::new();
    canvas.framed(area(0, 73, 280, 87), 3, (IRON, BAND));
    for center in [20, 53, 87, 120, 153, 187, 220, 253] {
        canvas.disc((center, 80), 12, IRON);
        canvas.disc((center, 80), 9, ROD);
        canvas.disc((center - 3, 77), 3, STUD);
    }
    canvas.framed(area(0, 68, 9, 92), 2, (IRON, ROD));
    canvas.framed(area(236, 87, 262, 104), 2, (BRASS_DARK, BRASS));
    canvas.fill(area(247, 92, 251, 100), IRON);
    canvas.finish()
}

/// A folha de tábuas: contorno, veio, duas emendas e o chanfro claro em cima.
fn planks(canvas: &mut Canvas, wood: Rgba<u8>) {
    canvas.framed(LEAF, 4, (OUTLINE, wood));
    canvas.grain(LEAF.inset(4));
    for y in [67, 92] {
        canvas.fill(area(4, y, 276, y + 2), SEAM);
    }
    canvas.fill(area(4, 44, 276, 47), Rgba([255, 255, 255, 40]));
    canvas.fill(area(4, 112, 276, 116), Rgba([0, 0, 0, 45]));
}

/// As duas tiras de ferro da dobradiça, com o pino e os cravos.
fn hinges(canvas: &mut Canvas) {
    for top in [49, 95] {
        canvas.fill(area(0, top, 56, top + 16), IRON);
        canvas.disc((56, top + 8), 8, IRON);
        for x in [16, 34, 52] {
            canvas.disc((x, top + 8), 3, STUD);
        }
    }
}

/// A maçaneta, saltada para o lado de baixo da folha.
fn knob(canvas: &mut Canvas) {
    canvas.framed(area(236, 98, 258, 116), 2, (BRASS_DARK, BRASS));
    canvas.fill(area(243, 112, 251, 124), BRASS_DARK);
    canvas.disc((247, 126), 14, BRASS_DARK);
    canvas.disc((247, 126), 11, BRASS);
    canvas.disc((243, 122), 4, BRASS_LIGHT);
}
