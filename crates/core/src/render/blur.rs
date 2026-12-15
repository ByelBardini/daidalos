//! Desfoque de uma máscara em três passadas de média móvel, como o
//! `feGaussianBlur` do SVG. Fora do buffer vale zero.

use crate::export::BLUR_REACH;

use super::canvas::whole;

/// Uma linha ou coluna do buffer: o primeiro índice, o passo e o tamanho.
#[derive(Clone, Copy)]
struct Line {
    first: usize,
    stride: usize,
    count: usize,
}

/// Quantos pixels antes e depois entram na média de cada passada.
type Window = (usize, usize);

/// As três janelas do desvio, em pixels (a conta da especificação do SVG).
fn windows(deviation: f32) -> [Window; 3] {
    let size = whole((deviation * 3.0 * std::f32::consts::TAU.sqrt() / 4.0 + 0.5).floor());
    let size = usize::try_from(size).unwrap_or(0);
    let half = size / 2;
    if size % 2 == 1 {
        return [(half, half); 3];
    }
    let short = half.saturating_sub(1);
    [(half, short), (short, half), (half, half)]
}

/// Até onde o desfoque alcança: os 3 desvios do editor, nunca menos que o das
/// janelas.
pub(super) fn reach(deviation: f32) -> i32 {
    if deviation <= 0.0 {
        return 0;
    }
    let spread: usize = windows(deviation)
        .iter()
        .map(|&(before, after)| before.max(after))
        .sum();
    let spread = i32::try_from(spread).unwrap_or(i32::MAX);
    whole((BLUR_REACH * deviation).ceil()).max(spread)
}

/// Borra um buffer de `width` colunas.
pub(super) fn blur(alpha: &mut [u8], width: usize, deviation: f32) {
    if deviation <= 0.0 || width == 0 {
        return;
    }
    let height = alpha.len() / width;
    for window in windows(deviation) {
        let rows = (0..height).map(|row| Line {
            first: row * width,
            stride: 1,
            count: width,
        });
        let columns = (0..width).map(|first| Line {
            first,
            stride: width,
            count: height,
        });
        rows.chain(columns)
            .for_each(|line| average(alpha, line, window));
    }
}

/// Média móvel ao longo de uma linha ou coluna de `values`.
fn average(values: &mut [u8], line: Line, window: Window) {
    let Line {
        first,
        stride,
        count,
    } = line;
    let (before, after) = window;
    let size = u32::try_from(before + after + 1).unwrap_or(u32::MAX);
    let source: Vec<u8> = (0..count).map(|at| values[first + at * stride]).collect();
    let value = |at: usize| source.get(at).copied().map_or(0, u32::from);
    let mut sum: u32 = (0..after).map(value).sum();
    for at in 0..count {
        sum += value(at + after);
        let mean = (sum + size / 2) / size;
        values[first + at * stride] = u8::try_from(mean).unwrap_or(u8::MAX);
        if let Some(leaving) = at.checked_sub(before) {
            sum -= value(leaving);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_deviation_keeps_the_mask_and_has_no_reach() {
        let mut alpha = vec![0, 255, 0];
        blur(&mut alpha, 3, 0.0);
        assert_eq!(alpha, [0, 255, 0]);
        assert_eq!(reach(0.0), 0);
    }

    #[test]
    fn a_dot_spreads_the_same_way_to_the_four_sides() {
        let mut alpha = vec![0; 21 * 21];
        alpha[10 * 21 + 10] = 255;
        for row in 9..=11 {
            alpha[row * 21 + 9..row * 21 + 12].fill(255);
        }
        blur(&mut alpha, 21, 2.0);
        let at = |x: usize, y: usize| alpha[y * 21 + x];
        assert_eq!(at(7, 10), at(13, 10));
        assert_eq!(at(10, 7), at(10, 13));
        assert_eq!(at(7, 10), at(10, 7));
        assert!(at(10, 10) > at(7, 10) && at(7, 10) > 0, "{alpha:?}");
    }

    #[test]
    fn nothing_passes_the_reach() {
        for deviation in [0.6, 1.0, 2.5, 7.0] {
            let margin = usize::try_from(reach(deviation)).unwrap();
            let mut alpha = vec![0; 2 * margin + 3];
            alpha[margin + 1] = 255;
            blur(&mut alpha, 2 * margin + 3, deviation);
            assert_eq!((alpha[0], alpha[2 * margin + 2]), (0, 0), "{deviation}");
        }
    }

    #[test]
    fn a_flat_area_stays_flat_away_from_the_border() {
        let mut alpha = vec![200; 41 * 41];
        blur(&mut alpha, 41, 2.0);
        assert_eq!(alpha[20 * 41 + 20], 200);
    }
}
