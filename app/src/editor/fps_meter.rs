//! O medidor de quadros da cena de carga: guarda os últimos intervalos entre
//! quadros e dá a mediana e o p95. Os intervalos vêm do
//! `requestAnimationFrame` do webview ([`collect_frame_times`]); o core não
//! tem relógio, e a conta aqui é pura.

use std::collections::VecDeque;

use dioxus::prelude::*;
use thiserror::Error;

/// Quantos intervalos o medidor guarda: ~2 s a 60 fps.
pub const FRAME_WINDOW: usize = 120;

/// O percentil da cauda que a regra do spike confere (p95 ≤ 25 ms).
const TAIL_PERCENT: usize = 95;

/// Intervalo de quadro que não é um tempo: negativo, `NaN` ou infinito.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::fps_meter::{FrameMeter, FrameSampleError};
///
/// let refused = FrameMeter::default().record(-1.0).unwrap_err();
/// assert_eq!(refused, FrameSampleError::NotADuration { interval_ms: -1.0 });
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum FrameSampleError {
    /// O intervalo precisa ser finito e `>= 0` ms.
    #[error("frame interval must be a finite number of ms >= 0, got {interval_ms}")]
    NotADuration {
        /// O intervalo recebido, em ms.
        interval_ms: f64,
    },
}

/// Mediana e p95 dos intervalos da janela, em ms.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::fps_meter::FrameMeter;
///
/// let mut meter = FrameMeter::default();
/// meter.record(16.0)?;
/// let stats = meter.stats().expect("one sample");
/// assert_eq!(stats.fps(), 62.5);
/// # Ok::<(), daidalos_app::editor::fps_meter::FrameSampleError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameStats {
    median_ms: f64,
    p95_ms: f64,
}

impl FrameStats {
    /// O intervalo mediano, em ms.
    #[must_use]
    pub const fn median_ms(self) -> f64 {
        self.median_ms
    }

    /// O intervalo do p95, em ms.
    #[must_use]
    pub const fn p95_ms(self) -> f64 {
        self.p95_ms
    }

    /// Quadros por segundo pela mediana (`1000 ÷ mediana`).
    #[must_use]
    pub fn fps(self) -> f64 {
        1000.0 / self.median_ms
    }
}

/// O que o rodapé mostra do medidor.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum FrameRateReadout {
    /// Fora da cena de carga: nenhum texto de fps.
    #[default]
    Off,
    /// Na cena de carga, antes do primeiro quadro: "— fps".
    Waiting,
    /// Na cena de carga, com amostras: "58 fps · 17,2 ms".
    Measured(FrameStats),
}

/// A janela dos últimos [`FRAME_WINDOW`] intervalos entre quadros.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::fps_meter::FrameMeter;
///
/// let mut meter = FrameMeter::default();
/// assert!(meter.stats().is_none());
/// for _ in 0..60 {
///     meter.record(16.0)?;
/// }
/// assert_eq!(meter.stats().expect("60 samples").median_ms(), 16.0);
/// # Ok::<(), daidalos_app::editor::fps_meter::FrameSampleError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FrameMeter {
    intervals_ms: VecDeque<f64>,
}

impl FrameMeter {
    /// Guarda um intervalo; passando de [`FRAME_WINDOW`], o mais antigo sai.
    ///
    /// # Errors
    ///
    /// [`FrameSampleError::NotADuration`] com intervalo negativo ou não
    /// finito; a janela fica como estava.
    pub fn record(&mut self, interval_ms: f64) -> Result<(), FrameSampleError> {
        if !interval_ms.is_finite() || interval_ms < 0.0 {
            return Err(FrameSampleError::NotADuration { interval_ms });
        }
        if self.intervals_ms.len() == FRAME_WINDOW {
            self.intervals_ms.pop_front();
        }
        self.intervals_ms.push_back(interval_ms);
        Ok(())
    }

