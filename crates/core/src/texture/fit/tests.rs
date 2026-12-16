use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

use super::*;
use crate::texture::MAX_TEXTURE_BYTES;

fn encoded(image: impl Into<DynamicImage>, format: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image.into().write_to(&mut out, format).unwrap();
    out.into_inner()
}

fn solid_png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbImage::from_pixel(width, height, Rgb([0x8a, 0x82, 0x73]));
    encoded(image, ImageFormat::Png)
}

fn noise_png(side: u32) -> Vec<u8> {
    let mut state = 0x9e37_79b9_u32;
    let image = RgbImage::from_fn(side, side, |_, _| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let [red, green, blue, _] = state.to_le_bytes();
        Rgb([red, green, blue])
    });
    encoded(image, ImageFormat::Png)
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0_u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
        })
    })
}

/// PNG de 1 × 1 com o IHDR reescrito: o cabeçalho é válido, os pixels não.
fn png_claiming(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = solid_png(1, 1);
    bytes[16..20].copy_from_slice(&width.to_be_bytes());
    bytes[20..24].copy_from_slice(&height.to_be_bytes());
    let crc = crc32(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&crc.to_be_bytes());
    bytes
}

fn fitted(bytes: &[u8]) -> FittedImage {
    let fitted = fit_texture_image(bytes).unwrap();
    assert_eq!(check_texture_image(&fitted.bytes).unwrap(), fitted.image);
    fitted
}

#[test]
fn small_png_keeps_its_bytes() {
    let bytes = solid_png(512, 256);
    let out = fitted(&bytes);
    assert_eq!(out.bytes, bytes);
    assert!(!out.reduced);
    assert_eq!((out.original_width, out.original_height), (512, 256));
}

#[test]
fn png_of_4096_by_2048_comes_out_2048_by_1024() {
    let out = fitted(&solid_png(4096, 2048));
    assert_eq!((out.image.width, out.image.height), (2048, 1024));
    assert!(out.reduced);
    assert_eq!((out.original_width, out.original_height), (4096, 2048));
}

#[test]
fn tall_png_keeps_the_proportion_with_the_long_side_at_2048() {
    let out = fitted(&solid_png(1000, 3000));
    assert_eq!((out.image.width, out.image.height), (683, 2048));
}

#[test]
fn very_thin_png_keeps_at_least_one_pixel_on_the_short_side() {
    let out = fitted(&solid_png(9000, 1));
    assert_eq!((out.image.width, out.image.height), (2048, 1));
}

#[test]
fn oversized_jpeg_comes_out_as_png() {
    let image = RgbImage::from_pixel(2100, 4, Rgb([10, 20, 30]));
    let out = fitted(&encoded(image, ImageFormat::Jpeg));
    assert_eq!(image::guess_format(&out.bytes).unwrap(), ImageFormat::Png);
    assert!(out.reduced);
}

#[test]
fn transparent_pixels_stay_transparent_after_reducing() {
    let image = RgbaImage::from_fn(4096, 4, |x, _| {
        Rgba([200, 30, 30, if x < 2048 { 0 } else { 255 }])
    });
    let out = fitted(&encoded(image, ImageFormat::Png));
    let pixels = image::load_from_memory(&out.bytes).unwrap().into_rgba8();
    assert_eq!(pixels.get_pixel(0, 0).0[3], 0);
    assert_eq!(pixels.get_pixel(1023, 0).0[3], 0);
    assert_eq!(pixels.get_pixel(1024, 0).0, [200, 30, 30, 255]);
}

#[test]
fn color_of_a_transparent_pixel_does_not_bleed_into_the_edge() {
    let image = RgbaImage::from_fn(4096, 4, |x, _| match x % 2 {
        0 => Rgba([255, 0, 0, 255]),
        _ => Rgba([0, 255, 0, 0]),
    });
    let out = fitted(&encoded(image, ImageFormat::Png));
    let pixels = image::load_from_memory(&out.bytes).unwrap().into_rgba8();
    let [red, green, blue, alpha] = pixels.get_pixel(100, 0).0;
    assert_eq!((red, green, blue), (255, 0, 0));
    assert!(alpha.abs_diff(128) <= 1, "alpha {alpha}");
}

#[test]
fn png_within_the_side_but_above_4_mb_comes_out_within_4_mb() {
    let bytes = noise_png(1400);
    assert!(bytes.len() > MAX_TEXTURE_BYTES);
    let out = fitted(&bytes);
    assert!(out.bytes.len() <= MAX_TEXTURE_BYTES);
    assert!(out.reduced);
    assert_eq!((out.image.width, out.image.height), (1050, 1050));
    assert_eq!((out.original_width, out.original_height), (1400, 1400));
}

#[test]
fn header_claiming_20000_px_is_refused_without_decoding() {
    let refused = fit_texture_image(&png_claiming(20000, 20000)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "image to reduce must be at most 16384 x 16384 px, got 20000 x 20000"
    );
}

#[test]
fn source_side_limit_refuses_16385_on_either_axis() {
    for (width, height) in [(16385, 1), (1, 16385)] {
        let refused = fit_texture_image(&png_claiming(width, height)).unwrap_err();
        assert_eq!(refused, FitError::SourceTooLarge { width, height });
    }
}

#[test]
fn bytes_that_are_not_an_image_are_unsupported() {
    assert_eq!(
        fit_texture_image(b"nao sou imagem"),
        Err(FitError::Image(TextureImageError::UnsupportedFormat))
    );
}

#[test]
fn truncated_png_cites_the_byte_length() {
    let bytes = solid_png(16, 16);
    let cut = &bytes[..bytes.len() - 20];
    let refused = fit_texture_image(cut).unwrap_err().to_string();
    let expected = format!("texture file of {} bytes could not be decoded", cut.len());
    assert!(refused.starts_with(&expected), "{refused}");
}

#[test]
fn truncated_png_above_the_side_cites_the_byte_length() {
    let bytes = png_claiming(4096, 4096);
    let refused = fit_texture_image(&bytes).unwrap_err().to_string();
    let expected = format!("texture file of {} bytes could not be decoded", bytes.len());
    assert!(refused.starts_with(&expected), "{refused}");
}

#[test]
fn same_input_gives_the_same_bytes_twice() {
    let bytes = solid_png(2500, 40);
    assert_eq!(fitted(&bytes).bytes, fitted(&bytes).bytes);
}
