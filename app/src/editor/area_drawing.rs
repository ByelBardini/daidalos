//! A próxima área de luz, sem UI: a forma traçada e o efeito escolhidos na
//! barra. O traço em si é o das formas (`shape_drawing`, `polygon_drawing`),
//! com a ferramenta que [`AreaShape::drawing_tool`] aponta.

use daidalos_core::document::{
    Ambient, AreaEffect, AreaId, Color, Darkness, LightArea, LightSource,
};
use daidalos_core::geometry::ShapeGeometry;

use crate::editor::tool::EditorTool;

/// A forma da próxima área.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AreaShape {
    /// A caixa do arraste.
    #[default]
    Rectangle,
    /// A elipse inscrita na caixa do arraste.
    Ellipse,
    /// Clique ponto a ponto.
    Polygon,
}

impl AreaShape {
    /// Todas, na ordem da barra.
    pub const ALL: [Self; 3] = [Self::Rectangle, Self::Ellipse, Self::Polygon];

    /// A ferramenta de forma que traça esta (o gesto, a dica e o nome dela).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::area_drawing::AreaShape;
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(AreaShape::Polygon.drawing_tool(), EditorTool::Polygon);
    /// ```
    #[must_use]
    pub const fn drawing_tool(self) -> EditorTool {
        match self {
            Self::Rectangle => EditorTool::Rectangle,
            Self::Ellipse => EditorTool::Ellipse,
            Self::Polygon => EditorTool::Polygon,
        }
    }
}

/// O que a área faz com a luz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AreaEffectKind {
    /// Troca o ambiente ali.
    #[default]
    Ambient,
    /// Nada ilumina ali.
    MagicDarkness,
    /// A área é uma fonte de luz.
    Light,
}

impl AreaEffectKind {
    /// Todos, na ordem da barra.
    pub const ALL: [Self; 3] = [Self::Ambient, Self::MagicDarkness, Self::Light];
}

/// O efeito escolhido na barra. A cor e a escuridão ficam guardadas enquanto a
/// escuridão mágica está escolhida.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::area_drawing::{AreaEffectKind, AreaTint};
/// use daidalos_core::document::AreaEffect;
///
/// let mut tint = AreaTint::default();
/// tint.kind = AreaEffectKind::MagicDarkness;
/// assert_eq!(tint.effect(), AreaEffect::MagicDarkness);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AreaTint {
    /// Ambiente, escuridão mágica ou luz.
    pub kind: AreaEffectKind,
    /// A cor e a escuridão do efeito "Ambiente".
    pub ambient: Ambient,
    /// A luz do efeito "Luz": a mesma de um ponto.
    pub glow: LightSource,
}

impl Default for AreaTint {
    /// "Ambiente" claro como o dia: `#ffffff`, sem escuridão.
    #[expect(clippy::expect_used, reason = "0 está na faixa de escuridão")]
    fn default() -> Self {
        let darkness = Darkness::new(0.0).expect("0 lies inside 0.0..=1.0");
        Self {
            kind: AreaEffectKind::Ambient,
            ambient: Ambient {
                color: Color::rgb(0xff, 0xff, 0xff),
                darkness,
            },
            glow: LightSource::DEFAULT,
        }
    }
}

impl From<AreaEffect> for AreaTint {
    /// O que a barra mostra para uma área pronta; a escuridão mágica guarda o
    /// "Ambiente" padrão para quando for trocada.
    fn from(effect: AreaEffect) -> Self {
        match effect {
            AreaEffect::Ambient(ambient) => Self {
                kind: AreaEffectKind::Ambient,
                ambient,
                ..Self::default()
            },
            AreaEffect::Light(glow) => Self {
                kind: AreaEffectKind::Light,
                glow,
                ..Self::default()
            },
            AreaEffect::MagicDarkness => Self {
                kind: AreaEffectKind::MagicDarkness,
                ..Self::default()
            },
        }
    }
}

