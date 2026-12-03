//! Os diálogos de um nome só: "Novo mapa", "Nova pasta" e "Renomear tag". A
//! validação é a do renomear no lugar.

use daidalos_api::library::TagId;
use daidalos_core::library::{FolderName, MapName, TagName};
use dioxus::prelude::*;

use super::rename_field::{
    NameKind, NameProblem, name_error_text, parse_folder_name, parse_map_name, parse_tag_name,
};
use crate::components::{Dialog, PrimaryButton, SecondaryButton, TextField};
use crate::i18n::{MessageArg, use_translator};

/// O que se cria pelo diálogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NewItemKind {
    Map,
    Folder,
}

/// O nome do que se cria, já validado.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::library::NewItemName;
/// use daidalos_core::library::MapName;
///
/// let name = NewItemName::Map(MapName::new("Novo mapa")?);
/// assert!(matches!(name, NewItemName::Map(_)));
/// # Ok::<(), daidalos_core::library::MapNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewItemName {
    /// Um mapa novo na pasta aberta.
    Map(MapName),
    /// Uma pasta nova dentro da pasta aberta.
    Folder(FolderName),
}

/// O pedido de criar. O diálogo fica em "Criando…" até alguém chamar
/// `settled`: quem cria chama quando fica na biblioteca (pasta criada, ou a
/// falha, que o aviso no topo da área conta). Mapa criado leva ao editor.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::library::{NewItemName, NewItemRequest};
/// use daidalos_core::library::FolderName;
/// use dioxus::prelude::*;
///
/// fn request() -> NewItemRequest {
///     let name = FolderName::new("Estradas").expect("valid folder name");
///     NewItemRequest { name: NewItemName::Folder(name), settled: EventHandler::new(|()| {}) }
/// }
/// # fn app() -> Element {
/// #     assert!(matches!(request().name, NewItemName::Folder(_)));
/// #     rsx! {}
/// # }
/// # VirtualDom::new(app).rebuild_in_place();
/// ```
#[derive(Clone, PartialEq)]
pub struct NewItemRequest {
    /// O nome validado.
    pub name: NewItemName,
    /// Fecha o diálogo.
    pub settled: EventHandler<()>,
}

/// "Renomear tag" na vista da tag.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::TagId;
/// use daidalos_app::routes::library::RenameTagRequest;
/// use daidalos_core::library::TagName;
///
/// let request = RenameTagRequest { id: TagId::new("t1"), name: TagName::new("cripta")? };
/// assert_eq!(request.name.as_str(), "cripta");
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameTagRequest {
    /// A tag renomeada.
    pub id: TagId,
    /// O nome novo, já validado.
    pub name: TagName,
}

fn new_item_name(kind: NewItemKind, text: &str) -> Result<NewItemName, NameProblem> {
    match kind {
        NewItemKind::Map => parse_map_name(text).map(NewItemName::Map),
        NewItemKind::Folder => parse_folder_name(text).map(NewItemName::Folder),
    }
}

/// O diálogo com um campo "Nome". `on_submit` valida e age, devolvendo a
/// recusa (que aparece sob o campo) ou `None`.
#[component]
fn NameDialog(
    title_id: String,
    title: String,
    description: Option<String>,
    kind: NameKind,
    initial: String,
    submit_label: String,
    #[props(default)] busy: bool,
    on_submit: Callback<String, Option<NameProblem>>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let mut text = use_signal(|| initial.clone());
    let mut problem = use_signal(|| None::<NameProblem>);
    let error = problem().map(|problem| name_error_text(&translator, kind, problem));
    rsx! {
        Dialog { title_id: title_id.clone(), title, description, on_close,
            form {
                onsubmit: move |event: FormEvent| {
                    event.prevent_default();
                    if !busy {
                        problem.set(on_submit.call(text()));
                    }
                },
                TextField {
                    id: "{title_id}-name",
                    label: translator.tr("library-name-label"),
                    value: text(),
                    autocomplete: "off",
                    error,
                    oninput: move |typed: String| {
                        text.set(typed);
                        problem.set(None);
                    },
                }
                div { class: "dialog__actions",
                    SecondaryButton {
                        label: translator.tr("library-cancel"),
                        onclick: move |_| on_close.call(()),
                    }
                    PrimaryButton {
                        label: submit_label,
                        busy_label: translator.tr("library-creating"),
                        busy,
                        inline: true,
                    }
                }
            }
        }
    }
}

