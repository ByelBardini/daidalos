//! Mapas, pastas, tags e a vista de Ravenloft das telas aprovadas, e o
//! render da tela que confere que nenhuma chave do Fluent faltou.

use std::cell::RefCell;
use std::rc::Rc;

use daidalos_api::folders::{FolderListResponse, FolderSummary};
use daidalos_api::library::{FolderId, MapId, TagId, UnixMillis};
use daidalos_api::maps::{MapPreview, MapSummary, TagRef};
use daidalos_api::tags::TagSummary;
use daidalos_core::document::{DocumentName, MapDocument};
use daidalos_core::library::{FolderName, TagName};
use dioxus::prelude::*;

use super::{LibraryEvents, LibraryScreen, NewItemRequest};
use crate::i18n::Translator;
use crate::i18n::recording::RecordingSubscriber;
use crate::state::{LibraryPlace, LibraryView, LoadState};

/// 2026-12-02 14:20 UTC, o "agora" das telas.
pub(crate) const NOW: i64 = 1_796_221_200_000;
const MINUTE: i64 = 60_000;

pub(crate) fn folder(id: &str, parent: Option<&str>, name: &str, maps: u32) -> FolderSummary {
    FolderSummary {
        id: FolderId::new(id),
        parent_id: parent.map(FolderId::new),
        name: FolderName::new(name).expect("valid folder name"),
        map_count: maps,
        folder_count: 0,
    }
}

/// Um mapa editado `minutes_ago` minutos antes de [`NOW`].
pub(crate) fn map(name: &str, folder: Option<&str>, minutes_ago: i64) -> MapSummary {
    let name = DocumentName::new(name).expect("valid map name");
    MapSummary {
        id: MapId::new(name.as_str()),
        preview: MapPreview::of(&MapDocument::new(name.clone())),
        name,
        folder_id: folder.map(FolderId::new),
        doc_version: 1,
        created_at: UnixMillis::new(0),
        updated_at: UnixMillis::new(NOW - minutes_ago * MINUTE),
        tags: Vec::new(),
    }
}

pub(crate) fn tag_ref(name: &str) -> TagRef {
    TagRef {
        id: TagId::new(name),
        name: TagName::new(name).expect("valid tag name"),
    }
}

fn tag(name: &str, maps: u32) -> TagSummary {
    TagSummary {
        id: TagId::new(name),
        name: TagName::new(name).expect("valid tag name"),
        map_count: maps,
    }
}

fn ravenloft_folders() -> Vec<FolderSummary> {
    vec![
        folder("ravenloft", None, "Campanha de Ravenloft", 5),
        folder("castelo", Some("ravenloft"), "Castelo Ravenloft", 7),
        folder("barovia", Some("ravenloft"), "Vilarejo de Barovia", 4),
        folder("encontros", None, "Encontros avulsos", 9),
        folder("covis", Some("encontros"), "Covis", 1),
        folder("modelos", None, "Modelos", 2),
    ]
}

fn ravenloft_maps() -> Vec<MapSummary> {
    let mut crypt = map("Cripta do Rei Afogado — térreo", Some("ravenloft"), 12);
    crypt.tags = vec![tag_ref("masmorra"), tag_ref("sessão 14")];
    vec![
        crypt,
        map(
            "Cripta do Rei Afogado — catacumbas inundadas",
            Some("ravenloft"),
            939,
        ),
        map("Taverna Sangue de Vinha", Some("ravenloft"), 3 * 1_440),
        map("Estrada para Vallaki", Some("ravenloft"), 5 * 1_440),
        map("Igreja de Vallaki", Some("ravenloft"), 15 * 1_440),
    ]
}

/// `#biblioteca`: a pasta de Ravenloft com 5 mapas e 2 subpastas.
pub(crate) fn ravenloft_view() -> LibraryView {
    LibraryView {
        place: LibraryPlace::Folder(Some(FolderId::new("ravenloft"))),
        load: LoadState::Ready,
        folders: FolderListResponse {
            folders: ravenloft_folders(),
            root_map_count: 3,
        },
        tags: vec![tag("masmorra", 11), tag("cidade", 6)],
        maps: ravenloft_maps(),
        ..LibraryView::default()
    }
}

