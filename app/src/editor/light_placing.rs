//! A "próxima luz" da ferramenta Luz, sem UI: o que a barra escolheu e o
//! [`PointLight`] que o clique põe no mapa. O snap é de quem traduz o ponteiro.

use daidalos_core::document::{LightId, LightRadius, LightSource, MapDocument, PointLight};
use daidalos_core::geometry::WorldPoint;
use daidalos_core::lighting::nudge_off_walls;

use crate::editor::paint_settings::SizeStep;

/// Um passo do raio, em células: o mesmo do controle da barra.
const RADIUS_STEP: f32 = 0.5;
/// A faixa do [`LightRadius`] do core, onde a roda para.
const RADIUS_LIMITS: (f32, f32) = (0.5, 40.0);

/// A luz com o raio um passo maior ou menor, preso na faixa.
pub(crate) fn stepped_radius(source: LightSource, step: SizeStep) -> LightSource {
    let change = match step {
        SizeStep::Down => -RADIUS_STEP,
        SizeStep::Up => RADIUS_STEP,
    };
    let (min, max) = RADIUS_LIMITS;
    LightRadius::new((source.radius.get() + change).clamp(min, max))
        .map_or(source, |radius| LightSource { radius, ..source })
}

/// O que o próximo clique da ferramenta Luz põe no mapa.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_placing::LightPlacing;
/// use daidalos_core::document::LightSource;
///
/// assert_eq!(LightPlacing::default().source(), LightSource::DEFAULT);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightPlacing {
    source: LightSource,
}

impl Default for LightPlacing {
    fn default() -> Self {
        Self {
            source: LightSource::DEFAULT,
        }
    }
}

impl LightPlacing {
    /// A luz que o próximo clique emite.
    #[must_use]
    pub const fn source(&self) -> LightSource {
        self.source
    }

    /// A barra trocou o estilo da próxima luz.
    pub const fn set_source(&mut self, source: LightSource) {
        self.source = source;
    }

    /// Um passo de Shift+roda no raio.
    pub(crate) fn step_radius(&mut self, step: SizeStep) {
        self.source = stepped_radius(self.source, step);
    }

    /// O ponto de luz em `at` (já com o snap); sobre uma parede, encostado
    /// para o lado de `toward`, o cursor sem snap. A tupla é `(at, toward)`.
    #[must_use]
    pub fn placed_on(
        &self,
        id: LightId,
        (at, toward): (WorldPoint, WorldPoint),
        document: &MapDocument,
    ) -> PointLight {
        PointLight {
            id,
            position: nudge_off_walls(at, toward, document),
            source: self.source,
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{
        Color, DocumentName, LayerId, LightIntensity, LightSoftness, Wall, WallId, WallThickness,
    };
    use uuid::Uuid;

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    fn id() -> LightId {
        LightId::from_uuid(Uuid::from_u128(7))
    }

    fn crypt() -> MapDocument {
        MapDocument::new(DocumentName::new("Cripta").expect("valid name"))
    }

    /// Uma parede horizontal de (0, 0) a (4, 0).
    fn walled() -> MapDocument {
        let wall = Wall::new(
            WallId::from_uuid(Uuid::from_u128(1)),
            vec![point(0.0, 0.0), point(4.0, 0.0)],
            false,
            WallThickness::DEFAULT,
            daidalos_core::document::Paint::Solid(Color::rgb(0, 0, 0)),
            Vec::new(),
        )
        .expect("valid wall");
        let mut map = crypt();
        EditCommand::AddWall {
            layer: LayerId::SECOND,
            wall,
        }
        .apply(&mut map)
        .expect("the wall fits");
        map
    }

    #[test]
    fn the_first_light_is_the_contract_default() {
        let light =
            LightPlacing::default().placed_on(id(), (point(2.0, 3.0), point(2.2, 3.1)), &crypt());
        assert_eq!(light.id, id());
        assert_eq!(light.position, point(2.0, 3.0));
        let source = light.source;
        assert_eq!(source.color, Color::rgb(0xff, 0xd9, 0xa0));
        assert!((source.intensity.get() - 0.9).abs() < f32::EPSILON);
        assert!((source.radius.get() - 4.0).abs() < f32::EPSILON);
        assert!((source.softness.get() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn the_light_takes_the_style_chosen_on_the_bar() {
        let chosen = LightSource {
            color: Color::rgb(0x20, 0x40, 0xff),
            intensity: LightIntensity::new(0.5).expect("in range"),
            radius: LightRadius::new(8.0).expect("in range"),
            softness: LightSoftness::new(0.25).expect("in range"),
        };
        let mut placing = LightPlacing::default();
        placing.set_source(chosen);
        assert_eq!(placing.source(), chosen);
        let light = placing.placed_on(id(), (point(1.0, 1.0), point(1.0, 1.0)), &crypt());
        assert_eq!(light.source, chosen);
    }

    #[test]
    fn on_a_wall_it_moves_to_the_side_of_the_cursor() {
        let map = walled();
        for (cursor, expected) in [(0.4, 0.15), (-0.4, -0.15)] {
            let spot = (point(1.0, 0.0), point(1.2, cursor));
            let light = LightPlacing::default().placed_on(id(), spot, &map);
            assert!(
                (light.position.y() - expected).abs() < 1e-4,
                "cursor {cursor}: {:?}",
                light.position
            );
        }
    }

    #[test]
    fn a_radius_step_is_half_a_cell_and_stops_at_the_limits() {
        let mut placing = LightPlacing::default();
        placing.step_radius(SizeStep::Up);
        assert!((placing.source().radius.get() - 4.5).abs() < f32::EPSILON);
        for _ in 0..200 {
            placing.step_radius(SizeStep::Up);
        }
        assert!((placing.source().radius.get() - 40.0).abs() < f32::EPSILON);
        for _ in 0..200 {
            placing.step_radius(SizeStep::Down);
        }
        assert!((placing.source().radius.get() - 0.5).abs() < f32::EPSILON);
    }
}
