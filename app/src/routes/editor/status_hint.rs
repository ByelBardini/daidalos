//! A dica do rodapé: o salvamento parado, o motivo da camada recusar edição ou
//! a dica da seleção.

use crate::editor::map_editing::{LayerBlock, LayerKind};
use crate::i18n::{MessageArg, Translator};

/// O texto do rodapé quando a camada ativa recusa desenho e seleção.
pub(super) fn blocked_hint(translator: &Translator, block: &LayerBlock) -> String {
    let (key, name) = match block {
        LayerBlock::NoLayer => return translator.tr("editor-layer-blocked-none"),
        LayerBlock::WrongKind {
            name,
            needs: LayerKind::Walls,
        } => ("editor-layer-blocked-walls-only", name),
        LayerBlock::WrongKind {
            name,
            needs: LayerKind::Floor,
        } => ("editor-layer-blocked-floor-only", name),
        LayerBlock::WrongKind {
            name,
            needs: LayerKind::Objects,
        } => ("editor-layer-blocked-objects-only", name),
        LayerBlock::WrongKind {
            name,
            needs: LayerKind::Lighting,
        } => ("editor-layer-blocked-lighting-only", name),
        LayerBlock::WrongKind {
            name,
            needs: LayerKind::Notes,
        } => ("editor-layer-blocked-notes-only", name),
        LayerBlock::Locked { name } => ("editor-layer-blocked-locked", name),
        LayerBlock::Hidden { name } => ("editor-layer-blocked-hidden", name),
    };
    translator.tr_with(key, &[("name", MessageArg::from(name.as_str()))])
}

/// O texto do rodapé: a edição parada pelo salvamento; o motivo da camada
/// recusar edição; sem eles, com seleção, como mexer nela; senão, a dica da
/// ferramenta (`None`).
pub(super) fn status_hint(
    translator: &Translator,
    stopped: bool,
    block: Option<&LayerBlock>,
    selection_hint: Option<&str>,
) -> Option<String> {
    if stopped {
        return Some(translator.tr("editor-save-stopped-hint"));
    }
    if let Some(block) = block {
        return Some(blocked_hint(translator, block));
    }
    selection_hint.map(|key| translator.tr(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stopped_save_wins_over_the_layer_and_the_selection() {
        let translator = Translator::pt_br().expect("the embedded pt-BR files load");
        let block = Some(&LayerBlock::NoLayer);
        let hint = |stopped, block, selection| status_hint(&translator, stopped, block, selection);
        assert_eq!(
            hint(true, block, None),
            Some(translator.tr("editor-save-stopped-hint"))
        );
        assert_eq!(
            hint(false, block, Some("editor-grid")),
            Some(translator.tr("editor-layer-blocked-none"))
        );
        assert_eq!(
            hint(false, None, Some("editor-grid")),
            Some("grid".to_owned())
        );
        assert_eq!(hint(false, None, None), None);
    }
}
