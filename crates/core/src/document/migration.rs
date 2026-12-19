use serde::Deserialize;
use thiserror::Error;

use super::color::Color;
use super::export_area::ExportArea;
use super::grid::GridSettings;
use super::layer::Layer;
use super::lighting::LightingSettings;
use super::map_document::{DocumentName, SchemaVersion};

/// `schema_version` que este código não sabe ler, ou documento que não tem a
/// forma da versão que declara.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::MigrationError;
///
/// assert_eq!(
///     MigrationError::FromTheFuture { found: 13 }.to_string(),
///     "map document schema_version must be <= 12, got 13",
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MigrationError {
    /// Versão mais nova que [`SchemaVersion::CURRENT`]: o arquivo veio de um
    /// app mais novo.
    #[error("map document schema_version must be <= {current}, got {found}", current = SchemaVersion::CURRENT.get())]
    FromTheFuture {
        /// A versão achada no documento.
        found: u32,
    },
    /// Versão que nunca existiu (hoje, só a 0).
    #[error("map document schema_version must be 1..={current}, got {found}", current = SchemaVersion::CURRENT.get())]
    Unknown {
        /// A versão achada no documento.
        found: u32,
    },
    /// Documento do schema 1 com `layers`: o schema 1 não tinha camadas.
    #[error("map document schema_version 1 has no layers")]
    LayersInSchema1,
    /// Documento do schema 2 em diante sem `layers`.
    #[error("map document schema_version {found} needs layers")]
    MissingLayers {
        /// A versão achada no documento.
        found: u32,
    },
}

/// O documento como está gravado, em qualquer versão conhecida: o schema 1
/// não tem `layers`, do 2 em diante têm; o 2 sempre traz o `fill` das formas, o 3
/// grava `null` na forma sem preenchimento, o 4 grava a pintura (`Paint`), o 5
/// acrescenta o tipo de camada de Paredes, o 6 o de Objetos, o 7 a iluminação, o 8
/// o traço, as células e os recortes no Chão, o 9 a área de exportação e o 10 o
/// tipo de camada de Notas, o 11 a tinta e os grupos e o 12 o desenho, a porta
/// aberta e os espelhos da abertura.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawMapDocument {
    pub(super) schema_version: u32,
    pub(super) name: DocumentName,
    pub(super) grid: GridSettings,
    pub(super) background: Color,
    #[serde(default)]
    pub(super) lighting: LightingSettings,
    #[serde(default)]
    pub(super) export_area: Option<ExportArea>,
    #[serde(default)]
    pub(super) layers: Option<Vec<Layer>>,
}

/// O documento já na forma de [`SchemaVersion::CURRENT`], antes das regras
/// que valem para o documento inteiro (ids únicos).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct UpgradedDocument {
    pub(super) name: DocumentName,
    pub(super) grid: GridSettings,
    pub(super) background: Color,
    pub(super) lighting: LightingSettings,
    pub(super) export_area: Option<ExportArea>,
    pub(super) layers: Vec<Layer>,
}

/// Aplica os passos de migração até [`SchemaVersion::CURRENT`]. 1 → 2: o mapa
/// ganha a camada inicial "Chão" ([`Layer::first_floor`]). 2 → 3: o
/// preenchimento das formas virou opcional; o `fill` que o schema 2 sempre
/// grava é lido como ligado, então a passagem não muda nenhum valor. 3 → 4:
/// `fill` e `stroke.color` (`"#rrggbb"`) viram `Paint::Solid` com a mesma cor;
/// quem faz é a leitura de `AreaFill`, que aceita as duas formas, então a
/// passagem aqui só muda a versão. 4 → 5: o único acréscimo é o tipo de camada
/// `walls`, que o schema 4 nunca grava; a passagem só aceita a versão. 5 → 6:
/// o mesmo para o tipo `objects`; mapa antigo não ganha a camada. 6 → 7:
/// entram `lighting`, o tipo de camada `lighting` e a luz e o bloqueio dos
/// objetos, todos com padrão na leitura (`serde(default)`): o mapa antigo abre
/// desligado, sem camada nova e com os objetos apagados. 7 → 8: entram as
/// geometrias `brush` e `cells` e a lista `erasures` dos itens do Chão (ausente
/// quando vazia): o documento 7 já é um 8 válido. 8 → 9: entra `export_area`, com
/// padrão na leitura: o mapa antigo abre sem área. 9 → 10: o único acréscimo é o
/// tipo de camada `notes`; mapa antigo não ganha a camada. 10 → 11:
/// entram `tint` e `group` nos objetos e `group` nas formas e paredes, ausentes
/// quando não há: o documento 10 já é um 11 válido. 11 → 12: a abertura ganha
/// `sprite`, `open`, `flip_x` e `flip_y`; a leitura de `Opening` dá o desenho
/// padrão do tipo e os `false`, então a passagem só muda a versão.
pub(super) fn upgrade(raw: RawMapDocument) -> Result<UpgradedDocument, MigrationError> {
    let layers = upgraded_layers(raw.schema_version, raw.layers)?;
    Ok(UpgradedDocument {
        name: raw.name,
        grid: raw.grid,
        background: raw.background,
        lighting: raw.lighting,
        export_area: raw.export_area,
        layers,
    })
}

