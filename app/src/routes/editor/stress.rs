//! A cena de carga (`--stress-scene`) e o medidor de fps da tela do editor.

use std::rc::Rc;

use dioxus::prelude::*;

use crate::editor::fps_meter::{FrameMeter, FrameRateReadout, collect_frame_times};
use crate::editor::stress_scene::{STRESS_SCENE_SEED, StressScene};
use crate::launch_options::SceneMode;

/// A cena de carga e o medidor de fps; fora dela, nada roda.
#[derive(Clone, PartialEq)]
pub(super) struct StressState {
    pub(super) scene: Option<Rc<StressScene>>,
    meter: Signal<FrameMeter>,
}

impl StressState {
    pub(super) fn use_new(mode: SceneMode) -> Self {
        let meter = use_signal(FrameMeter::default);
        use_future(move || async move {
            if mode == SceneMode::Stress {
                collect_frame_times(meter).await;
            }
        });
        let scene = use_hook(|| stress_scene_for(mode));
        Self { scene, meter }
    }

    pub(super) fn readout(&self) -> FrameRateReadout {
        match self.scene {
            Some(_) => self.meter.read().readout(),
            None => FrameRateReadout::Off,
        }
    }
}

fn stress_scene_for(mode: SceneMode) -> Option<Rc<StressScene>> {
    (mode == SceneMode::Stress).then(|| Rc::new(StressScene::generate(STRESS_SCENE_SEED)))
}

/// O modo de cena que o `main.rs` pôs no contexto; sem ele, a cena normal.
pub(super) fn use_scene_mode() -> SceneMode {
    use_hook(|| try_consume_context::<SceneMode>().unwrap_or_default())
}
