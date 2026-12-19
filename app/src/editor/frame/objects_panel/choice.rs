//! O objeto escolhido no painel. Quem monta a escolha diz com que luz e com que
//! bloqueio o objeto nasce: o set pelo catálogo, o kit pelo índice, o importado
//! avulso com nada.

use daidalos_core::document::{ContentHash, LightSource, ObjectRef, ObjectSize};

use super::catalog::pack_ref;
use crate::services::{KitObject, PackObject};

/// O objeto escolhido no painel: o tamanho na escala 1 e com o que ele nasce.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ObjectChoice;
/// use daidalos_core::document::{ContentHash, ObjectSize};
///
/// let hash = ContentHash::from_hex(&"ab".repeat(32))?;
/// let choice = ObjectChoice::upload(hash, ObjectSize::new(1.0, 1.0)?);
/// assert_eq!((choice.light, choice.blocks_light), (None, false));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectChoice {
    /// A referência que o documento grava.
    pub asset: ObjectRef,
    /// Tamanho em células.
    pub size: ObjectSize,
    /// A luz com que o objeto entra no mapa.
    pub light: Option<LightSource>,
    /// Se o objeto entra no mapa fazendo sombra.
    pub blocks_light: bool,
}

impl ObjectChoice {
    /// Um objeto do set embutido, com a luz e o bloqueio do catálogo. `None`
    /// se o id do catálogo não é uma referência válida.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::ObjectChoice;
    /// use daidalos_app::services::ObjectPack;
    ///
    /// let torch = ObjectPack::find("tocha").and_then(ObjectChoice::of_pack);
    /// assert!(torch.is_some_and(|choice| choice.light.is_some()));
    /// ```
    #[must_use]
    pub fn of_pack(object: &PackObject) -> Option<Self> {
        Some(Self {
            asset: pack_ref(object)?,
            size: object.size(),
            light: object.light(),
            blocks_light: object.blocks_light(),
        })
    }

    /// Um importado avulso: nasce sem luz e sem bloquear.
    ///
    /// # Examples
    ///
    /// Ver [`ObjectChoice`].
    #[must_use]
    pub const fn upload(hash: ContentHash, size: ObjectSize) -> Self {
        Self {
            asset: ObjectRef::Upload { hash },
            size,
            light: None,
            blocks_light: false,
        }
    }

    /// Um objeto de kit, com a luz e o bloqueio que o kit diz.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::ObjectChoice;
    /// use daidalos_app::services::KitObject;
    /// use daidalos_core::document::{ContentHash, ObjectSize};
    ///
    /// let pillar = KitObject {
    ///     hash: ContentHash::from_hex(&"ab".repeat(32))?,
    ///     name: "Pilar".to_owned(),
    ///     group: None,
    ///     size: ObjectSize::new(1.0, 1.0)?,
    ///     light: None,
    ///     blocks_light: true,
    ///     tags: vec![],
    /// };
    /// assert!(ObjectChoice::of_kit(&pillar).blocks_light);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn of_kit(object: &KitObject) -> Self {
        Self {
            light: object.light,
            blocks_light: object.blocks_light,
            ..Self::upload(object.hash.clone(), object.size)
        }
    }
}