/// "Novo mapa" ou "Nova pasta" na pasta aberta (`place_name`), com o nome
/// padrão selecionado.
#[component]
pub(super) fn NewItemDialog(
    kind: NewItemKind,
    place_name: String,
    on_create: EventHandler<NewItemRequest>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let mut busy = use_signal(|| false);
    let place = [("place", MessageArg::from(place_name.as_str()))];
    let (title_id, title_key, text_key, submit_key) = match kind {
        NewItemKind::Map => (
            "new-map",
            "library-new-map",
            "library-new-map-text",
            "library-new-map-submit",
        ),
        NewItemKind::Folder => (
            "new-folder",
            "library-new-folder",
            "library-new-folder-text",
            "library-new-folder-submit",
        ),
    };
    let title = translator.tr(title_key);
    rsx! {
        NameDialog {
            title_id,
            title: title.clone(),
            description: translator.tr_with(text_key, &place),
            kind: match kind {
                NewItemKind::Map => NameKind::Map,
                NewItemKind::Folder => NameKind::Folder,
            },
            initial: title,
            submit_label: translator.tr(submit_key),
            busy: busy(),
            on_submit: move |text: String| match new_item_name(kind, &text) {
                Ok(name) => {
                    busy.set(true);
                    on_create.call(NewItemRequest { name, settled: on_close });
                    None
                }
                Err(problem) => Some(problem),
            },
            on_close,
        }
    }
}

/// "Renomear tag": o campo com o nome atual.
#[component]
pub(super) fn RenameTagDialog(
    id: TagId,
    current: String,
    on_rename: EventHandler<RenameTagRequest>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    rsx! {
        NameDialog {
            title_id: "rename-tag",
            title: translator.tr("library-rename-tag"),
            description: None,
            kind: NameKind::Tag,
            initial: current,
            submit_label: translator.tr("library-rename-tag-submit"),
            on_submit: move |text: String| match parse_tag_name(&text) {
                Ok(name) => {
                    on_rename.call(RenameTagRequest { id: id.clone(), name });
                    None
                }
                Err(problem) => Some(problem),
            },
            on_close,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::dom_events::{mount, rerender, submit, type_text};

    #[derive(Clone, Default)]
    struct CreateLog {
        created: Rc<RefCell<Vec<NewItemName>>>,
    }

    impl PartialEq for CreateLog {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.created, &other.created)
        }
    }

    #[component]
    fn NewMapUnderTest(log: CreateLog, kind: NewItemKind) -> Element {
        let created = log.created.clone();
        rsx! {
            NewItemDialog {
                kind,
                place_name: "Campanha de Ravenloft",
                on_create: move |request: NewItemRequest| created.borrow_mut().push(request.name),
                on_close: |()| {},
            }
        }
    }

    fn dialog_dom(log: &CreateLog, kind: NewItemKind) -> VirtualDom {
        let props = NewMapUnderTestProps {
            log: log.clone(),
            kind,
        };
        let dom = VirtualDom::new_with_props(NewMapUnderTest, props);
        dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
        dom
    }

    #[test]
    fn new_map_starts_with_the_default_name_and_the_place() {
        let mut dom = dialog_dom(&CreateLog::default(), NewItemKind::Map);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("value=\"Novo mapa\""), "{html}");
        assert!(
            html.contains(
                "Em Campanha de Ravenloft. Grid quadrado, fundo pergaminho; dá para mudar no editor."
            ),
            "{html}"
        );
        assert!(
            html.contains("Criar e abrir") && html.contains("Cancelar"),
            "{html}"
        );
    }

    #[test]
    fn submitting_emits_the_name_and_turns_the_button_busy() {
        let log = CreateLog::default();
        let mut dom = dialog_dom(&log, NewItemKind::Map);
        let form = mount(&mut dom).of("submit")[0];
        submit(&dom, form);
        rerender(&mut dom);
        let expected = NewItemName::Map(MapName::new("Novo mapa").expect("valid"));
        assert_eq!(*log.created.borrow(), vec![expected]);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("Criando…") && html.contains("disabled"),
            "{html}"
        );
    }

    #[test]
    fn an_empty_name_shows_the_error_and_creates_nothing() {
        let log = CreateLog::default();
        let mut dom = dialog_dom(&log, NewItemKind::Map);
        let listeners = mount(&mut dom);
        type_text(&dom, listeners.of("input")[0], "");
        submit(&dom, listeners.of("submit")[0]);
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Dê um nome ao mapa."), "{html}");
        assert!(html.contains("aria-invalid=\"true\""), "{html}");
        assert!(log.created.borrow().is_empty());
    }

    #[test]
    fn new_folder_offers_its_own_name_and_button() {
        let mut dom = dialog_dom(&CreateLog::default(), NewItemKind::Folder);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("value=\"Nova pasta\""), "{html}");
        assert!(html.contains("Criar pasta"), "{html}");
    }
}