    /// Quantos intervalos a janela tem.
    #[must_use]
    pub fn len(&self) -> usize {
        self.intervals_ms.len()
    }

    /// A janela está vazia.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.intervals_ms.is_empty()
    }

    /// Mediana e p95 da janela; `None` sem amostras.
    #[must_use]
    pub fn stats(&self) -> Option<FrameStats> {
        let mut sorted: Vec<f64> = self.intervals_ms.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        Some(FrameStats {
            median_ms: median(&sorted)?,
            p95_ms: nearest_rank(&sorted, TAIL_PERCENT)?,
        })
    }

    /// O que o rodapé mostra na cena de carga.
    #[must_use]
    pub fn readout(&self) -> FrameRateReadout {
        self.stats()
            .map_or(FrameRateReadout::Waiting, FrameRateReadout::Measured)
    }
}

/// Mediana de uma lista ordenada (a média dos dois do meio, se par).
fn median(sorted: &[f64]) -> Option<f64> {
    let upper = *sorted.get(sorted.len() / 2)?;
    if sorted.len() % 2 == 1 {
        return Some(upper);
    }
    let lower = *sorted.get(sorted.len() / 2 - 1)?;
    Some(f64::midpoint(lower, upper))
}

/// Percentil pelo posto mais próximo: o menor valor com pelo menos
/// `percent` % das amostras abaixo ou iguais a ele.
fn nearest_rank(sorted: &[f64], percent: usize) -> Option<f64> {
    let rank = sorted.len().checked_mul(percent)?.div_ceil(100);
    sorted.get(rank.checked_sub(1)?).copied()
}

/// O laço do `requestAnimationFrame` no webview: mede o intervalo entre
/// quadros e manda os lotes ao Rust a cada 250 ms.
const FRAME_PROBE_JS: &str = r"
let last = null;
let batch = [];
function tick(now) {
    if (last !== null) { batch.push(now - last); }
    last = now;
    requestAnimationFrame(tick);
}
requestAnimationFrame(tick);
setInterval(() => {
    if (batch.length > 0) { dioxus.send(batch); batch = []; }
}, 250);
await new Promise(() => {});
";

/// Quantos lotes (de 250 ms) entre duas linhas de log do medidor: 1 s.
const BATCHES_PER_LOG: u32 = 4;

/// Liga o medidor ao webview: roda o laço do `requestAnimationFrame` por
/// `document::eval` e grava cada intervalo em `meter`. A cada segundo,
/// registra mediana e p95 no log (`info`), que é onde a medição do spike lê
/// o p95. Só termina se o webview fechar o canal.
pub async fn collect_frame_times(mut meter: Signal<FrameMeter>) {
    let mut probe = document::eval(FRAME_PROBE_JS);
    let mut batches = 0_u32;
    while let Some(batch) = next_batch(&mut probe).await {
        record_batch(&mut meter.write(), &batch);
        batches = (batches + 1) % BATCHES_PER_LOG;
        if batches == 0 {
            log_stats(&meter.read());
        }
    }
}

/// O próximo lote do laço do webview; `None` quando o canal fechou.
async fn next_batch(probe: &mut document::Eval) -> Option<Vec<f64>> {
    probe
        .recv::<Vec<f64>>()
        .await
        .inspect_err(|error| tracing::warn!(?error, "frame probe stopped"))
        .ok()
}

fn record_batch(meter: &mut FrameMeter, batch: &[f64]) {
    for &interval_ms in batch {
        if let Err(error) = meter.record(interval_ms) {
            tracing::warn!(%error, "frame interval dropped");
        }
    }
}

