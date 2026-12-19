//! As três janelas, vistas de cima: o vidro na esquadria, com grades ou
//! venezianas por cima.

use image::{Rgba, RgbaImage};

use super::canvas::{Area, Canvas, area, solid};

const SASH: Rgba<u8> = solid(0x4a, 0x45, 0x3e);
const GLASS: Rgba<u8> = solid(0x9f, 0xc4, 0xcf);
const GLINT: Rgba<u8> = Rgba([255, 255, 255, 110]);
const IRON: Rgba<u8> = solid(0x2f, 0x2f, 0x33);
const STUD: Rgba<u8> = solid(0x8a, 0x8d, 0x96);
const OAK: Rgba<u8> = solid(0x8b, 0x6a, 0x46);
const OUTLINE: Rgba<u8> = solid(0x3d, 0x2c, 0x1b);

pub(super) fn glass() -> RgbaImage {
    let mut canvas = Canvas::new();
    pane(&mut canvas, area(0, 48, 280, 112));
    canvas.finish()
}

pub(super) fn bars() -> RgbaImage {
    let mut canvas = Canvas::new();
    pane(&mut canvas, area(0, 48, 280, 112));
    for index in 0..7 {
        let left = 33 + index * 33;
        canvas.fill(area(left, 32, left + 10, 128), IRON);
        canvas.fill(area(left + 2, 34, left + 4, 126), STUD);
    }
    canvas.finish()
}

pub(super) fn shutter() -> RgbaImage {
    let mut canvas = Canvas::new();
    pane(&mut canvas, area(0, 56, 280, 104));
    for (left, right) in [(0, 120), (160, 280)] {
        leaf_of_shutter(&mut canvas, area(left, 102, right, 136));
    }
    canvas.fill(area(0, 106, 14, 114), IRON);
    canvas.fill(area(266, 106, 280, 114), IRON);
    canvas.finish()
}

/// O vidro na esquadria: travessa no meio, montante e dois reflexos.
fn pane(canvas: &mut Canvas, frame: Area) {
    canvas.framed(frame, 6, (SASH, GLASS));
    canvas.fill(area(0, 77, 280, 83), SASH);
    canvas.fill(area(136, frame.top, 144, frame.bottom), SASH);
    for (left, right) in [(16, 52), (222, 258)] {
        canvas.fill(area(left, frame.top + 10, right, frame.top + 14), GLINT);
    }
}

/// Uma veneziana: tábua com ripas atravessadas.
fn leaf_of_shutter(canvas: &mut Canvas, board: Area) {
    canvas.framed(board, 3, (OUTLINE, OAK));
    canvas.grain(board.inset(3));
    for left in (board.left + 14..board.right - 6).step_by(16) {
        canvas.fill(
            area(left, board.top + 3, left + 3, board.bottom - 3),
            OUTLINE,
        );
    }
}
