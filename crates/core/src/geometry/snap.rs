use super::{WorldError, WorldPoint};

/// Encaixa o ponto no múltiplo de 0,5 célula mais próximo em cada eixo: os
/// cantos, os centros e os meios das bordas das células. Empate vai para longe
/// do zero (`0.25` → `0.5`, `-0.25` → `-0.5`).
///
/// # Errors
///
/// [`WorldError::NonFinite`] quando o dobro da coordenada passa do alcance de `f32`.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{snap_to_grid, WorldPoint};
///
/// let snapped = snap_to_grid(WorldPoint::new(1.26, -0.74)?)?;
/// assert_eq!(snapped, WorldPoint::new(1.5, -0.5)?);
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
pub fn snap_to_grid(point: WorldPoint) -> Result<WorldPoint, WorldError> {
    WorldPoint::new(snap_axis(point.x()), snap_axis(point.y()))
}

/// Um eixo no múltiplo de 0,5 mais próximo: arredonda o dobro e divide.
fn snap_axis(value: f32) -> f32 {
    (value * 2.0).round() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(x: f32, y: f32) -> Result<WorldPoint, WorldError> {
        snap_to_grid(WorldPoint::new(x, y).unwrap())
    }

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    #[test]
    fn snaps_to_the_nearest_half_cell() {
        assert_eq!(snap(1.26, -0.74), Ok(point(1.5, -0.5)));
        assert_eq!(snap(0.1, 2.9), Ok(point(0.0, 3.0)));
    }

    #[test]
    fn ties_go_away_from_zero() {
        assert_eq!(snap(0.25, 0.75), Ok(point(0.5, 1.0)));
        assert_eq!(snap(-0.25, -0.75), Ok(point(-0.5, -1.0)));
    }

    #[test]
    fn points_already_on_the_grid_stay() {
        assert_eq!(snap(3.0, 3.0), Ok(point(3.0, 3.0)));
        assert_eq!(snap(-1.5, 0.5), Ok(point(-1.5, 0.5)));
    }

    #[test]
    fn refuses_when_doubling_overflows() {
        assert!(matches!(
            snap(f32::MAX, 0.0),
            Err(WorldError::NonFinite { .. })
        ));
    }
}
