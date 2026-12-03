//! Arrastar um mapa ou uma pasta até uma pasta da grade ou do painel. O estado
//! (o que vai arrastado e a pasta sob o cursor) é local da tela; a regra de
//! destino é o `can_drop` do estado (a mesma do "Mover para…").

use daidalos_api::library::FolderId;
use dioxus::prelude::*;

use super::item_menu::LibraryActions;
use super::move_dialog::MoveRequest;
use crate::state::{LibraryItem, LibraryView, can_drop};

/// A pasta sob o cursor; `DropSpot(None)` é a raiz.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DropSpot(Option<FolderId>);

/// O arraste em curso: o item e a pasta sob o cursor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct DragState {
    dragged: Option<LibraryItem>,
    over: Option<DropSpot>,
}

impl DragState {
    /// Se soltar sobre `target` moveria o item: sem arraste, nunca.
    pub(super) fn accepts(&self, view: &LibraryView, target: Option<&FolderId>) -> bool {
        self.dragged
            .as_ref()
            .is_some_and(|dragged| can_drop(view, dragged, target))
    }

    /// A pasta tracejada (`--drop`): a que está sob o cursor e aceita o item.
    pub(super) fn is_over(&self, target: Option<&FolderId>) -> bool {
        self.over
            .as_ref()
            .is_some_and(|spot| spot.0.as_ref() == target)
    }

    pub(super) fn is_dragging(&self, item: &LibraryItem) -> bool {
        self.dragged.as_ref() == Some(item)
    }
}

/// A pasta como alvo de soltar: aceita ou não, e se está tracejada agora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DropZone {
    pub(super) accepts: bool,
    pub(super) highlighted: bool,
}

impl DropZone {
    pub(super) fn of(drag: &DragState, view: &LibraryView, target: Option<&FolderId>) -> Self {
        let accepts = drag.accepts(view, target);
        Self {
            accepts,
            highlighted: accepts && drag.is_over(target),
        }
    }
}

impl LibraryActions {
    /// Começa a arrastar (`dragstart` no cartão ou na linha da pasta).
    pub(super) fn drag_start(mut self, item: LibraryItem) {
        self.drag.set(DragState {
            dragged: Some(item),
            over: None,
        });
    }

    /// O cursor está sobre uma pasta que aceita o item (`dragover`).
    pub(super) fn drag_over(mut self, target: Option<FolderId>) {
        let spot = DropSpot(target);
        if self.drag.read().over.as_ref() != Some(&spot) {
            self.drag.write().over = Some(spot);
        }
    }

    /// O cursor saiu da pasta (`dragleave`).
    pub(super) fn drag_leave(mut self, target: Option<&FolderId>) {
        if self.drag.read().is_over(target) {
            self.drag.write().over = None;
        }
    }

    /// Soltou sobre uma pasta que aceita: pede o mover e encerra o arraste.
    pub(super) fn drop_on(mut self, target: Option<FolderId>) {
        let dragged = self.drag.write().dragged.take();
        self.drag.set(DragState::default());
        if let Some(item) = dragged {
            self.on.move_item.call(MoveRequest { item, to: target });
        }
    }

    /// O arraste acabou sem soltar em lugar válido (`dragend`).
    pub(super) fn drag_end(mut self) {
        if *self.drag.peek() != DragState::default() {
            self.drag.set(DragState::default());
        }
    }
}

/// O `class` de um alvo de soltar: `<base> <base>--drop` quando tracejado.
pub(super) fn drop_class(base: &str, zone: DropZone, dragging: bool) -> String {
    let mut class = base.to_owned();
    for (on, modifier) in [(zone.highlighted, "--drop"), (dragging, "--dragging")] {
        if on {
            class.push(' ');
            class.push_str(base);
            class.push_str(modifier);
        }
    }
    class
}

#[cfg(test)]
mod tests {
    use daidalos_api::library::MapId;

    use super::*;
    use crate::routes::library::fixtures::dom_events::{drag, mount, rerender};
    use crate::routes::library::fixtures::{EventLog, ravenloft_view, screen_dom};

    fn crypt() -> LibraryItem {
        LibraryItem::Map(MapId::new("Cripta do Rei Afogado — térreo"))
    }

    #[test]
    fn a_zone_only_highlights_where_the_item_can_go() {
        let view = ravenloft_view();
        let current = FolderId::new("ravenloft");
        let castle = FolderId::new("castelo");
        let mut state = DragState {
            dragged: Some(crypt()),
            over: Some(DropSpot(Some(current.clone()))),
        };
        assert_eq!(
            DropZone::of(&state, &view, Some(&current)),
            DropZone {
                accepts: false,
                highlighted: false
            }
        );
        state.over = Some(DropSpot(Some(castle.clone())));
        assert_eq!(
            DropZone::of(&state, &view, Some(&castle)),
            DropZone {
                accepts: true,
                highlighted: true
            }
        );
        assert!(!DropZone::of(&DragState::default(), &view, Some(&castle)).accepts);
    }

    #[test]
    fn dragging_a_map_marks_only_valid_folders_and_drop_moves_it() {
        let log = EventLog::default();
        let mut dom = screen_dom(ravenloft_view(), &log);
        let listeners = mount(&mut dom);
        let crypt_tile = listeners.with_attr("id", "library-map-Cripta do Rei Afogado — térreo");
        drag(&dom, "dragstart", crypt_tile);
        // Árvore em pré-ordem: Biblioteca, Campanha de Ravenloft (a atual), Castelo…
        let current = listeners.with_attr("id", "library-tree-item-1");
        let castle = listeners.with_attr("id", "library-tree-item-2");
        drag(&dom, "dragover", current);
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(!html.contains("side-item--drop"), "{html}");
        assert!(html.contains("map-tile map-tile--dragging"), "{html}");
        drag(&dom, "dragover", castle);
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert_eq!(html.matches("side-item--drop").count(), 1, "{html}");
        drag(&dom, "drop", castle);
        rerender(&mut dom);
        assert_eq!(
            log.entries(),
            vec![format!(
                "move {:?}",
                MoveRequest {
                    item: crypt(),
                    to: Some(FolderId::new("castelo"))
                }
            )]
        );
        assert!(!dioxus_ssr::render(&dom).contains("--dragging"));
    }

    #[test]
    fn the_class_adds_drop_and_dragging() {
        let on = DropZone {
            accepts: true,
            highlighted: true,
        };
        let off = DropZone {
            accepts: false,
            highlighted: false,
        };
        assert_eq!(
            drop_class("folder-row", on, false),
            "folder-row folder-row--drop"
        );
        assert_eq!(
            drop_class("map-tile", off, true),
            "map-tile map-tile--dragging"
        );
        assert_eq!(drop_class("side-item", off, false), "side-item");
    }
}
