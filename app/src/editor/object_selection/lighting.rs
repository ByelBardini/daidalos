//! "Emite luz" e "Bloqueia luz" sobre os objetos selecionados: o que a barra
//! mostra e o comando de cada controle. Um controle vale para a seleção inteira.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, LightSource, PlacedObject};

use super::ObjectLayerSelection;
use crate::editor::light_selection::{LightEdit, LightMix};

/// O que a barra da seleção mostra sobre a luz dos objetos.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::ObjectLighting;
///
/// assert_eq!(ObjectLighting::of(&[]).emits, Some(false));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectLighting {
    /// Todos acesos ou todos apagados; `None` quando há dos dois.
    pub emits: Option<bool>,
    /// A luz do primeiro aceso, que os controles mostram.
    pub source: LightSource,
    /// O que difere entre as luzes dos acesos.
    pub mixed: LightMix,
    /// Todos bloqueiam ou nenhum; `None` quando há dos dois.
    pub blocks: Option<bool>,
}

impl ObjectLighting {
    /// Resume `objects`; sem objeto, tudo desligado.
    #[must_use]
    pub fn of(objects: &[PlacedObject]) -> Self {
        let sources = || objects.iter().filter_map(|object| object.light);
        Self {
            emits: shared(objects.iter().map(|object| object.light.is_some())),
            source: sources().next().unwrap_or(LightSource::DEFAULT),
            mixed: LightMix::of_sources(sources()),
            blocks: shared(objects.iter().map(|object| object.blocks_light)),
        }
    }
}

/// O valor comum a todos; sem nenhum, `false`.
fn shared(mut values: impl Iterator<Item = bool>) -> Option<bool> {
    let first = values.next().unwrap_or(false);
    values.all(|value| value == first).then_some(first)
}

/// Um controle de luz da barra da seleção de objetos.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::{ObjectLayerSelection, ObjectLightEdit};
/// use daidalos_core::document::LayerId;
///
/// let empty = ObjectLayerSelection { objects: &[], selected: &[] };
/// assert_eq!(ObjectLightEdit::Blocks(true).command(LayerId::FIRST, empty), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ObjectLightEdit {
    /// Liga (com a luz padrão da ferramenta, igual em todos) ou apaga.
    Emits(bool),
    /// Muda um valor da luz dos acesos.
    Light(LightEdit),
    /// Liga ou desliga o bloqueio.
    Blocks(bool),
}

impl ObjectLightEdit {
    fn apply(self, object: &PlacedObject) -> PlacedObject {
        let mut next = object.clone();
        match self {
            Self::Emits(on) => next.light = on.then_some(LightSource::DEFAULT),
            Self::Light(edit) => next.light = next.light.map(|source| edit.apply(source)),
            Self::Blocks(on) => next.blocks_light = on,
        }
        next
    }

    /// Um `ReplaceObjects` com os selecionados de `layer_id` que mudam; nenhum
    /// muda → `None` (sem passo de undo).
    #[must_use]
    pub fn command(
        self,
        layer_id: LayerId,
        layer: ObjectLayerSelection<'_>,
    ) -> Option<EditCommand> {
        let objects: Vec<PlacedObject> = layer
            .chosen()
            .filter_map(|object| {
                let next = self.apply(object);
                (next != *object).then_some(next)
            })
            .collect();
        (!objects.is_empty()).then_some(EditCommand::ReplaceObjects {
            layer: layer_id,
            objects,
        })
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::{
        LightRadius, ObjectAssetId, ObjectId, ObjectRef, ObjectScale, ObjectSize, Rotation,
    };
    use daidalos_core::geometry::WorldPoint;
    use uuid::Uuid;

    use super::*;

    fn barrel(n: u128, light: Option<LightSource>, blocks_light: bool) -> PlacedObject {
        PlacedObject {
            id: ObjectId::from_uuid(Uuid::from_u128(n)),
            asset: ObjectRef::Builtin {
                id: ObjectAssetId::new("barril").expect("valid id"),
            },
            position: WorldPoint::new(0.0, 0.0).expect("finite"),
            size: ObjectSize::new(1.0, 1.0).expect("valid size"),
            rotation: Rotation::default(),
            scale: ObjectScale::DEFAULT,
            flip_x: false,
            flip_y: false,
            light,
            blocks_light,
            tint: None,
            group: None,
        }
    }

    fn wide() -> LightSource {
        LightSource {
            radius: LightRadius::new(8.0).expect("in range"),
            ..LightSource::DEFAULT
        }
    }

    /// Os que o comando troca quando todos de `objects` estão selecionados.
    fn replaced(edit: ObjectLightEdit, objects: &[PlacedObject]) -> Vec<PlacedObject> {
        let selected: Vec<ObjectId> = objects.iter().map(|object| object.id).collect();
        let layer = ObjectLayerSelection {
            objects,
            selected: &selected,
        };
        match edit.command(LayerId::FIRST, layer) {
            Some(EditCommand::ReplaceObjects { objects, .. }) => objects,
            other => {
                assert_eq!(other, None, "only ReplaceObjects or nothing");
                Vec::new()
            }
        }
    }

    #[test]
    fn turning_on_gives_all_the_default_light_and_off_removes_it() {
        let mixed = [barrel(1, Some(wide()), false), barrel(2, None, false)];
        let on = replaced(ObjectLightEdit::Emits(true), &mixed);
        assert_eq!(on.len(), 2);
        assert!(
            on.iter()
                .all(|object| object.light == Some(LightSource::DEFAULT))
        );
        let off = replaced(ObjectLightEdit::Emits(false), &mixed);
        assert_eq!(off, [barrel(1, None, false)]);
    }

    #[test]
    fn a_light_value_skips_the_unlit_and_blocking_skips_who_already_blocks() {
        let radius = LightRadius::new(8.0).expect("in range");
        let mixed = [
            barrel(1, Some(LightSource::DEFAULT), true),
            barrel(2, None, false),
        ];
        let edit = ObjectLightEdit::Light(LightEdit::Radius(radius));
        assert_eq!(replaced(edit, &mixed), [barrel(1, Some(wide()), true)]);
        let blocked = replaced(ObjectLightEdit::Blocks(true), &mixed);
        assert_eq!(blocked, [barrel(2, None, true)]);
    }

    #[test]
    fn nothing_to_change_is_no_command() {
        let dark = [barrel(1, None, false)];
        assert_eq!(replaced(ObjectLightEdit::Emits(false), &dark), []);
        assert_eq!(replaced(ObjectLightEdit::Blocks(false), &dark), []);
    }

    #[test]
    fn the_summary_says_when_the_selection_is_mixed() {
        let mixed = [barrel(1, None, true), barrel(2, Some(wide()), false)];
        let shown = ObjectLighting::of(&mixed);
        assert_eq!((shown.emits, shown.blocks), (None, None));
        assert_eq!(shown.source, wide());

        let lit = [
            barrel(1, Some(wide()), true),
            barrel(2, Some(LightSource::DEFAULT), true),
        ];
        let shown = ObjectLighting::of(&lit);
        assert_eq!((shown.emits, shown.blocks), (Some(true), Some(true)));
        assert!(shown.mixed.radius);
        assert!(!shown.mixed.color);
    }
}
