//! A pintura ainda em andamento (traço, célula ou borracha), sobreposta aos
//! itens do documento só no desenho: o documento só muda quando o gesto
//! termina.

use daidalos_core::document::{AreaFill, Layer, LayerId, MapDocument, ShapeId};

/// O que o gesto em curso mudaria numa camada de Chão: `shapes` com id que já
/// existe substitui no lugar, id novo entra no topo; os de `removed` somem.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::viewport::PendingPaint;
/// use daidalos_core::document::LayerId;
///
/// let pending = PendingPaint { layer: LayerId::FIRST, shapes: vec![], removed: vec![] };
/// assert!(pending.shapes.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PendingPaint {
    /// A camada pintada.
    pub layer: LayerId,
    /// Os itens novos ou refeitos.
    pub shapes: Vec<AreaFill>,
    /// Os itens que o gesto apaga inteiros.
    pub removed: Vec<ShapeId>,
}

/// O documento e a pintura em andamento por cima dele.
#[derive(Debug, Clone, Copy)]
pub(super) struct FloorSource<'a> {
    pub(super) document: &'a MapDocument,
    pub(super) pending: Option<&'a PendingPaint>,
}

/// Os itens de `layer` como o gesto os deixaria, na ordem de desenho.
pub(super) fn floor_items<'a>(
    layer: &'a Layer,
    pending: Option<&'a PendingPaint>,
) -> Vec<&'a AreaFill> {
    let items = layer.shapes();
    let Some(pending) = pending.filter(|pending| pending.layer == layer.id()) else {
        return items.iter().collect();
    };
    let replaced = items.iter().map(|old| pending.replacement(old));
    let added = pending
        .shapes
        .iter()
        .filter(|new| items.iter().all(|old| old.id() != new.id()));
    replaced
        .chain(added)
        .filter(|item| !pending.removed.contains(&item.id()))
        .collect()
}

impl PendingPaint {
    /// O item refeito pelo gesto, ou o próprio `old`.
    fn replacement<'a>(&'a self, old: &'a AreaFill) -> &'a AreaFill {
        let new = self.shapes.iter().find(|new| new.id() == old.id());
        new.unwrap_or(old)
    }
}

#[cfg(test)]
mod tests;