fn upgraded_layers(found: u32, layers: Option<Vec<Layer>>) -> Result<Vec<Layer>, MigrationError> {
    if found == 0 {
        return Err(MigrationError::Unknown { found });
    }
    if found > SchemaVersion::CURRENT.get() {
        return Err(MigrationError::FromTheFuture { found });
    }
    match (found, layers) {
        (1, None) => Ok(vec![Layer::first_floor()]),
        (1, Some(_)) => Err(MigrationError::LayersInSchema1),
        (_, None) => Err(MigrationError::MissingLayers { found }),
        (_, Some(layers)) => Ok(layers),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{LayerId, LayerName};

    fn raw_at(schema_version: u32, layers: Option<Vec<Layer>>) -> RawMapDocument {
        RawMapDocument {
            schema_version,
            name: DocumentName::new("Taverna").unwrap(),
            grid: GridSettings::default(),
            background: Color::rgb(0, 0, 0),
            lighting: LightingSettings::default(),
            export_area: None,
            layers,
        }
    }

    fn cellar() -> Layer {
        Layer::floor(LayerId::FIRST, LayerName::new("Porão").unwrap())
    }

    #[test]
    fn schema_1_gains_the_first_floor_layer() {
        let upgraded = upgrade(raw_at(1, None)).unwrap();
        assert_eq!(upgraded.layers, [Layer::first_floor()]);
        assert_eq!(upgraded.layers[0].id(), LayerId::FIRST);
        assert_eq!(upgraded.layers[0].name().as_str(), "Chão");
    }

    #[test]
    fn schema_2_keeps_its_layers() {
        let upgraded = upgrade(raw_at(2, Some(vec![cellar()]))).unwrap();
        assert_eq!(upgraded.layers, [cellar()]);
    }

    #[test]
    fn schema_2_with_no_layers_at_all_is_valid() {
        assert_eq!(upgrade(raw_at(2, Some(Vec::new()))).unwrap().layers, []);
    }

    #[test]
    fn schema_4_keeps_its_floor_layer_and_gains_no_walls_layer() {
        let upgraded = upgrade(raw_at(4, Some(vec![Layer::first_floor()]))).unwrap();
        assert_eq!(upgraded.layers, [Layer::first_floor()]);
    }

    #[test]
    fn schema_5_keeps_its_layers_and_gains_no_objects_layer() {
        let layers = vec![Layer::first_floor(), Layer::first_walls()];
        let upgraded = upgrade(raw_at(5, Some(layers.clone()))).unwrap();
        assert_eq!(upgraded.layers, layers);
    }

    #[test]
    fn schema_1_with_layers_is_refused() {
        let refused = upgrade(raw_at(1, Some(Vec::new()))).unwrap_err();
        assert_eq!(refused, MigrationError::LayersInSchema1);
        assert_eq!(
            refused.to_string(),
            "map document schema_version 1 has no layers"
        );
    }

    #[test]
    fn schema_2_without_layers_is_refused() {
        let refused = upgrade(raw_at(2, None)).unwrap_err();
        assert_eq!(refused, MigrationError::MissingLayers { found: 2 });
        assert_eq!(
            refused.to_string(),
            "map document schema_version 2 needs layers"
        );
    }

    #[test]
    fn future_version_refuses_citing_it() {
        let refused = upgrade(raw_at(13, Some(Vec::new()))).unwrap_err();
        assert_eq!(refused, MigrationError::FromTheFuture { found: 13 });
        assert_eq!(
            refused.to_string(),
            "map document schema_version must be <= 12, got 13"
        );
    }

    #[test]
    fn version_zero_is_unknown() {
        let refused = upgrade(raw_at(0, None)).unwrap_err();
        assert_eq!(refused, MigrationError::Unknown { found: 0 });
        assert_eq!(
            refused.to_string(),
            "map document schema_version must be 1..=12, got 0"
        );
    }
}
