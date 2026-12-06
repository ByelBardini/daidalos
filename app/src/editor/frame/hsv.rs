//! A cor em matiz, saturação e brilho, como o seletor de cor a mostra: o
//! quadrado é saturação (→) e brilho (↑), a barra é a matiz. A conta é toda
//! em `f64`, a unidade dos eventos de mouse.

use daidalos_core::document::Color;

/// Uma cor em HSV: `hue` em graus (0..360), `saturation` e `value` em 0..=1.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::Hsv;
/// use daidalos_core::document::Color;
///
/// let red = Hsv::of(Color::rgb(255, 0, 0));
/// assert_eq!((red.hue, red.saturation, red.value), (0.0, 1.0, 1.0));
/// assert_eq!(red.to_color(), Color::rgb(255, 0, 0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    /// A matiz em graus, 0..360.
    pub hue: f64,
    /// A saturação, 0..=1.
    pub saturation: f64,
    /// O brilho, 0..=1.
    pub value: f64,
}

impl Hsv {
    /// A cor `color` em HSV; cinza fica com matiz 0.
    #[must_use]
    pub fn of(color: Color) -> Self {
        let rgb = [color.red(), color.green(), color.blue()].map(unit);
        let [red, green, blue] = rgb;
        let max = red.max(green).max(blue);
        let delta = max - red.min(green).min(blue);
        let saturation = if max > 0.0 { delta / max } else { 0.0 };
        Self {
            hue: hue_of(rgb),
            saturation,
            value: max,
        }
    }

    /// A cor em RGB, cada canal arredondado.
    #[must_use]
    pub fn to_color(self) -> Color {
        let chroma = self.value * self.saturation;
        let sector = self.hue.rem_euclid(360.0) / 60.0;
        let middle = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
        let (red, green, blue) = match sector {
            sector if sector < 1.0 => (chroma, middle, 0.0),
            sector if sector < 2.0 => (middle, chroma, 0.0),
            sector if sector < 3.0 => (0.0, chroma, middle),
            sector if sector < 4.0 => (0.0, middle, chroma),
            sector if sector < 5.0 => (middle, 0.0, chroma),
            _ => (chroma, 0.0, middle),
        };
        let lift = self.value - chroma;
        Color::rgb(
            channel(red + lift),
            channel(green + lift),
            channel(blue + lift),
        )
    }

    /// Esta cor com o ponto do quadrado: `x` (saturação) e `y` (0 em cima,
    /// brilho máximo) como frações 0..=1 da largura e da altura.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::Hsv;
    /// use daidalos_core::document::Color;
    ///
    /// let black = Hsv::of(Color::rgb(255, 0, 0)).with_square(0.3, 1.0);
    /// assert_eq!(black.to_color(), Color::rgb(0, 0, 0));
    /// ```
    #[must_use]
    pub const fn with_square(self, x: f64, y: f64) -> Self {
        Self {
            saturation: x.clamp(0.0, 1.0),
            value: 1.0 - y.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Esta cor com a matiz do ponto `x` (fração 0..=1) da barra.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::Hsv;
    /// use daidalos_core::document::Color;
    ///
    /// let blue = Hsv::of(Color::rgb(255, 0, 0)).with_hue_at(2.0 / 3.0);
    /// assert_eq!(blue.to_color(), Color::rgb(0, 0, 255));
    /// ```
    #[must_use]
    pub fn with_hue_at(self, x: f64) -> Self {
        Self {
            hue: x.clamp(0.0, 1.0) * 360.0,
            ..self
        }
    }
}

/// A fração 0..=1 de `offset` pixels num trilho de `length` pixels (fora
/// dele, a ponta mais perto).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::track_fraction;
///
/// assert_eq!(track_fraction(56.0, 224.0), 0.25);
/// assert_eq!(track_fraction(-12.0, 224.0), 0.0);
/// ```
#[must_use]
pub fn track_fraction(offset: f64, length: f64) -> f64 {
    if length <= 0.0 {
        return 0.0;
    }
    (offset / length).clamp(0.0, 1.0)
}

fn unit(channel: u8) -> f64 {
    f64::from(channel) / 255.0
}

/// O canal 0..=255 mais perto de `unit` (0..=1).
fn channel(unit: f64) -> u8 {
    let scaled = (unit.clamp(0.0, 1.0) * 255.0).round();
    (0..=u8::MAX)
        .find(|candidate| (f64::from(*candidate) - scaled).abs() < 0.5)
        .unwrap_or(u8::MAX)
}

/// A matiz em graus dos canais `rgb` (0..=1); cinza → 0.
fn hue_of(rgb: [f64; 3]) -> f64 {
    let [red, green, blue] = rgb;
    let max = red.max(green).max(blue);
    let delta = max - red.min(green).min(blue);
    if delta <= 0.0 {
        return 0.0;
    }
    let sector = if (max - red).abs() < f64::EPSILON {
        ((green - blue) / delta).rem_euclid(6.0)
    } else if (max - green).abs() < f64::EPSILON {
        (blue - red) / delta + 2.0
    } else {
        (red - green) / delta + 4.0
    };
    sector * 60.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_palette_color_survives_the_round_trip() {
        for (color, _) in super::super::MAP_PALETTE {
            assert_eq!(Hsv::of(color).to_color(), color, "{}", color.to_hex());
        }
    }

    #[test]
    fn a_sweep_of_rgb_colors_survives_the_round_trip() {
        let steps = |by: usize| (0..=255_u8).step_by(by);
        let colors = steps(17).flat_map(|red| {
            steps(51).flat_map(move |green| steps(85).map(move |blue| Color::rgb(red, green, blue)))
        });
        for color in colors {
            assert_eq!(Hsv::of(color).to_color(), color, "{}", color.to_hex());
        }
    }

    #[test]
    fn gray_has_no_hue_and_no_saturation() {
        let gray = Hsv::of(Color::rgb(128, 128, 128));
        assert_eq!((gray.hue, gray.saturation), (0.0, 0.0));
        assert!((gray.value - 128.0 / 255.0).abs() < 1e-9);
    }

    #[test]
    fn square_corners_are_white_black_and_the_pure_hue() {
        let green = Hsv::of(Color::rgb(0, 255, 0));
        assert_eq!(
            green.with_square(0.0, 0.0).to_color(),
            Color::rgb(255, 255, 255)
        );
        assert_eq!(green.with_square(1.0, 1.0).to_color(), Color::rgb(0, 0, 0));
        assert_eq!(
            green.with_square(1.0, 0.0).to_color(),
            Color::rgb(0, 255, 0)
        );
    }

    #[test]
    fn points_past_the_square_and_the_bar_stick_to_the_edge() {
        let red = Hsv::of(Color::rgb(255, 0, 0));
        assert_eq!(red.with_square(1.4, -0.5), red.with_square(1.0, 0.0));
        assert_eq!(red.with_hue_at(1.2).to_color(), Color::rgb(255, 0, 0));
        assert_eq!(track_fraction(300.0, 224.0), 1.0);
        assert_eq!(track_fraction(10.0, 0.0), 0.0);
    }

    #[test]
    fn hue_change_keeps_saturation_and_brightness() {
        let stone = Hsv::of(super::super::MAP_PALETTE[0].0);
        let shifted = stone.with_hue_at(0.5);
        assert_eq!(
            (shifted.saturation, shifted.value),
            (stone.saturation, stone.value)
        );
        assert!((shifted.hue - 180.0).abs() < 1e-9);
    }
}
