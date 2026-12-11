//! Renomear no lugar: o campo que toma o lugar do nome do mapa ou da pasta. A
//! validação de nome mora aqui e os diálogos de criar e de renomear tag a usam.

use daidalos_api::library::{FolderId, MapId};
use daidalos_core::library::{
    FolderName, FolderNameError, MapName, MapNameError, TagName, TagNameError,
};
use dioxus::prelude::*;

use crate::i18n::{MessageArg, Translator, use_translator};

/// De que é o nome: decide a faixa e a frase do erro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NameKind {
    Map,
    Folder,
    Tag,
}

impl NameKind {
    const fn max_chars(self) -> usize {
        match self {
            Self::Map => MapName::MAX_CHARS,
            Self::Folder => FolderName::MAX_CHARS,
            Self::Tag => TagName::MAX_CHARS,
        }
    }

    const fn fluent_kind(self) -> &'static str {
        match self {
            Self::Map => "map",
            Self::Folder => "folder",
            Self::Tag => "tag",
        }
    }
}

/// Por que o nome foi recusado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NameProblem {
    Empty,
    TooLong,
}

impl NameProblem {
    const fn from_length(length: usize) -> Self {
        if length == 0 {
            Self::Empty
        } else {
            Self::TooLong
        }
    }
}

pub(super) fn parse_map_name(text: &str) -> Result<MapName, NameProblem> {
    MapName::new(text).map_err(|MapNameError::Length { length }| NameProblem::from_length(length))
}

pub(super) fn parse_folder_name(text: &str) -> Result<FolderName, NameProblem> {
    FolderName::new(text)
        .map_err(|FolderNameError::Length { length }| NameProblem::from_length(length))
}

pub(super) fn parse_tag_name(text: &str) -> Result<TagName, NameProblem> {
    TagName::new(text).map_err(|TagNameError::Length { length }| NameProblem::from_length(length))
}

/// "Dê um nome ao mapa." ou "Esse nome é longo demais: até 120 caracteres."
pub(super) fn name_error_text(
    translator: &Translator,
    kind: NameKind,
    problem: NameProblem,
) -> String {
    match problem {
        NameProblem::Empty => translator.tr_with(
            "library-name-empty",
            &[("kind", MessageArg::from(kind.fluent_kind()))],
        ),
        NameProblem::TooLong => {
            let max = u32::try_from(kind.max_chars()).unwrap_or(u32::MAX);
            translator.tr_with("library-name-too-long", &[("max", MessageArg::from(max))])
        }
    }
}

/// O novo nome de um mapa (com a versão que a tela viu) ou de uma pasta.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::FolderId;
/// use daidalos_app::routes::library::RenameRequest;
/// use daidalos_core::library::FolderName;
///
/// let request = RenameRequest::Folder {
///     id: FolderId::new("castelo"),
///     name: FolderName::new("Castelo")?,
/// };
/// assert!(matches!(request, RenameRequest::Folder { .. }));
/// # Ok::<(), daidalos_core::library::FolderNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameRequest {
    /// O mapa e o `doc_version` do resumo: versão velha vira conflito ao salvar.
    Map {
        /// O mapa renomeado.
        id: MapId,
        /// A versão do documento que a tela mostrava.
        doc_version: u64,
        /// O nome novo, já validado.
        name: MapName,
    },
    /// Pasta: última escrita vence (ela não tem documento).
    Folder {
        /// A pasta renomeada.
        id: FolderId,
        /// O nome novo, já validado.
        name: FolderName,
    },
}

/// O item em renomeação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RenameSubject {
    Map { id: MapId, doc_version: u64 },
    Folder(FolderId),
}

impl RenameSubject {
    const fn kind(&self) -> NameKind {
        match self {
            Self::Map { .. } => NameKind::Map,
            Self::Folder(_) => NameKind::Folder,
        }
    }

    fn field_id(&self) -> String {
        match self {
            Self::Map { id, .. } => format!("rename-map-{}", id.as_str()),
            Self::Folder(id) => format!("rename-folder-{}", id.as_str()),
        }
    }
}

