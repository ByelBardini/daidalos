use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::map_document::MapDocument;
use crate::geometry::{CellCoord, WorldError, WorldPoint, WorldRect};

/// Colunas e linhas que uma área de exportação aceita.
const SIDE: std::ops::RangeInclusive<u16> = 1..=1000;

/// A parte do mapa que sai na imagem, presa a células: o canto de cima à
/// esquerda e o tamanho, com 1..=1000 colunas e linhas.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::ExportArea;
/// use daidalos_core::geometry::CellCoord;
///
/// let area = ExportArea::new(CellCoord::new(-1, 2), 24, 18)?;
/// assert_eq!((area.columns(), area.rows()), (24, 18));
/// # Ok::<(), daidalos_core::document::ExportAreaError>(())
/// ```
///
/// No JSON é `{"origin":[-1,2],"columns":24,"rows":18}`; tamanho fora da faixa
/// falha ao ler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawExportArea")]
pub struct ExportArea {
    origin: CellCoord,
    columns: u16,
    rows: u16,
}

/// Área de exportação recusada, citando o que veio.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{ExportArea, ExportAreaError};
/// use daidalos_core::geometry::CellCoord;
///
/// let refused = ExportArea::new(CellCoord::new(0, 0), 0, 18);
/// assert_eq!(refused, Err(ExportAreaError::SizeOutOfRange { columns: 0, rows: 18 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum ExportAreaError {
    /// Colunas ou linhas fora de 1..=1000.
    #[error("export area must have 1..=1000 columns and rows, got {columns} × {rows}")]
    SizeOutOfRange {
        /// Colunas pedidas.
        columns: u32,
        /// Linhas pedidas.
        rows: u32,
    },
    /// A caixa a cobrir passa do alcance das células.
    #[error(transparent)]
    OutOfCellRange(#[from] WorldError),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawExportArea {
    origin: CellCoord,
    columns: u32,
    rows: u32,
}

impl TryFrom<RawExportArea> for ExportArea {
    type Error = ExportAreaError;

    fn try_from(raw: RawExportArea) -> Result<Self, Self::Error> {
        Self::new(raw.origin, raw.columns, raw.rows)
    }
}

impl ExportArea {
    /// Aceita 1..=1000 colunas e linhas.
    ///
    /// # Errors
    ///
    /// [`ExportAreaError::SizeOutOfRange`] citando as colunas e as linhas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ExportArea;
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// assert!(ExportArea::new(CellCoord::new(0, 0), 1000, 1).is_ok());
    /// assert!(ExportArea::new(CellCoord::new(0, 0), 1001, 1).is_err());
    /// ```
    pub fn new(origin: CellCoord, columns: u32, rows: u32) -> Result<Self, ExportAreaError> {
        let side = |cells| u16::try_from(cells).ok().filter(|side| SIDE.contains(side));
        let (Some(wide), Some(tall)) = (side(columns), side(rows)) else {
            return Err(ExportAreaError::SizeOutOfRange { columns, rows });
        };
        Ok(Self {
            origin,
            columns: wide,
            rows: tall,
        })
    }

    /// A menor área de células inteiras que contém a caixa; caixa sem largura
    /// ou altura ocupa 1 coluna ou linha.
    ///
    /// # Errors
    ///
    /// [`ExportAreaError`] quando a caixa pede mais de 1000 colunas ou linhas,
    /// ou passa do alcance das células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ExportArea;
    /// use daidalos_core::geometry::{CellCoord, WorldPoint, WorldRect};
    ///
    /// let drawn = WorldRect::from_corners(WorldPoint::new(0.3, -0.5)?, WorldPoint::new(4.0, 2.1)?);
    /// let area = ExportArea::covering(drawn)?;
    /// assert_eq!(area, ExportArea::new(CellCoord::new(0, -1), 4, 4)?);
    /// # Ok::<(), daidalos_core::document::ExportAreaError>(())
    /// ```
    pub fn covering(rect: WorldRect) -> Result<Self, ExportAreaError> {
        let origin = CellCoord::containing(rect.min())?;
        // O teto de x é o piso de -x, com o sinal trocado.
        let mirrored = WorldPoint::new(-rect.max().x(), -rect.max().y())?;
        let end = CellCoord::containing(mirrored)?;
        let span = |from: i32, mirrored_end: i32| {
            let cells = (-i64::from(mirrored_end) - i64::from(from)).max(1);
            u32::try_from(cells).unwrap_or(u32::MAX)
        };
        let columns = span(origin.x(), end.x());
        Self::new(origin, columns, span(origin.y(), end.y()))
    }

    /// A célula do canto de cima à esquerda.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ExportArea;
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// let area = ExportArea::new(CellCoord::new(-1, 2), 3, 4)?;
    /// assert_eq!(area.origin(), CellCoord::new(-1, 2));
    /// # Ok::<(), daidalos_core::document::ExportAreaError>(())
    /// ```
    #[must_use]
    pub const fn origin(self) -> CellCoord {
        self.origin
    }

    /// Largura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ExportArea;
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// assert_eq!(ExportArea::new(CellCoord::new(0, 0), 3, 4)?.columns(), 3);
    /// # Ok::<(), daidalos_core::document::ExportAreaError>(())
    /// ```
    #[must_use]
    pub fn columns(self) -> u32 {
        u32::from(self.columns)
    }

    /// Altura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ExportArea;
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// assert_eq!(ExportArea::new(CellCoord::new(0, 0), 3, 4)?.rows(), 4);
    /// # Ok::<(), daidalos_core::document::ExportAreaError>(())
    /// ```
    #[must_use]
    pub fn rows(self) -> u32 {
        u32::from(self.rows)
    }

