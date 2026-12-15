//! Decodifica os bytes de uma imagem (PNG, WebP ou JPEG) em pixels para o
//! render: o `image` fica deste lado, e `render/` só vê o [`Bitmap`].

/// Imagem decodificada, em RGBA de 8 bits com o alfa pré-multiplicado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bitmap {
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Linha a linha, `width × height` pixels.
    pub(crate) pixels: Vec<[u8; 4]>,
}

/// `None` quando os bytes não são uma imagem que se leia: quem chama desenha a
/// cor de reserva, como a tela faz com a textura que falta.
pub(crate) fn decode_rgba(bytes: &[u8]) -> Option<Bitmap> {
    let decoded = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = decoded.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    let pixels = decoded.pixels().map(|pixel| premultiplied(pixel.0));
    Some(Bitmap {
        width,
        height,
        pixels: pixels.collect(),
    })
}

fn premultiplied([red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
    let scaled = |channel: u8| {
        let product = (u16::from(channel) * u16::from(alpha) + 127) / 255;
        u8::try_from(product).unwrap_or(u8::MAX)
    };
    [scaled(red), scaled(green), scaled(blue), alpha]
}

/// Um PNG de `width` pixels por linha, para os testes.
#[cfg(test)]
pub(crate) fn png_of(width: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let height = u32::try_from(pixels.len()).unwrap() / width;
    let image = image::RgbaImage::from_raw(width, height, pixels.concat()).unwrap();
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_decodes_row_by_row() {
        let pixels = [[255, 0, 0, 255], [0, 255, 0, 255]];
        let bitmap = decode_rgba(&png_of(1, &pixels)).unwrap();
        assert_eq!((bitmap.width, bitmap.height), (1, 2));
        assert_eq!(bitmap.pixels, pixels);
    }

    #[test]
    fn colors_come_premultiplied_by_the_alpha() {
        let bitmap = decode_rgba(&png_of(1, &[[200, 100, 0, 128]])).unwrap();
        assert_eq!(bitmap.pixels, [[100, 50, 0, 128]]);
    }

    #[test]
    fn bytes_that_are_not_an_image_give_none() {
        assert_eq!(decode_rgba(b"nao sou imagem"), None);
    }
}