/// Valida o texto pelo tipo do item e monta o pedido.
fn rename_request(subject: &RenameSubject, text: &str) -> Result<RenameRequest, NameProblem> {
    match subject {
        RenameSubject::Map { id, doc_version } => {
            parse_map_name(text).map(|name| RenameRequest::Map {
                id: id.clone(),
                doc_version: *doc_version,
                name,
            })
        }
        RenameSubject::Folder(id) => parse_folder_name(text).map(|name| RenameRequest::Folder {
            id: id.clone(),
            name,
        }),
    }
}

/// Foca o campo e seleciona o nome, como o F2 de um gerenciador de arquivos.
fn select_script(field_id: &str) -> String {
    format!("const field = document.getElementById('{field_id}'); field?.focus(); field?.select();")
}

/// O campo no lugar do nome: Enter valida e emite; recusa mostra o erro sob o
/// campo. Esc desiste; perder o foco sem mudança também, e com mudança vale
/// como Enter. As teclas não sobem para o item (Del no campo não apaga nada).
#[component]
pub(super) fn RenameField(
    subject: RenameSubject,
    initial: String,
    on_rename: EventHandler<RenameRequest>,
    on_cancel: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let mut text = use_signal(|| initial.clone());
    let mut problem = use_signal(|| None::<NameProblem>);
    let mut finished = use_signal(|| false);
    let field_id = subject.field_id();
    let script = select_script(&field_id);
    use_effect(move || {
        document::eval(&script);
    });
    let kind = subject.kind();
    let error = problem().map(|problem| name_error_text(&translator, kind, problem));
    let invalid = error.is_some();
    let label_key = match kind {
        NameKind::Folder => "library-rename-folder-label",
        NameKind::Map | NameKind::Tag => "library-rename-map-label",
    };
    let blur_subject = subject.clone();
    let mut commit = move |subject: &RenameSubject| {
        if finished() {
            return;
        }
        match rename_request(subject, &text.read()) {
            Ok(request) => {
                finished.set(true);
                on_rename.call(request);
            }
            Err(refused) => problem.set(Some(refused)),
        }
    };
    let mut cancel = move || {
        if !finished() {
            finished.set(true);
            on_cancel.call(());
        }
    };
    rsx! {
        div { class: "form-field",
            input {
                class: "text-input",
                id: field_id.clone(),
                "aria-label": translator.tr(label_key),
                value: text(),
                aria_invalid: invalid.then_some("true"),
                aria_describedby: invalid.then(|| format!("{field_id}-error")),
                oninput: move |event: FormEvent| {
                    text.set(event.value());
                    problem.set(None);
                },
                onkeydown: move |event: KeyboardEvent| {
                    event.stop_propagation();
                    match event.key() {
                        Key::Enter => commit(&subject),
                        Key::Escape => cancel(),
                        _ => {}
                    }
                },
                onblur: move |_| {
                    if *text.read() == initial { cancel() } else { commit(&blur_subject) }
                },
                onclick: move |event: MouseEvent| event.stop_propagation(),
                ondoubleclick: move |event: MouseEvent| event.stop_propagation(),
            }
            if let Some(error) = error {
                p { class: "form-field__error", id: "{field_id}-error", "{error}" }
            }
            span { class: "map-tile__meta", {translator.tr("library-rename-hint")} }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::components::key_events::press_key;
    use crate::routes::library::fixtures::dom_events::{mount, type_text};

    #[derive(Clone, Default)]
    struct RenameLog {
        renamed: Rc<RefCell<Vec<RenameRequest>>>,
        cancelled: Rc<RefCell<u32>>,
    }

    impl PartialEq for RenameLog {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.renamed, &other.renamed)
        }
    }

    #[component]
    fn TavernRename(log: RenameLog, initial: String) -> Element {
        let renamed = log.renamed.clone();
        let cancelled = log.cancelled.clone();
        rsx! {
            RenameField {
                subject: RenameSubject::Map { id: MapId::new("taverna"), doc_version: 7 },
                initial,
                on_rename: move |request| renamed.borrow_mut().push(request),
                on_cancel: move |()| *cancelled.borrow_mut() += 1,
            }
        }
    }

    fn rename_dom(log: &RenameLog, initial: &str) -> VirtualDom {
        let props = TavernRenameProps {
            log: log.clone(),
            initial: initial.to_owned(),
        };
        let dom = VirtualDom::new_with_props(TavernRename, props);
        dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
        dom
    }

    #[test]
    fn enter_on_an_empty_name_shows_the_error_and_emits_nothing() {
        let log = RenameLog::default();
        let mut dom = rename_dom(&log, "Taverna Sangue de Vinha");
        let input = mount(&mut dom).of("keydown")[0];
        type_text(&dom, input, "   ");
        press_key(&dom, input, Key::Enter);
        dom.render_immediate_to_vec();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Dê um nome ao mapa."), "{html}");
        assert!(html.contains("aria-invalid=\"true\""), "{html}");
        assert!(log.renamed.borrow().is_empty());
    }

    #[test]
    fn enter_on_a_valid_name_emits_it_with_the_map_version() {
        let log = RenameLog::default();
        let mut dom = rename_dom(&log, "Taverna Sangue de Vinha");
        let input = mount(&mut dom).of("keydown")[0];
        type_text(&dom, input, "Taverna — porão");
        press_key(&dom, input, Key::Enter);
        let expected = RenameRequest::Map {
            id: MapId::new("taverna"),
            doc_version: 7,
            name: MapName::new("Taverna — porão").expect("valid"),
        };
        assert_eq!(*log.renamed.borrow(), vec![expected]);
    }

    #[test]
    fn escape_gives_up_without_emitting() {
        let log = RenameLog::default();
        let mut dom = rename_dom(&log, "Taverna Sangue de Vinha");
        let input = mount(&mut dom).of("keydown")[0];
        type_text(&dom, input, "Outro nome");
        press_key(&dom, input, Key::Escape);
        assert!(log.renamed.borrow().is_empty());
        assert_eq!(*log.cancelled.borrow(), 1);
    }

    #[test]
    fn the_field_starts_with_the_name_and_the_hint() {
        let mut dom = rename_dom(&RenameLog::default(), "Taverna Sangue de Vinha");
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("value=\"Taverna Sangue de Vinha\""), "{html}");
        assert!(html.contains("aria-label=\"Novo nome do mapa\""), "{html}");
        assert!(html.contains("Enter salva · Esc desiste"), "{html}");
    }

    #[test]
    fn too_long_names_cite_the_limit_of_each_kind() {
        let translator = Translator::pt_br().expect("pt-BR loads");
        assert_eq!(parse_map_name(&"a".repeat(121)), Err(NameProblem::TooLong));
        assert_eq!(
            parse_folder_name(&"a".repeat(81)),
            Err(NameProblem::TooLong)
        );
        assert_eq!(parse_tag_name(""), Err(NameProblem::Empty));
        assert_eq!(
            name_error_text(&translator, NameKind::Map, NameProblem::TooLong),
            "Esse nome é longo demais: até 120 caracteres."
        );
        assert_eq!(
            name_error_text(&translator, NameKind::Folder, NameProblem::TooLong),
            "Esse nome é longo demais: até 80 caracteres."
        );
        assert_eq!(
            name_error_text(&translator, NameKind::Folder, NameProblem::Empty),
            "Dê um nome à pasta."
        );
    }

    #[test]
    fn a_folder_rename_carries_no_version() {
        let subject = RenameSubject::Folder(FolderId::new("castelo"));
        let request = rename_request(&subject, " Castelo ").expect("valid");
        assert_eq!(
            request,
            RenameRequest::Folder {
                id: FolderId::new("castelo"),
                name: FolderName::new("Castelo").expect("valid"),
            }
        );
    }
}
