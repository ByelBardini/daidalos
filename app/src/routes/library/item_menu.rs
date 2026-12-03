//! As ações de um item da biblioteca: o menu (aberto pelo "…", pelo botão
//! direito ou por Shift+F10), os atalhos com o item focado e o que cada ação
//! abre (renomear no lugar, um diálogo) ou pede direto a quem monta a tela.

use daidalos_api::library::{FolderId, MapId, TagId};
use dioxus::html::Modifiers;
use dioxus::html::point_interaction::InteractionLocation;
use dioxus::prelude::*;

use super::LibraryEvents;
use super::drag_drop::DragState;
use super::new_item_dialog::NewItemKind;
use crate::components::{ActionMenu, ActionMenuItem};
use crate::i18n::{MessageArg, use_translator};
use crate::state::{LibraryItem, LibraryPlace};

/// Uma ação do menu de um item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ItemCommand {
    Open,
    Rename,
    Move,
    Tags,
    Duplicate,
    Trash,
}

impl ItemCommand {
    const fn label_key(self) -> &'static str {
        match self {
            Self::Open => "library-action-open",
            Self::Rename => "library-action-rename",
            Self::Move => "library-action-move",
            Self::Tags => "library-action-tags",
            Self::Duplicate => "library-action-duplicate",
            Self::Trash => "library-action-trash",
        }
    }

    /// O atalho que a linha lembra (`kbd`).
    const fn shortcut_key(self) -> Option<&'static str> {
        match self {
            Self::Open => Some("library-key-open"),
            Self::Rename => Some("library-key-rename"),
            Self::Trash => Some("library-key-trash"),
            Self::Move | Self::Tags | Self::Duplicate => None,
        }
    }
}

/// As ações do item, na ordem das telas aprovadas.
pub(super) fn item_commands(item: &LibraryItem) -> Vec<ItemCommand> {
    use ItemCommand::{Duplicate, Move, Open, Rename, Tags, Trash};
    match item {
        LibraryItem::Map(_) => vec![Open, Rename, Move, Tags, Duplicate, Trash],
        LibraryItem::Folder(_) => vec![Open, Rename, Move, Trash],
    }
}

/// O que uma tecla faz com o item focado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ItemKey {
    Command(ItemCommand),
    OpenMenu,
}

pub(super) fn item_key(key: &Key, modifiers: Modifiers) -> Option<ItemKey> {
    let shift = modifiers.contains(Modifiers::SHIFT);
    match key {
        Key::F10 if shift => Some(ItemKey::OpenMenu),
        Key::ContextMenu => Some(ItemKey::OpenMenu),
        Key::Enter => Some(ItemKey::Command(ItemCommand::Open)),
        Key::F2 => Some(ItemKey::Command(ItemCommand::Rename)),
        Key::Delete => Some(ItemKey::Command(ItemCommand::Trash)),
        _ => None,
    }
}

/// Onde o botão direito foi dado (coordenadas da janela): o menu abre ali.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MenuPoint {
    x: f64,
    y: f64,
}

impl MenuPoint {
    pub(super) fn of(event: &MouseEvent) -> Self {
        let point = event.client_coordinates();
        Self {
            x: point.x,
            y: point.y,
        }
    }

    /// A posição fixa do menu, colado ao cursor.
    fn style(self) -> String {
        format!("left: {}px; top: {}px;", self.x, self.y)
    }
}

/// O que está aberto sobre a biblioteca: um menu, um renomear no lugar ou um
/// diálogo. Um de cada vez.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum LibraryOverlay {
    #[default]
    Closed,
    Menu(LibraryItem),
    /// O botão direito no espaço vazio: criar mapa ou pasta.
    AreaMenu,
    Rename(LibraryItem),
    NewItem(NewItemKind),
    Move(LibraryItem),
    Tags(MapId),
    TrashFolder(FolderId),
    RenameTag(TagId),
    DeleteTag(TagId),
}

