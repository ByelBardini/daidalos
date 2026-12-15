//! A cópia do documento em que só as camadas escolhidas existem para a luz.

use crate::document::{LayerId, MapDocument};

/// `document` com visíveis exatamente as camadas de `layers`: o que a cena de
/// luz lê (sombra, luz e área de camada desmarcada somem juntas).
pub(super) fn only_chosen(document: &MapDocument, layers: &[LayerId]) -> MapDocument {
    let mut chosen = document.clone();
    for layer in chosen.layers_mut() {
        let listed = layers.contains(&layer.id());
        layer.set_visible(listed);
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{DocumentName, Layer};

    #[test]
    fn only_the_listed_layers_stay_visible_even_if_the_document_hid_them() {
        let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
        map.layer_mut(LayerId::SECOND).unwrap().set_visible(false);
        let lit = only_chosen(&map, &[LayerId::SECOND, LayerId::FOURTH]);
        let visible = lit.layers().iter().filter(|layer| layer.visible());
        let visible: Vec<LayerId> = visible.map(Layer::id).collect();
        assert_eq!(visible, [LayerId::SECOND, LayerId::FOURTH]);
    }
}
