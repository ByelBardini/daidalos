use serde::{Deserialize, Serialize};

use super::{Color, Rotation, TextureOffset, TextureRef, TextureScale};

/// Como uma parte da forma (preenchimento ou contorno) é pintada: cor lisa ou
/// textura em ladrilho.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Paint};
///
/// let paint = Paint::Solid(Color::from_hex("#8a8273")?);
/// assert_eq!(paint.fallback_color(), Color::rgb(0x8a, 0x82, 0x73));
/// assert!(!paint.is_texture());
/// assert_eq!(
///     serde_json::to_string(&paint)?,
///     r##"{"kind":"color","color":"#8a8273"}"##
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "PaintRepr", into = "PaintRepr")]
pub enum Paint {
    /// Cor lisa.
    Solid(Color),
    /// Textura repetida, ancorada no mundo.
    Texture {
        /// De onde vem a imagem.
        texture: TextureRef,
        /// Células por ladrilho.
        scale: TextureScale,
        /// Cor média, desenhada quando o arquivo da textura não está no cache.
        fallback: Color,
        /// Giro do ladrilho em torno da origem deslocada.
        rotation: Rotation,
        /// Quanto o ladrilho anda, em células.
        offset: TextureOffset,
    },
}

/// Forma gravada: o `kind` interno não aceita a variante de cor com payload
/// de texto, então o documento passa por esta cópia com campos nomeados.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum PaintRepr {
    Color {
        color: Color,
    },
    Texture {
        texture: TextureRef,
        scale: TextureScale,
        fallback: Color,
        // zero não é gravado: o mapa sem giro nem deslocamento fica como era
        #[serde(default, skip_serializing_if = "is_default")]
        rotation: Rotation,
        #[serde(default, skip_serializing_if = "is_default")]
        offset: TextureOffset,
    },
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

impl Paint {
    /// A cor a desenhar quando não há imagem: a cor lisa ou o `fallback`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{
    ///     Color, Paint, Rotation, TextureId, TextureOffset, TextureRef, TextureScale,
    /// };
    ///
    /// let paint = Paint::Texture {
    ///     texture: TextureRef::Builtin { id: TextureId::new("areia")? },
    ///     scale: TextureScale::DEFAULT,
    ///     fallback: Color::rgb(200, 180, 120),
    ///     rotation: Rotation::default(),
    ///     offset: TextureOffset::default(),
    /// };
    /// assert_eq!(paint.fallback_color(), Color::rgb(200, 180, 120));
    /// # Ok::<(), daidalos_core::document::TextureError>(())
    /// ```
    #[must_use]
    pub const fn fallback_color(&self) -> Color {
        match self {
            Self::Solid(color)
            | Self::Texture {
                fallback: color, ..
            } => *color,
        }
    }

    /// Se a pintura é uma textura.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Color, Paint};
    ///
    /// assert!(!Paint::Solid(Color::rgb(0, 0, 0)).is_texture());
    /// ```
    #[must_use]
    pub const fn is_texture(&self) -> bool {
        matches!(self, Self::Texture { .. })
    }
}

impl From<Paint> for PaintRepr {
    fn from(paint: Paint) -> Self {
        match paint {
            Paint::Solid(color) => Self::Color { color },
            Paint::Texture {
                texture,
                scale,
                fallback,
                rotation,
                offset,
            } => Self::Texture {
                texture,
                scale,
                fallback,
                rotation,
                offset,
            },
        }
    }
}

impl From<PaintRepr> for Paint {
    fn from(repr: PaintRepr) -> Self {
        match repr {
            PaintRepr::Color { color } => Self::Solid(color),
            PaintRepr::Texture {
                texture,
                scale,
                fallback,
                rotation,
                offset,
            } => Self::Texture {
                texture,
                scale,
                fallback,
                rotation,
                offset,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{ContentHash, TextureId};

    fn gray() -> Color {
        Color::rgb(0x8a, 0x82, 0x73)
    }

    fn builtin_texture() -> Paint {
        Paint::Texture {
            texture: TextureRef::Builtin {
                id: TextureId::new("pedra-lisa").unwrap(),
            },
            scale: TextureScale::DEFAULT,
            fallback: gray(),
            rotation: Rotation::default(),
            offset: TextureOffset::default(),
        }
    }

    #[test]
    fn solid_round_trips_as_color_kind() {
        let json = serde_json::to_string(&Paint::Solid(gray())).unwrap();
        assert_eq!(json, r##"{"kind":"color","color":"#8a8273"}"##);
        assert_eq!(
            serde_json::from_str::<Paint>(&json).unwrap(),
            Paint::Solid(gray())
        );
    }

    #[test]
    fn builtin_texture_round_trips() {
        let json = serde_json::to_string(&builtin_texture()).unwrap();
        let expected = r##"{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"},"scale":2.0,"fallback":"#8a8273"}"##;
        assert_eq!(json, expected);
        assert_eq!(
            serde_json::from_str::<Paint>(&json).unwrap(),
            builtin_texture()
        );
    }

    #[test]
    fn texture_saved_without_turn_or_offset_reads_as_zero_and_saves_the_same_bytes() {
        let old = r##"{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"},"scale":2.0,"fallback":"#8a8273"}"##;
        let read: Paint = serde_json::from_str(old).unwrap();
        assert_eq!(read, builtin_texture());
        assert_eq!(serde_json::to_string(&read).unwrap(), old);
    }

    #[test]
    fn turn_and_offset_are_saved_and_read_back() {
        let mut paint = builtin_texture();
        if let Paint::Texture {
            rotation, offset, ..
        } = &mut paint
        {
            *rotation = Rotation::new(45.0).unwrap();
            *offset = TextureOffset::new(0.5, -1.0).unwrap();
        }
        let json = serde_json::to_string(&paint).unwrap();
        assert!(
            json.ends_with(r#""rotation":45.0,"offset":[0.5,-1.0]}"#),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<Paint>(&json).unwrap(), paint);
    }

    #[test]
    fn upload_texture_round_trips_with_hash() {
        let hash = "cd".repeat(32);
        let paint = Paint::Texture {
            texture: TextureRef::Upload {
                hash: ContentHash::from_hex(&hash).unwrap(),
            },
            scale: TextureScale::new(0.5).unwrap(),
            fallback: gray(),
            rotation: Rotation::default(),
            offset: TextureOffset::default(),
        };
        let json = serde_json::to_string(&paint).unwrap();
        assert!(json.contains(&format!(r#""hash":"{hash}""#)));
        assert_eq!(serde_json::from_str::<Paint>(&json).unwrap(), paint);
    }

    #[test]
    fn fallback_color_and_is_texture_tell_the_two_apart() {
        assert_eq!(Paint::Solid(gray()).fallback_color(), gray());
        assert!(!Paint::Solid(gray()).is_texture());
        assert_eq!(builtin_texture().fallback_color(), gray());
        assert!(builtin_texture().is_texture());
    }

    #[test]
    fn json_with_unknown_field_kind_or_out_of_range_scale_fails() {
        let extra = r##"{"kind":"color","color":"#8a8273","extra":1}"##;
        assert!(serde_json::from_str::<Paint>(extra).is_err());
        assert!(serde_json::from_str::<Paint>(r#"{"kind":"gradient"}"#).is_err());
        let wide = r##"{"kind":"texture","texture":{"kind":"builtin","id":"a"},"scale":99,"fallback":"#000000"}"##;
        assert!(serde_json::from_str::<Paint>(wide).is_err());
    }
}