/// O que a tela pediu, uma linha por evento (`"trash Map(MapId(…))"`).
#[derive(Clone, Default)]
pub(crate) struct EventLog(Rc<RefCell<Vec<String>>>);

impl PartialEq for EventLog {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl EventLog {
    pub(crate) fn entries(&self) -> Vec<String> {
        self.0.borrow().clone()
    }

    /// O handler que anota `<prefixo> <evento>`; só dentro de um componente.
    fn record<T: std::fmt::Debug + 'static>(&self, prefix: &'static str) -> EventHandler<T> {
        let lines = self.0.clone();
        EventHandler::new(move |event: T| lines.borrow_mut().push(format!("{prefix} {event:?}")))
    }

    /// Os eventos da tela anotados; o criar anota o nome e não fecha o diálogo.
    pub(crate) fn events(&self) -> LibraryEvents {
        let created = self.0.clone();
        LibraryEvents {
            open_place: self.record("open_place"),
            search: self.record("search"),
            sort: self.record("sort"),
            open_map: self.record("open_map"),
            create: EventHandler::new(move |request: NewItemRequest| {
                created
                    .borrow_mut()
                    .push(format!("create {:?}", request.name));
            }),
            rename: self.record("rename"),
            move_item: self.record("move"),
            duplicate_map: self.record("duplicate"),
            trash_item: self.record("trash"),
            set_tags: self.record("set_tags"),
            rename_tag: self.record("rename_tag"),
            delete_tag: self.record("delete_tag"),
            restore: self.record("restore"),
            purge: self.record("purge"),
            empty_trash: self.record("empty_trash"),
            sign_out: self.record("sign_out"),
            retry: self.record("retry"),
        }
    }
}

#[component]
fn ScreenUnderTest(view: LibraryView, log: EventLog) -> Element {
    let on = log.events();
    rsx! { LibraryScreen { view, now: UnixMillis::new(NOW), username: "mestre", on } }
}