/// O que a ação abre na tela; `None` é pedido direto a quem monta a tela.
fn command_overlay(command: ItemCommand, item: &LibraryItem) -> Option<LibraryOverlay> {
    match (command, item) {
        (ItemCommand::Rename, _) => Some(LibraryOverlay::Rename(item.clone())),
        (ItemCommand::Move, _) => Some(LibraryOverlay::Move(item.clone())),
        (ItemCommand::Tags, LibraryItem::Map(map)) => Some(LibraryOverlay::Tags(map.clone())),
        (ItemCommand::Trash, LibraryItem::Folder(folder)) => {
            Some(LibraryOverlay::TrashFolder(folder.clone()))
        }
        _ => None,
    }
}

/// O `id` do DOM do cartão ou da linha da pasta: o foco volta para ele quando
/// o menu ou o renomear fecham.
pub(super) fn item_dom_id(item: &LibraryItem) -> String {
    match item {
        LibraryItem::Map(map) => format!("library-map-{}", map.as_str()),
        LibraryItem::Folder(folder) => format!("library-folder-{}", folder.as_str()),
    }
}

/// O estado das ações da tela (o que está aberto e o arraste) e os eventos.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct LibraryActions {
    pub(super) overlay: Signal<LibraryOverlay>,
    /// Onde o menu aberto pelo botão direito fica; `None` = ancorado no item.
    pub(super) menu_at: Signal<Option<MenuPoint>>,
    pub(super) drag: Signal<DragState>,
    pub(super) on: LibraryEvents,
}

pub(super) fn use_library_actions(on: &LibraryEvents) -> LibraryActions {
    let overlay = use_signal(LibraryOverlay::default);
    let menu_at = use_signal(|| None);
    let drag = use_signal(DragState::default);
    LibraryActions {
        overlay,
        menu_at,
        drag,
        on: *on,
    }
}

impl LibraryActions {
    pub(super) fn open(mut self, overlay: LibraryOverlay) {
        self.menu_at.set(None);
        self.overlay.set(overlay);
    }

    /// Abre um menu colado ao cursor.
    pub(super) fn open_at(mut self, overlay: LibraryOverlay, point: MenuPoint) {
        self.overlay.set(overlay);
        self.menu_at.set(Some(point));
    }

    pub(super) fn close(mut self) {
        self.overlay.set(LibraryOverlay::Closed);
    }

    /// Fecha o menu ou o renomear e devolve o foco ao item, para o teclado
    /// seguir de onde estava.
    pub(super) fn close_to(self, item: &LibraryItem) {
        self.close();
        let id = item_dom_id(item).replace('\'', "\\'");
        document::eval(&format!("document.getElementById('{id}')?.focus();"));
    }

    pub(super) fn is_open(&self, overlay: &LibraryOverlay) -> bool {
        *self.overlay.read() == *overlay
    }

    /// Faz a ação do menu ou do atalho: abre o que ela abre ou pede direto.
    pub(super) fn run(self, command: ItemCommand, item: &LibraryItem) {
        if let Some(overlay) = command_overlay(command, item) {
            self.open(overlay);
            return;
        }
        self.close();
        match (command, item) {
            (ItemCommand::Open, LibraryItem::Map(map)) => self.on.open_map.call(map.clone()),
            (ItemCommand::Open, LibraryItem::Folder(folder)) => {
                self.on
                    .open_place
                    .call(LibraryPlace::Folder(Some(folder.clone())));
            }
            (ItemCommand::Duplicate, LibraryItem::Map(map)) => {
                self.on.duplicate_map.call(map.clone());
            }
            (ItemCommand::Trash, _) => self.on.trash_item.call(item.clone()),
            _ => {}
        }
    }

    /// O atalho no item focado (Enter, F2, Del, Shift+F10); a tecla usada não
    /// segue adiante.
    pub(super) fn on_item_key(self, item: &LibraryItem, event: &KeyboardEvent) {
        let Some(key) = item_key(&event.key(), event.modifiers()) else {
            return;
        };
        match key {
            ItemKey::OpenMenu => self.open(LibraryOverlay::Menu(item.clone())),
            ItemKey::Command(command) if item_commands(item).contains(&command) => {
                self.run(command, item);
            }
            ItemKey::Command(_) => return,
        }
        event.prevent_default();
        event.stop_propagation();
    }

