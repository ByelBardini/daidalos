//! Os valores das barras do Pincel, da Célula e da Borracha, sem UI, e os
//! passos das teclas `[` e `]`. Só em memória: não vão para o documento.

use daidalos_core::document::{BrushWidth, Paint, Softness};
use dioxus::html::geometry::WheelDelta;
use dioxus::prelude::Modifiers;
use thiserror::Error;

use crate::editor::frame::ShapeStyle;
use crate::editor::object_placing::wheel_direction;

/// Até esta largura o passo das teclas é o fino.
const FINE_UP_TO: f32 = 2.0;
const FINE_STEP: f32 = 0.25;
const COARSE_STEP: f32 = 0.5;
const MIN_WIDTH: f32 = 0.25;
const MAX_WIDTH: f32 = 10.0;

/// Lado do quadrado da ferramenta Célula, garantido em `1..=5` células.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::paint_settings::CellSize;
///
/// assert_eq!(CellSize::default().get(), 1);
/// assert!(CellSize::new(6).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSize(u8);

/// Tamanho de célula recusado.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::paint_settings::CellSize;
///
/// let refused = CellSize::new(0).unwrap_err();
/// assert_eq!(refused.to_string(), "cell brush size must be 1..=5 cells, got 0");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("cell brush size must be 1..=5 cells, got {value}")]
pub struct CellSizeError {
    /// O lado recusado.
    pub value: u8,
}

impl CellSize {
    /// Os tamanhos que a barra oferece, na ordem.
    pub const ALL: [Self; 5] = [Self(1), Self(2), Self(3), Self(4), Self(5)];

    /// Aceita `1..=5`.
    ///
    /// # Errors
    ///
    /// [`CellSizeError`] fora da faixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::paint_settings::CellSize;
    ///
    /// assert_eq!(CellSize::new(3).map(CellSize::get), Ok(3));
    /// ```
    pub const fn new(value: u8) -> Result<Self, CellSizeError> {
        if value < 1 || value > 5 {
            return Err(CellSizeError { value });
        }
        Ok(Self(value))
    }

    /// O lado em células.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    fn stepped(self, step: SizeStep) -> Self {
        let value = match step {
            SizeStep::Down => self.0.saturating_sub(1),
            SizeStep::Up => self.0.saturating_add(1),
        };
        Self::new(value).unwrap_or(self)
    }
}

impl Default for CellSize {
    fn default() -> Self {
        Self(1)
    }
}

/// Os dois modos da borracha.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::paint_settings::EraserMode;
///
/// assert_eq!(EraserMode::default(), EraserMode::Piece);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EraserMode {
    /// "Por onde passa": recorta o que o traço cobre.
    #[default]
    Piece,
    /// "Item inteiro": tira o item de cima sob o cursor.
    Item,
}

/// As ferramentas que têm valores próprios aqui.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintTool {
    /// Pincel.
    Brush,
    /// Pintar célula.
    Cell,
    /// Borracha.
    Eraser,
}

/// O sentido de um passo de tamanho.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::paint_settings::SizeStep;
///
/// assert_eq!(SizeStep::from_key(']'), Some(SizeStep::Up));
/// assert_eq!(SizeStep::from_key('x'), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeStep {
    /// `[`.
    Down,
    /// `]`.
    Up,
}

impl SizeStep {
    /// A tecla `[` diminui, a `]` aumenta; as outras não são passo.
    #[must_use]
    pub const fn from_key(key: char) -> Option<Self> {
        match key {
            '[' => Some(Self::Down),
            ']' => Some(Self::Up),
            _ => None,
        }
    }

    /// Shift+roda para cima aumenta, para baixo diminui; sem Shift, ou com
    /// Ctrl, a roda é do zoom.
    #[must_use]
    pub fn from_wheel(delta: WheelDelta, modifiers: Modifiers) -> Option<Self> {
        if !modifiers.contains(Modifiers::SHIFT) || modifiers.contains(Modifiers::CONTROL) {
            return None;
        }
        let direction = wheel_direction(delta);
        if direction < 0.0 {
            Some(Self::Up)
        } else if direction > 0.0 {
            Some(Self::Down)
        } else {
            None
        }
    }
}