/// A tela num `VirtualDom` ainda não montado, anotando os eventos em `log`.
pub(crate) fn screen_dom(view: LibraryView, log: &EventLog) -> VirtualDom {
    let props = ScreenUnderTestProps {
        view,
        log: log.clone(),
    };
    let dom = VirtualDom::new_with_props(ScreenUnderTest, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom
}

/// Renderiza a tela em UTC e falha se alguma chave do Fluent faltou.
pub(crate) fn render_screen(view: LibraryView) -> String {
    let (html, events) = RecordingSubscriber::capture(|| {
        let mut dom = screen_dom(view, &EventLog::default());
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    });
    let warnings: Vec<&String> = events
        .iter()
        .filter(|line| line.starts_with("WARN") || line.starts_with("ERROR"))
        .collect();
    assert!(warnings.is_empty(), "{warnings:?}");
    html
}

/// Eventos do DOM despachados no `VirtualDom` dos testes da tela e das ações.
pub(crate) mod dom_events {
    use std::any::Any;
    use std::rc::Rc;

    use dioxus::core::{AttributeValue, ElementId, Mutation};
    use dioxus::html::point_interaction::SerializedPointInteraction;
    use dioxus::html::{
        Code, Location, Modifiers, PlatformEventData, SerializedDataTransfer, SerializedDragData,
        SerializedFormData, SerializedHtmlEventConverter, SerializedKeyboardData,
        SerializedMouseData, set_event_converter,
    };
    use dioxus::prelude::*;

    /// Os ouvintes e os atributos dinâmicos criados por uma montagem ou um
    /// novo render. A ordem de criação não é a do DOM: ache o elemento por um
    /// atributo dele ([`Listeners::with_attr`]).
    pub(crate) struct Listeners {
        listeners: Vec<(String, ElementId)>,
        attributes: Vec<(String, String, ElementId)>,
    }

    impl Listeners {
        fn from_edits(edits: Vec<Mutation>) -> Self {
            let mut found = Self {
                listeners: Vec::new(),
                attributes: Vec::new(),
            };
            for edit in edits {
                found.record(edit);
            }
            found
        }

        fn record(&mut self, edit: Mutation) {
            match edit {
                Mutation::NewEventListener { name, id } => self.listeners.push((name, id)),
                Mutation::SetAttribute {
                    name,
                    value: AttributeValue::Text(text),
                    id,
                    ..
                } => self.attributes.push((name.to_owned(), text, id)),
                _ => {}
            }
        }

        /// Os elementos que ouvem `name` ("keydown", "dragover"…).
        pub(crate) fn of(&self, name: &str) -> Vec<ElementId> {
            self.listeners
                .iter()
                .filter(|(event, _)| event == name)
                .map(|(_, id)| *id)
                .collect()
        }

        /// Estes ouvintes na frente dos de `older` (um render anterior): o
        /// elemento achado é o mais novo.
        pub(crate) fn and(mut self, older: Self) -> Self {
            self.listeners.extend(older.listeners);
            self.attributes.extend(older.attributes);
            self
        }

        /// O elemento com o atributo dinâmico `name="value"`.
        pub(crate) fn with_attr(&self, name: &str, value: &str) -> ElementId {
            let found = self
                .attributes
                .iter()
                .find(|(attr, text, _)| attr == name && text == value);
            assert!(found.is_some(), "no element with {name}=\"{value}\"");
            found.map_or_default(|(_, _, id)| *id)
        }
    }

    /// Monta o DOM e devolve os ouvintes.
    pub(crate) fn mount(dom: &mut VirtualDom) -> Listeners {
        Listeners::from_edits(dom.rebuild_to_vec().edits)
    }

    /// Aplica o que os eventos mudaram e devolve os ouvintes novos.
    pub(crate) fn rerender(dom: &mut VirtualDom) -> Listeners {
        Listeners::from_edits(dom.render_immediate_to_vec().edits)
    }

    fn dispatch(dom: &VirtualDom, name: &str, target: ElementId, data: impl Any) {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let event = PlatformEventData::new(Box::new(data));
        dom.runtime()
            .handle_event(name, Event::new(Rc::new(event), true), target);
    }

    /// Um `keydown` com modificadores (Shift+F10).
    pub(crate) fn press_with(dom: &VirtualDom, target: ElementId, key: Key, modifiers: Modifiers) {
        let data = SerializedKeyboardData::new(
            key,
            Code::Unidentified,
            Location::Standard,
            false,
            modifiers,
            false,
        );
        dispatch(dom, "keydown", target, data);
    }

    /// O campo passa a ter `text` (um `input`).
    pub(crate) fn type_text(dom: &VirtualDom, target: ElementId, text: &str) {
        dispatch(
            dom,
            "input",
            target,
            SerializedFormData::new(text.to_owned(), Vec::new()),
        );
    }

    /// Envia o formulário.
    pub(crate) fn submit(dom: &VirtualDom, target: ElementId) {
        dispatch(
            dom,
            "submit",
            target,
            SerializedFormData::new(String::new(), Vec::new()),
        );
    }

    /// Um evento de mouse sem botão nem posição ("click", "contextmenu").
    pub(crate) fn mouse(dom: &VirtualDom, name: &str, target: ElementId) {
        dispatch(dom, name, target, SerializedMouseData::default());
    }

    /// Um evento de arrastar ("dragstart", "dragover", "drop", "dragend").
    pub(crate) fn drag(dom: &VirtualDom, name: &str, target: ElementId) {
        let data = SerializedDragData {
            mouse: SerializedPointInteraction::default(),
            data_transfer: SerializedDataTransfer {
                items: Vec::new(),
                files: Vec::new(),
                effect_allowed: "move".to_owned(),
                drop_effect: "move".to_owned(),
            },
        };
        dispatch(dom, name, target, data);
    }
}