    /// O botão direito no item abre o menu dele onde o cursor está; não sobe
    /// para a área (que abriria o menu de criar).
    pub(super) fn on_context_menu(self, item: &LibraryItem, event: &MouseEvent) {
        event.prevent_default();
        event.stop_propagation();
        self.open_at(LibraryOverlay::Menu(item.clone()), MenuPoint::of(event));
    }
}

/// Um menu da biblioteca com o fundo que fecha no clique fora: colado ao
/// cursor quando veio do botão direito, senão na posição que o CSS dá a quem
/// o abriu. Nada dentro sobe para o item (o clique não abre a pasta, o Del
/// não apaga).
#[component]
pub(super) fn MenuLayer(
    label: String,
    items: Vec<ActionMenuItem>,
    actions: LibraryActions,
    on_close: EventHandler<()>,
) -> Element {
    let at = *actions.menu_at.read();
    rsx! {
        div {
            onclick: move |event: MouseEvent| event.stop_propagation(),
            ondoubleclick: move |event: MouseEvent| event.stop_propagation(),
            oncontextmenu: move |event: MouseEvent| {
                event.prevent_default();
                event.stop_propagation();
            },
            onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
            div { class: "menu-dismiss", onclick: move |_| actions.close() }
            if let Some(point) = at {
                div { class: "menu-at-cursor", style: point.style(),
                    ActionMenu { label, items, on_close }
                }
            } else {
                ActionMenu { label, items, on_close }
            }
        }
    }
}

