use serde::{Deserialize, Serialize};

/// Um passo do traço de um ícone de nota, num quadro de 24 × 24 com o `y` para
/// baixo. Quem desenha converte para o seu lado (SVG no app, `tiny-skia` no render).
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{NoteIcon, OutlineStep};
///
/// assert!(matches!(NoteIcon::Note.outline()[0], OutlineStep::MoveTo { .. }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineStep {
    /// Começa um subtraço no ponto.
    MoveTo {
        /// Da esquerda para a direita.
        x: f32,
        /// De cima para baixo.
        y: f32,
    },
    /// Linha reta até o ponto.
    LineTo {
        /// Da esquerda para a direita.
        x: f32,
        /// De cima para baixo.
        y: f32,
    },
    /// Liga o ponto atual ao começo do subtraço.
    Close,
}

/// O ícone de uma nota do mestre.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::NoteIcon;
///
/// assert_eq!(serde_json::to_string(&NoteIcon::Danger)?, r#""danger""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteIcon {
    /// Folha com o canto dobrado: o lembrete comum.
    #[default]
    Note,
    /// Triângulo de aviso: armadilha, risco.
    Danger,
    /// Baú.
    Treasure,
    /// Lâminas cruzadas.
    Enemy,
    /// Olho.
    Secret,
    /// Chave.
    Key,
}

impl NoteIcon {
    /// Os ícones, na ordem em que a interface os oferece.
    pub const ALL: [Self; 6] = [
        Self::Note,
        Self::Danger,
        Self::Treasure,
        Self::Enemy,
        Self::Secret,
        Self::Key,
    ];

    /// O traço do ícone, para desenhar sem preenchimento, num quadro de 24 × 24.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{NoteIcon, OutlineStep};
    ///
    /// let danger = NoteIcon::Danger.outline();
    /// assert_eq!(danger[0], OutlineStep::MoveTo { x: 12.0, y: 3.0 });
    /// ```
    #[must_use]
    pub const fn outline(self) -> &'static [OutlineStep] {
        match self {
            Self::Note => NOTE,
            Self::Danger => DANGER,
            Self::Treasure => TREASURE,
            Self::Enemy => ENEMY,
            Self::Secret => SECRET,
            Self::Key => KEY,
        }
    }
}

use OutlineStep::{Close, LineTo, MoveTo};

// Os traços das telas aprovadas; as duas pálpebras do olho eram Bézier e vão em
// 8 retas cada.

const NOTE: &[OutlineStep] = &[
    MoveTo { x: 5.0, y: 3.0 },
    LineTo { x: 19.0, y: 3.0 },
    LineTo { x: 19.0, y: 15.0 },
    LineTo { x: 13.0, y: 21.0 },
    LineTo { x: 5.0, y: 21.0 },
    Close,
    MoveTo { x: 13.0, y: 21.0 },
    LineTo { x: 13.0, y: 15.0 },
    LineTo { x: 19.0, y: 15.0 },
];

const DANGER: &[OutlineStep] = &[
    MoveTo { x: 12.0, y: 3.0 },
    LineTo { x: 22.0, y: 20.0 },
    LineTo { x: 2.0, y: 20.0 },
    Close,
    MoveTo { x: 12.0, y: 9.0 },
    LineTo { x: 12.0, y: 14.0 },
    MoveTo { x: 12.0, y: 17.5 },
    LineTo { x: 12.0, y: 17.6 },
];

const TREASURE: &[OutlineStep] = &[
    MoveTo { x: 4.0, y: 10.0 },
    LineTo { x: 20.0, y: 10.0 },
    LineTo { x: 20.0, y: 20.0 },
    LineTo { x: 4.0, y: 20.0 },
    Close,
    MoveTo { x: 4.0, y: 10.0 },
    LineTo { x: 6.0, y: 4.0 },
    LineTo { x: 18.0, y: 4.0 },
    LineTo { x: 20.0, y: 10.0 },
    MoveTo { x: 11.0, y: 13.0 },
    LineTo { x: 13.0, y: 13.0 },
    LineTo { x: 13.0, y: 16.0 },
    LineTo { x: 11.0, y: 16.0 },
    Close,
];

const ENEMY: &[OutlineStep] = &[
    MoveTo { x: 5.0, y: 4.0 },
    LineTo { x: 19.0, y: 18.0 },
    MoveTo { x: 19.0, y: 4.0 },
    LineTo { x: 5.0, y: 18.0 },
    MoveTo { x: 4.0, y: 20.0 },
    LineTo { x: 7.0, y: 17.0 },
    MoveTo { x: 20.0, y: 20.0 },
    LineTo { x: 17.0, y: 17.0 },
];