    /// O retângulo que a área ocupa no mundo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ExportArea;
    /// use daidalos_core::geometry::{CellCoord, WorldPoint};
    ///
    /// let rect = ExportArea::new(CellCoord::new(-1, 2), 24, 18)?.bounds();
    /// assert_eq!(rect.max(), WorldPoint::new(23.0, 20.0)?);
    /// # Ok::<(), daidalos_core::document::ExportAreaError>(())
    /// ```
    #[must_use]
    pub fn bounds(self) -> WorldRect {
        let corner = CellCoord::new(
            self.origin.x().saturating_add(i32::from(self.columns)),
            self.origin.y().saturating_add(i32::from(self.rows)),
        );
        WorldRect::from_corners(self.origin.bounds().min(), corner.bounds().min())
    }
}

impl MapDocument {
    /// A área de exportação marcada no mapa, se há.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.export_area(), None);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub const fn export_area(&self) -> Option<ExportArea> {
        self.export_area
    }

    /// Mutação só para o comando do core.
    pub(crate) const fn set_export_area(&mut self, area: Option<ExportArea>) {
        self.export_area = area;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{DocumentName, SchemaVersion};

    fn area(x: i32, y: i32, columns: u32, rows: u32) -> ExportArea {
        ExportArea::new(CellCoord::new(x, y), columns, rows).unwrap()
    }

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn rect(min: (f32, f32), max: (f32, f32)) -> WorldRect {
        WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1))
    }

    fn map_json(marked: Option<ExportArea>) -> String {
        let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
        map.set_export_area(marked);
        serde_json::to_string(&map).unwrap()
    }

    #[test]
    fn bounds_of_24_by_18_at_minus_1_2_end_at_23_20() {
        let bounds = area(-1, 2, 24, 18).bounds();
        assert_eq!(bounds, rect((-1.0, 2.0), (23.0, 20.0)));
    }

    #[test]
    fn covering_grows_the_box_out_to_whole_cells() {
        let covered = ExportArea::covering(rect((0.3, -0.5), (4.0, 2.1))).unwrap();
        assert_eq!(covered, area(0, -1, 4, 4));
    }

    #[test]
    fn covering_a_box_without_width_or_height_takes_one_cell() {
        let covered = ExportArea::covering(rect((2.0, 3.0), (2.0, 3.0))).unwrap();
        assert_eq!(covered, area(2, 3, 1, 1));
    }

    #[test]
    fn covering_a_box_wider_than_1000_cells_is_refused_citing_the_cells() {
        let refused = ExportArea::covering(rect((-0.5, 0.0), (1000.0, 2.0)));
        let expected = ExportAreaError::SizeOutOfRange {
            columns: 1001,
            rows: 2,
        };
        assert_eq!(refused, Err(expected));
    }

    #[test]
    fn covering_a_box_outside_the_cell_range_is_refused() {
        let refused = ExportArea::covering(rect((0.0, 0.0), (1.0e12, 1.0)));
        assert!(matches!(refused, Err(ExportAreaError::OutOfCellRange(_))));
    }

    #[test]
    fn sides_of_1_and_1000_cells_are_accepted() {
        let widest = area(0, 0, 1000, 1);
        assert_eq!((widest.columns(), widest.rows()), (1000, 1));
    }

    #[test]
    fn side_of_0_or_1001_cells_is_refused_citing_both() {
        for (columns, rows) in [(0, 18), (1001, 18), (24, 0), (24, 1001), (70_000, 1)] {
            let refused = ExportArea::new(CellCoord::new(0, 0), columns, rows).unwrap_err();
            let expected =
                format!("export area must have 1..=1000 columns and rows, got {columns} × {rows}");
            assert_eq!(refused.to_string(), expected);
        }
    }

    #[test]
    fn marked_area_is_written_in_the_document_and_read_back() {
        let json = map_json(Some(area(-1, 2, 24, 18)));
        let written = r#""export_area":{"origin":[-1,2],"columns":24,"rows":18}"#;
        assert!(json.contains(written), "{json}");
        let read: MapDocument = serde_json::from_str(&json).unwrap();
        assert_eq!(read.export_area(), Some(area(-1, 2, 24, 18)));
    }

    #[test]
    fn document_without_area_writes_null() {
        let json = map_json(None);
        assert!(json.contains(r#""export_area":null"#), "{json}");
    }

    #[test]
    fn invalid_area_in_json_is_refused() {
        let json = map_json(Some(area(0, 0, 24, 18)));
        for broken in [r#""columns":0"#, r#""columns":24,"depth":1"#] {
            let json = json.replace(r#""columns":24"#, broken);
            assert!(
                serde_json::from_str::<MapDocument>(&json).is_err(),
                "{json}"
            );
        }
    }

    #[test]
    fn schema_8_opens_without_area_and_is_written_as_schema_11() {
        let old = map_json(None)
            .replace(r#""export_area":null,"#, "")
            .replace(r#""schema_version":11"#, r#""schema_version":8"#);
        assert!(old.starts_with(r#"{"schema_version":8,"#), "{old}");
        let migrated: MapDocument = serde_json::from_str(&old).unwrap();
        assert_eq!(migrated.export_area(), None);
        assert_eq!(migrated.schema_version(), SchemaVersion::CURRENT);
        let written = serde_json::to_string(&migrated).unwrap();
        assert!(written.starts_with(r#"{"schema_version":11,"#), "{written}");
    }

    #[test]
    fn schema_12_is_refused_citing_it() {
        let future = map_json(None).replace(r#""schema_version":11"#, r#""schema_version":12"#);
        let refused = serde_json::from_str::<MapDocument>(&future).unwrap_err();
        assert!(
            refused.to_string().contains("must be <= 11, got 12"),
            "{refused}"
        );
    }
}