/// Os valores das três barras. A tinta é do Pincel e da Célula, separada da
/// "Próxima forma".
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::paint_settings::{PaintSettings, PaintTool, SizeStep};
///
/// let wider = PaintSettings::default().stepped(PaintTool::Brush, SizeStep::Up);
/// assert_eq!(wider.width.get(), 2.5);
/// assert_eq!(wider.eraser_width.get(), 2.0);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PaintSettings {
    /// Cor ou textura do pincel e da célula.
    pub paint: Paint,
    /// Largura do pincel.
    pub width: BrushWidth,
    /// Desfoque do pincel.
    pub softness: Softness,
    /// Lado do quadrado da célula.
    pub cell_size: CellSize,
    /// Largura da borracha.
    pub eraser_width: BrushWidth,
    /// Desfoque da borracha.
    pub eraser_softness: Softness,
    /// O que a borracha tira.
    pub eraser_mode: EraserMode,
}

impl Default for PaintSettings {
    fn default() -> Self {
        Self {
            paint: ShapeStyle::default().fill,
            width: BrushWidth::DEFAULT,
            softness: Softness::DEFAULT,
            cell_size: CellSize::default(),
            eraser_width: BrushWidth::DEFAULT,
            eraser_softness: Softness::DEFAULT,
            eraser_mode: EraserMode::default(),
        }
    }
}

impl PaintSettings {
    /// Os valores depois de um `[` ou `]` com `tool` ativa, presos na faixa. A
    /// borracha em "Item inteiro" não tem tamanho, então nada muda.
    #[must_use]
    pub fn stepped(&self, tool: PaintTool, step: SizeStep) -> Self {
        let mut next = self.clone();
        match tool {
            PaintTool::Brush => next.width = stepped_width(self.width, step),
            PaintTool::Cell => next.cell_size = self.cell_size.stepped(step),
            PaintTool::Eraser if self.eraser_mode == EraserMode::Piece => {
                next.eraser_width = stepped_width(self.eraser_width, step);
            }
            PaintTool::Eraser => {}
        }
        next
    }
}