const SECRET: &[OutlineStep] = &[
    MoveTo { x: 2.0, y: 12.0 },
    LineTo { x: 4.09, y: 9.375 },
    LineTo { x: 6.53, y: 7.5 },
    LineTo { x: 9.21, y: 6.375 },
    LineTo { x: 12.0, y: 6.0 },
    LineTo { x: 14.79, y: 6.375 },
    LineTo { x: 17.47, y: 7.5 },
    LineTo { x: 19.91, y: 9.375 },
    LineTo { x: 22.0, y: 12.0 },
    LineTo {
        x: 19.91,
        y: 14.625,
    },
    LineTo { x: 17.47, y: 16.5 },
    LineTo {
        x: 14.79,
        y: 17.625,
    },
    LineTo { x: 12.0, y: 18.0 },
    LineTo { x: 9.21, y: 17.625 },
    LineTo { x: 6.53, y: 16.5 },
    LineTo { x: 4.09, y: 14.625 },
    LineTo { x: 2.0, y: 12.0 },
    Close,
    MoveTo { x: 10.0, y: 10.0 },
    LineTo { x: 14.0, y: 10.0 },
    LineTo { x: 14.0, y: 14.0 },
    LineTo { x: 10.0, y: 14.0 },
    Close,
];

const KEY: &[OutlineStep] = &[
    MoveTo { x: 3.0, y: 10.0 },
    LineTo { x: 9.0, y: 10.0 },
    LineTo { x: 9.0, y: 16.0 },
    LineTo { x: 3.0, y: 16.0 },
    Close,
    MoveTo { x: 9.0, y: 13.0 },
    LineTo { x: 21.0, y: 13.0 },
    MoveTo { x: 17.0, y: 13.0 },
    LineTo { x: 17.0, y: 17.0 },
    MoveTo { x: 21.0, y: 13.0 },
    LineTo { x: 21.0, y: 17.0 },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn subpaths(icon: NoteIcon) -> usize {
        let steps = icon.outline().iter();
        steps
            .filter(|step| matches!(step, OutlineStep::MoveTo { .. }))
            .count()
    }

    #[test]
    fn each_icon_has_the_subpaths_of_the_approved_drawing() {
        assert_eq!(NoteIcon::ALL.map(subpaths), [2, 3, 3, 4, 2, 4]);
    }

    fn point(step: &OutlineStep) -> Option<(f32, f32)> {
        match *step {
            MoveTo { x, y } | LineTo { x, y } => Some((x, y)),
            Close => None,
        }
    }

    #[test]
    fn every_outline_stays_inside_the_24_by_24_frame() {
        let steps = NoteIcon::ALL.into_iter().flat_map(NoteIcon::outline);
        for (x, y) in steps.filter_map(point) {
            assert!(
                (0.0..=24.0).contains(&x) && (0.0..=24.0).contains(&y),
                "{x} {y}"
            );
        }
    }

    #[test]
    fn danger_is_a_closed_triangle_with_a_bar_and_a_dot() {
        let expected = [
            MoveTo { x: 12.0, y: 3.0 },
            LineTo { x: 22.0, y: 20.0 },
            LineTo { x: 2.0, y: 20.0 },
            Close,
            MoveTo { x: 12.0, y: 9.0 },
            LineTo { x: 12.0, y: 14.0 },
            MoveTo { x: 12.0, y: 17.5 },
            LineTo { x: 12.0, y: 17.6 },
        ];
        assert_eq!(NoteIcon::Danger.outline(), expected);
    }

    #[test]
    fn secret_lids_reach_above_and_below_the_corners() {
        let ys: Vec<f32> = NoteIcon::Secret
            .outline()
            .iter()
            .filter_map(|step| match *step {
                OutlineStep::LineTo { y, .. } => Some(y),
                _ => None,
            })
            .collect();
        assert!(ys.iter().any(|y| (y - 6.0).abs() < 0.01), "{ys:?}");
        assert!(ys.iter().any(|y| (y - 18.0).abs() < 0.01), "{ys:?}");
    }

    #[test]
    fn icons_serialize_in_snake_case() {
        let json = serde_json::to_string(&NoteIcon::ALL).unwrap();
        assert_eq!(
            json,
            r#"["note","danger","treasure","enemy","secret","key"]"#
        );
    }
}