/// O menu do item. O clique fora fecha.
#[component]
pub(super) fn ItemMenu(item: LibraryItem, name: String, actions: LibraryActions) -> Element {
    let translator = use_translator();
    let items: Vec<ActionMenuItem> = item_commands(&item)
        .into_iter()
        .map(|command| {
            let target = item.clone();
            ActionMenuItem {
                label: translator.tr(command.label_key()),
                shortcut: command.shortcut_key().map(|key| translator.tr(key)),
                destructive: command == ItemCommand::Trash,
                on_select: EventHandler::new(move |()| actions.run(command, &target)),
            }
        })
        .collect();
    let label = translator.tr_with(
        "library-map-actions",
        &[("name", MessageArg::from(name.as_str()))],
    );
    rsx! {
        MenuLayer { label, items, actions, on_close: move |()| actions.close_to(&item) }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_api::library::MapId;

    use super::*;
    use crate::routes::library::fixtures::dom_events::{mount, mouse, press_with, rerender};
    use crate::routes::library::fixtures::{EventLog, folder, ravenloft_view, screen_dom};
    use crate::state::LibraryView;

    fn crypt() -> LibraryItem {
        LibraryItem::Map(MapId::new("Cripta do Rei Afogado — térreo"))
    }

    /// Só a pasta Castelo (com uma subpasta) e um mapa: poucos ouvintes.
    fn castle_view() -> LibraryView {
        let mut view = ravenloft_view();
        view.folders
            .folders
            .retain(|summary| summary.id.as_str() != "barovia");
        view.folders
            .folders
            .push(folder("cripta", Some("castelo"), "Cripta", 0));
        view.maps.truncate(1);
        view.tags.clear();
        view
    }

    const CRYPT_TILE: &str = "library-map-Cripta do Rei Afogado — térreo";
    const CASTLE_ROW: &str = "library-folder-castelo";

    #[test]
    fn the_map_menu_has_six_actions_in_order_and_the_folder_four() {
        use ItemCommand::{Duplicate, Move, Open, Rename, Tags, Trash};
        assert_eq!(
            item_commands(&crypt()),
            vec![Open, Rename, Move, Tags, Duplicate, Trash]
        );
        let castle = LibraryItem::Folder(FolderId::new("castelo"));
        assert_eq!(item_commands(&castle), vec![Open, Rename, Move, Trash]);
    }

    #[test]
    fn shortcuts_map_to_commands_and_shift_f10_opens_the_menu() {
        assert_eq!(
            item_key(&Key::F10, Modifiers::SHIFT),
            Some(ItemKey::OpenMenu)
        );
        assert_eq!(item_key(&Key::F10, Modifiers::empty()), None);
        assert_eq!(
            item_key(&Key::F2, Modifiers::empty()),
            Some(ItemKey::Command(ItemCommand::Rename))
        );
        assert_eq!(
            item_key(&Key::Delete, Modifiers::empty()),
            Some(ItemKey::Command(ItemCommand::Trash))
        );
        assert_eq!(
            item_key(&Key::Enter, Modifiers::empty()),
            Some(ItemKey::Command(ItemCommand::Open))
        );
    }

    #[test]
    fn trash_opens_a_confirmation_only_for_folders() {
        let castle = FolderId::new("castelo");
        assert_eq!(
            command_overlay(ItemCommand::Trash, &LibraryItem::Folder(castle.clone())),
            Some(LibraryOverlay::TrashFolder(castle))
        );
        assert_eq!(command_overlay(ItemCommand::Trash, &crypt()), None);
        assert_eq!(command_overlay(ItemCommand::Duplicate, &crypt()), None);
    }

    #[test]
    fn shift_f10_on_the_map_opens_its_menu_with_the_shortcuts() {
        let mut dom = screen_dom(castle_view(), &EventLog::default());
        let listeners = mount(&mut dom);
        press_with(
            &dom,
            listeners.with_attr("id", CRYPT_TILE),
            Key::F10,
            Modifiers::SHIFT,
        );
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        let menu = html
            .split("role=\"menu\"")
            .nth(1)
            .expect("the menu is open");
        let labels = [
            "Abrir",
            "Renomear",
            "Mover para…",
            "Tags…",
            "Duplicar como modelo",
            "Mover para a lixeira",
        ];
        let positions: Vec<usize> = labels
            .iter()
            .map(|label| menu.find(label).expect(label))
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{menu}");
        assert!(
            menu.contains("<kbd>F2</kbd>") && menu.contains("<kbd>Del</kbd>"),
            "{menu}"
        );
    }

    #[test]
    fn right_click_on_a_map_opens_its_menu_at_the_cursor_not_the_area_menu() {
        let mut dom = screen_dom(castle_view(), &EventLog::default());
        let listeners = mount(&mut dom);
        mouse(&dom, "contextmenu", listeners.with_attr("id", CRYPT_TILE));
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        let menu = html
            .split("class=\"menu-at-cursor\" style=\"left: 0px; top: 0px;\"")
            .nth(1)
            .expect("the item menu sits at the cursor");
        assert!(menu.contains("Duplicar como modelo"), "{menu}");
        assert!(!html.contains("Criar na biblioteca"), "{html}");
    }

    #[test]
    fn f2_on_the_focused_map_turns_its_name_into_a_field() {
        let mut dom = screen_dom(castle_view(), &EventLog::default());
        let listeners = mount(&mut dom);
        press_with(
            &dom,
            listeners.with_attr("id", CRYPT_TILE),
            Key::F2,
            Modifiers::empty(),
        );
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("map-tile map-tile--renaming"), "{html}");
        assert!(
            html.contains("value=\"Cripta do Rei Afogado — térreo\""),
            "{html}"
        );
    }

    #[test]
    fn del_on_a_map_trashes_it_without_asking() {
        let log = EventLog::default();
        let mut dom = screen_dom(castle_view(), &log);
        let listeners = mount(&mut dom);
        press_with(
            &dom,
            listeners.with_attr("id", CRYPT_TILE),
            Key::Delete,
            Modifiers::empty(),
        );
        rerender(&mut dom);
        assert_eq!(log.entries(), vec![format!("trash {:?}", crypt())]);
        assert!(!dioxus_ssr::render(&dom).contains("alertdialog"));
    }

    #[test]
    fn del_on_a_folder_asks_with_what_goes_along() {
        let log = EventLog::default();
        let mut dom = screen_dom(castle_view(), &log);
        let listeners = mount(&mut dom);
        press_with(
            &dom,
            listeners.with_attr("id", CASTLE_ROW),
            Key::Delete,
            Modifiers::empty(),
        );
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("role=\"alertdialog\""), "{html}");
        assert!(html.contains("Vão junto 7 mapas e 1 pasta."), "{html}");
        assert!(log.entries().is_empty(), "{:?}", log.entries());
    }
}