/// 0,25 em 0,25 até 2 e de 0,5 acima; um passo nunca pula o 2.
fn stepped_width(width: BrushWidth, step: SizeStep) -> BrushWidth {
    let now = width.get();
    let next = match step {
        SizeStep::Up if now < FINE_UP_TO => (now + FINE_STEP).min(FINE_UP_TO),
        SizeStep::Up => now + COARSE_STEP,
        SizeStep::Down if now > FINE_UP_TO => (now - COARSE_STEP).max(FINE_UP_TO),
        SizeStep::Down => now - FINE_STEP,
    };
    BrushWidth::new(next.clamp(MIN_WIDTH, MAX_WIDTH)).unwrap_or(width)
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::Color;

    use super::*;

    fn with_width(width: f32) -> PaintSettings {
        let width = BrushWidth::new(width).expect("in range");
        PaintSettings {
            width,
            eraser_width: width,
            ..PaintSettings::default()
        }
    }

    fn brushed(width: f32, step: SizeStep) -> f32 {
        with_width(width)
            .stepped(PaintTool::Brush, step)
            .width
            .get()
    }

    #[test]
    fn defaults_are_the_ones_of_the_contract() {
        let settings = PaintSettings::default();
        assert_eq!(settings.paint, Paint::Solid(Color::rgb(0x8a, 0x82, 0x73)));
        assert_eq!((settings.width.get(), settings.softness.get()), (2.0, 0.0));
        assert_eq!(settings.cell_size.get(), 1);
        assert_eq!(settings.eraser_width.get(), 2.0);
        assert_eq!(settings.eraser_softness.get(), 0.0);
        assert_eq!(settings.eraser_mode, EraserMode::Piece);
    }

    #[test]
    fn brackets_step_a_quarter_up_to_two_and_a_half_above() {
        const CASES: [(f32, SizeStep, f32); 8] = [
            (1.0, SizeStep::Up, 1.25),
            (1.9, SizeStep::Up, 2.0),
            (2.0, SizeStep::Up, 2.5),
            (3.0, SizeStep::Up, 3.5),
            (2.0, SizeStep::Down, 1.75),
            (2.25, SizeStep::Down, 2.0),
            (2.5, SizeStep::Down, 2.0),
            (1.0, SizeStep::Down, 0.75),
        ];
        for (width, step, expected) in CASES {
            assert_eq!(brushed(width, step), expected, "{width} {step:?}");
        }
    }

    #[test]
    fn brackets_stop_at_the_width_limits() {
        assert_eq!(brushed(0.25, SizeStep::Down), 0.25);
        assert_eq!(brushed(10.0, SizeStep::Up), 10.0);
        assert_eq!(brushed(9.75, SizeStep::Up), 10.0);
    }

    #[test]
    fn brackets_stop_at_one_and_five_cells() {
        let mut settings = PaintSettings::default();
        settings = settings.stepped(PaintTool::Cell, SizeStep::Down);
        assert_eq!(settings.cell_size.get(), 1);
        for expected in [2, 3, 4, 5, 5] {
            settings = settings.stepped(PaintTool::Cell, SizeStep::Up);
            assert_eq!(settings.cell_size.get(), expected);
        }
        assert_eq!(settings.width.get(), 2.0);
    }

    #[test]
    fn brackets_change_only_the_active_tool() {
        let eraser = with_width(3.0).stepped(PaintTool::Eraser, SizeStep::Up);
        assert_eq!((eraser.eraser_width.get(), eraser.width.get()), (3.5, 3.0));
        let item = PaintSettings {
            eraser_mode: EraserMode::Item,
            ..with_width(3.0)
        };
        assert_eq!(item.stepped(PaintTool::Eraser, SizeStep::Up), item);
    }

    #[test]
    fn shift_wheel_up_grows_and_down_shrinks_on_either_axis() {
        let step = |x, y| SizeStep::from_wheel(WheelDelta::pixels(x, y, 0.0), Modifiers::SHIFT);
        assert_eq!(step(-100.0, 0.0), Some(SizeStep::Up));
        assert_eq!(step(0.0, -100.0), Some(SizeStep::Up));
        assert_eq!(step(100.0, 0.0), Some(SizeStep::Down));
        assert_eq!(step(0.0, 0.0), None);
    }

    #[test]
    fn a_wheel_without_shift_or_with_ctrl_is_no_step() {
        let ctrl_shift = Modifiers::CONTROL | Modifiers::SHIFT;
        for modifiers in [Modifiers::empty(), Modifiers::ALT, ctrl_shift] {
            let delta = WheelDelta::pixels(0.0, -100.0, 0.0);
            assert_eq!(
                SizeStep::from_wheel(delta, modifiers),
                None,
                "{modifiers:?}"
            );
        }
    }

    #[test]
    fn only_the_brackets_are_steps() {
        assert_eq!(SizeStep::from_key('['), Some(SizeStep::Down));
        assert_eq!(SizeStep::from_key(']'), Some(SizeStep::Up));
        assert_eq!(SizeStep::from_key('-'), None);
    }

    #[test]
    fn cell_size_outside_one_to_five_is_refused_citing_the_value() {
        for value in [0, 6] {
            assert_eq!(CellSize::new(value), Err(CellSizeError { value }));
        }
        assert_eq!(
            CellSize::ALL.map(CellSize::get),
            [1, 2, 3, 4, 5],
            "the bar offers every size"
        );
    }
}
