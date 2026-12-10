//! Iluminação: a cena do que se ilumina, o que barra a luz, o polígono que uma
//! fonte alcança e o encosto da luz para fora da parede.

mod blockers;
mod emitters;
mod nudge;
mod scene;
#[cfg(test)]
mod test_support;
mod visibility;

pub use blockers::LightBlockers;
pub use nudge::nudge_off_walls;
pub use scene::{LightScene, SceneArea, SceneDarkness, SceneGlow, SceneLight, light_scene};
pub use visibility::visibility_polygon;