fn log_stats(meter: &FrameMeter) {
    let Some(stats) = meter.stats() else {
        return;
    };
    tracing::info!(
        fps = format!("{:.1}", stats.fps()),
        median_ms = format!("{:.1}", stats.median_ms()),
        p95_ms = format!("{:.1}", stats.p95_ms()),
        samples = meter.len(),
        "stress scene frame times"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meter_with(intervals_ms: &[f64]) -> FrameMeter {
        let mut meter = FrameMeter::default();
        for &interval in intervals_ms {
            meter
                .record(interval)
                .expect("test intervals are durations");
        }
        meter
    }

    fn sixty_with(outliers: usize) -> Vec<f64> {
        let mut intervals = vec![16.0; 60 - outliers];
        intervals.extend(std::iter::repeat_n(100.0, outliers));
        intervals
    }

    #[test]
    fn steady_16_ms_is_62_5_fps_with_p95_16() {
        let stats = meter_with(&[16.0; 60]).stats().expect("60 samples");
        assert!((stats.median_ms() - 16.0).abs() < f64::EPSILON, "{stats:?}");
        assert!((stats.fps() - 62.5).abs() < 1e-9, "{stats:?}");
        assert!((stats.p95_ms() - 16.0).abs() < f64::EPSILON, "{stats:?}");
    }

    #[test]
    fn one_slow_frame_does_not_move_the_median() {
        let stats = meter_with(&sixty_with(1)).stats().expect("60 samples");
        assert!((stats.median_ms() - 16.0).abs() < f64::EPSILON, "{stats:?}");
    }

    #[test]
    fn p95_rises_when_more_than_5_percent_of_frames_are_slow() {
        // 6 de 60 = 10 %: o posto 57 cai nos lentos. Com 1 de 60 (1,7 %) o
        // p95 continua 16 ms; é a definição do percentil.
        let stats = meter_with(&sixty_with(6)).stats().expect("60 samples");
        assert!((stats.median_ms() - 16.0).abs() < f64::EPSILON, "{stats:?}");
        assert!((stats.p95_ms() - 100.0).abs() < f64::EPSILON, "{stats:?}");
    }

    #[test]
    fn p95_stays_at_the_steady_frame_with_one_slow_frame() {
        let stats = meter_with(&sixty_with(1)).stats().expect("60 samples");
        assert!((stats.p95_ms() - 16.0).abs() < f64::EPSILON, "{stats:?}");
    }

    #[test]
    fn median_of_an_even_window_is_the_mean_of_the_middle_two() {
        let stats = meter_with(&[10.0, 30.0, 20.0, 40.0])
            .stats()
            .expect("4 samples");
        assert!((stats.median_ms() - 25.0).abs() < f64::EPSILON, "{stats:?}");
    }

    #[test]
    fn window_drops_the_oldest_past_120_samples() {
        let mut intervals = vec![100.0; FRAME_WINDOW];
        intervals.extend([16.0; FRAME_WINDOW]);
        let meter = meter_with(&intervals);
        assert_eq!(meter.len(), FRAME_WINDOW);
        let stats = meter.stats().expect("a full window");
        assert!((stats.p95_ms() - 16.0).abs() < f64::EPSILON, "{stats:?}");
    }

    #[test]
    fn no_samples_has_no_stats_and_reads_as_waiting() {
        let meter = FrameMeter::default();
        assert!(meter.is_empty());
        assert_eq!(meter.stats(), None);
        assert_eq!(meter.readout(), FrameRateReadout::Waiting);
    }

    #[test]
    fn samples_read_as_measured() {
        let meter = meter_with(&[16.0]);
        assert!(matches!(meter.readout(), FrameRateReadout::Measured(_)));
    }

    #[test]
    fn refuses_negative_and_non_finite_intervals_keeping_the_window() {
        let mut meter = meter_with(&[16.0]);
        for bad in [-0.5, f64::NAN, f64::INFINITY] {
            let refused = meter.record(bad).expect_err("not a duration");
            assert!(refused.to_string().contains("finite number of ms >= 0"));
        }
        assert_eq!(meter.len(), 1);
    }

    #[test]
    fn record_batch_skips_the_bad_samples() {
        let mut meter = FrameMeter::default();
        record_batch(&mut meter, &[16.0, f64::NAN, 17.0]);
        assert_eq!(meter.len(), 2);
    }
}
