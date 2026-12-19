use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Gera um id do documento: newtype de `Uuid` com serde transparente (texto
/// `"xxxxxxxx-…"`). O core só carrega o id; quem o sorteia (v7) é o app.
macro_rules! document_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Embrulha um `Uuid` já sorteado.
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("use daidalos_core::document::", stringify!($name), ";")]
            /// use uuid::Uuid;
            ///
            #[doc = concat!("let id = ", stringify!($name), "::from_uuid(Uuid::from_u128(7));")]
            /// assert_eq!(id.as_uuid(), Uuid::from_u128(7));
            /// ```
            #[must_use]
            pub const fn from_uuid(uuid: Uuid) -> Self {
                Self(uuid)
            }

            /// O `Uuid` de dentro.
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("use daidalos_core::document::", stringify!($name), ";")]
            /// use uuid::Uuid;
            ///
            #[doc = concat!("assert_eq!(", stringify!($name), "::from_uuid(Uuid::nil()).as_uuid(), Uuid::nil());")]
            /// ```
            #[must_use]
            pub const fn as_uuid(self) -> Uuid {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, formatter)
            }
        }
    };
}

document_id! {
    /// Id de uma camada, único dentro do documento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LayerId;
    ///
    /// assert_eq!(LayerId::FIRST.to_string(), "00000000-0000-7000-8000-000000000001");
    /// ```
    LayerId
}

document_id! {
    /// Id de um grupo de objetos, formas ou paredes. Ao contrário dos outros,
    /// repete-se de propósito: os membros de um grupo levam o mesmo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::GroupId;
    /// use uuid::Uuid;
    ///
    /// let group = GroupId::from_uuid(Uuid::from_u128(1));
    /// assert_eq!(group, GroupId::from_uuid(Uuid::from_u128(1)));
    /// ```
    GroupId
}

document_id! {
    /// Id de uma forma, único dentro do documento (não só na camada).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ShapeId;
    /// use uuid::Uuid;
    ///
    /// let id = ShapeId::from_uuid(Uuid::from_u128(1));
    /// assert_eq!(id.to_string(), "00000000-0000-0000-0000-000000000001");
    /// ```
    ShapeId
}

document_id! {
    /// Id de uma parede, único dentro do documento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::WallId;
    /// use uuid::Uuid;
    ///
    /// let id = WallId::from_uuid(Uuid::from_u128(1));
    /// assert_eq!(id.to_string(), "00000000-0000-0000-0000-000000000001");
    /// ```
    WallId
}

document_id! {
    /// Id de uma porta ou janela, único dentro da parede que a guarda.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::OpeningId;
    /// use uuid::Uuid;
    ///
    /// let id = OpeningId::from_uuid(Uuid::from_u128(2));
    /// assert_eq!(id.as_uuid(), Uuid::from_u128(2));
    /// ```
    OpeningId
}

document_id! {
    /// Id de um objeto colocado, único dentro do documento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ObjectId;
    /// use uuid::Uuid;
    ///
    /// let id = ObjectId::from_uuid(Uuid::from_u128(3));
    /// assert_eq!(id.as_uuid(), Uuid::from_u128(3));
    /// ```
    ObjectId
}

document_id! {
    /// Id de um ponto de luz, único dentro do documento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LightId;
    /// use uuid::Uuid;
    ///
    /// let id = LightId::from_uuid(Uuid::from_u128(4));
    /// assert_eq!(id.as_uuid(), Uuid::from_u128(4));
    /// ```
    LightId
}

document_id! {
    /// Id de uma área de luz, único dentro do documento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::AreaId;
    /// use uuid::Uuid;
    ///
    /// let id = AreaId::from_uuid(Uuid::from_u128(4));
    /// assert_eq!(id.as_uuid(), Uuid::from_u128(4));
    /// ```
    AreaId
}

document_id! {
    /// Id de uma nota do mestre, único dentro do documento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::NoteId;
    /// use uuid::Uuid;
    ///
    /// let id = NoteId::from_uuid(Uuid::from_u128(5));
    /// assert_eq!(id.as_uuid(), Uuid::from_u128(5));
    /// ```
    NoteId
}

impl LayerId {
    /// A camada que todo mapa novo e todo mapa migrado do schema 1 ganha. É
    /// constante porque a migração roda dentro do `serde`, sem parâmetro, e o
    /// core não sorteia; basta ser única dentro do documento.
    pub const FIRST: Self = Self(Uuid::from_u128(0x0000_0000_0000_7000_8000_0000_0000_0001));

    /// A camada de Paredes que todo mapa novo ganha ao lado do Chão. Constante
    /// pelo mesmo motivo de [`LayerId::FIRST`]: o core não sorteia.
    pub const SECOND: Self = Self(Uuid::from_u128(0x0000_0000_0000_7000_8000_0000_0000_0002));

    /// A camada de Objetos que todo mapa novo ganha por cima das Paredes.
    /// Constante pelo mesmo motivo de [`LayerId::FIRST`].
    pub const THIRD: Self = Self(Uuid::from_u128(0x0000_0000_0000_7000_8000_0000_0000_0003));

    /// A camada de Iluminação que todo mapa novo ganha por cima dos Objetos.
    /// Constante pelo mesmo motivo de [`LayerId::FIRST`].
    pub const FOURTH: Self = Self(Uuid::from_u128(0x0000_0000_0000_7000_8000_0000_0000_0004));

    /// A camada de Notas que todo mapa novo ganha por cima da Iluminação.
    /// Constante pelo mesmo motivo de [`LayerId::FIRST`].
    pub const FIFTH: Self = Self(Uuid::from_u128(0x0000_0000_0000_7000_8000_0000_0000_0005));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_layer_id_is_the_fixed_v7_shaped_uuid() {
        assert_eq!(
            LayerId::FIRST.to_string(),
            "00000000-0000-7000-8000-000000000001"
        );
    }

    #[test]
    fn second_layer_id_is_the_fixed_v7_shaped_uuid() {
        assert_eq!(
            LayerId::SECOND.to_string(),
            "00000000-0000-7000-8000-000000000002"
        );
    }

    #[test]
    fn third_layer_id_is_the_fixed_v7_shaped_uuid() {
        assert_eq!(
            LayerId::THIRD.to_string(),
            "00000000-0000-7000-8000-000000000003"
        );
    }

    #[test]
    fn fourth_layer_id_is_the_fixed_v7_shaped_uuid() {
        assert_eq!(
            LayerId::FOURTH.to_string(),
            "00000000-0000-7000-8000-000000000004"
        );
    }

    #[test]
    fn fifth_layer_id_is_the_fixed_v7_shaped_uuid() {
        assert_eq!(
            LayerId::FIFTH.to_string(),
            "00000000-0000-7000-8000-000000000005"
        );
    }

    #[test]
    fn id_serializes_as_text_and_reads_back() {
        let id = ShapeId::from_uuid(Uuid::from_u128(42));
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, r#""00000000-0000-0000-0000-00000000002a""#);
        assert_eq!(serde_json::from_str::<ShapeId>(&json).unwrap(), id);
    }

    #[test]
    fn id_that_is_not_a_uuid_is_refused() {
        assert!(serde_json::from_str::<LayerId>(r#""camada-1""#).is_err());
    }

    #[test]
    fn from_uuid_and_as_uuid_round_trip() {
        let uuid = Uuid::from_u128(9);
        assert_eq!(LayerId::from_uuid(uuid).as_uuid(), uuid);
    }
}