impl AreaTint {
    /// O efeito que vai para o documento.
    #[must_use]
    pub const fn effect(self) -> AreaEffect {
        match self.kind {
            AreaEffectKind::Ambient => AreaEffect::Ambient(self.ambient),
            AreaEffectKind::MagicDarkness => AreaEffect::MagicDarkness,
            AreaEffectKind::Light => AreaEffect::Light(self.glow),
        }
    }
}

/// A próxima área: forma e efeito.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::area_drawing::{AreaBrush, AreaShape};
///
/// assert_eq!(AreaBrush::default().shape, AreaShape::Rectangle);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AreaBrush {
    /// Como o traço é feito.
    pub shape: AreaShape,
    /// O que a área faz.
    pub tint: AreaTint,
}

impl AreaBrush {
    /// A área com o contorno traçado e o efeito da barra.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::area_drawing::AreaBrush;
    /// use daidalos_core::document::AreaId;
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
    /// use uuid::Uuid;
    ///
    /// let corners = (WorldPoint::new(0.0, 0.0)?, WorldPoint::new(2.0, 2.0)?);
    /// let room = ShapeGeometry::rect(WorldRect::from_corners(corners.0, corners.1))?;
    /// let area = AreaBrush::default().area(AreaId::from_uuid(Uuid::nil()), room.clone());
    /// assert_eq!(area.geometry, room);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn area(self, id: AreaId, geometry: ShapeGeometry) -> LightArea {
        LightArea {
            id,
            geometry,
            effect: self.tint.effect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::geometry::{WorldPoint, WorldRect};
    use uuid::Uuid;

    use super::*;

    fn room() -> ShapeGeometry {
        let corner = |x, y| WorldPoint::new(x, y).expect("finite");
        ShapeGeometry::rect(WorldRect::from_corners(corner(0.0, 0.0), corner(4.0, 3.0)))
            .expect("has area")
    }

    fn id() -> AreaId {
        AreaId::from_uuid(Uuid::from_u128(1))
    }

    #[test]
    fn the_default_is_a_daylight_rectangle() {
        let area = AreaBrush::default().area(id(), room());
        let daylight = Ambient {
            color: Color::rgb(0xff, 0xff, 0xff),
            darkness: Darkness::new(0.0).expect("in range"),
        };
        assert_eq!(area.effect, AreaEffect::Ambient(daylight));
        assert_eq!(
            AreaBrush::default().shape.drawing_tool(),
            EditorTool::Rectangle
        );
    }

    #[test]
    fn magic_darkness_keeps_the_ambient_for_the_way_back() {
        let mut brush = AreaBrush::default();
        brush.tint.ambient.darkness = Darkness::new(0.5).expect("in range");
        brush.tint.kind = AreaEffectKind::MagicDarkness;
        assert_eq!(brush.area(id(), room()).effect, AreaEffect::MagicDarkness);
        brush.tint.kind = AreaEffectKind::Ambient;
        assert_eq!(brush.tint.effect(), AreaEffect::Ambient(brush.tint.ambient));
    }

    #[test]
    fn a_light_area_goes_to_the_document_and_back() {
        let mut tint = AreaTint {
            kind: AreaEffectKind::Light,
            ..AreaTint::default()
        };
        tint.glow.color = Color::rgb(1, 2, 3);
        assert_eq!(tint.effect(), AreaEffect::Light(tint.glow));
        assert_eq!(AreaTint::from(tint.effect()), tint);
    }

    #[test]
    fn each_shape_is_drawn_by_its_shape_tool() {
        let tools: Vec<EditorTool> = AreaShape::ALL
            .into_iter()
            .map(AreaShape::drawing_tool)
            .collect();
        assert!(tools.iter().all(|tool| tool.is_shape()), "{tools:?}");
        assert_eq!(
            tools,
            [
                EditorTool::Rectangle,
                EditorTool::Ellipse,
                EditorTool::Polygon
            ]
        );
    }
}
