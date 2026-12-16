//! Confirmação de remover um kit (tela `#kits-remover`), no painel Objetos e na
//! tela Kits.

use dioxus::prelude::*;

use super::{Dialog, FormMessage, FormMessageTone, PrimaryButton, SecondaryButton};
use crate::i18n::{MessageArg, use_translator};
use crate::state::KitDriver;

/// Pergunta antes de tirar o kit `name` das listas e, confirmado, o remove pelo
/// [`KitDriver`] do contexto e chama `on_removed`. Se o índice recusa, o
/// diálogo continua aberto com o motivo. Sem o `KitHost`, não desenha nada.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::KitRemoveDialog;
/// use dioxus::prelude::*;
///
/// fn without_host() -> Element {
///     rsx! {
///         KitRemoveDialog { name: "Gelo", on_cancel: |()| {}, on_removed: |()| {} }
///     }
/// }
/// # let mut dom = VirtualDom::new(without_host);
/// # dom.rebuild_in_place();
/// # assert!(!dioxus_ssr::render(&dom).contains("dialog"));
/// ```
#[component]
pub fn KitRemoveDialog(
    #[props(into)] name: String,
    on_cancel: EventHandler<()>,
    on_removed: EventHandler<()>,
) -> Element {
    let driver = try_use_context::<KitDriver>();
    let translator = use_translator();
    let mut refused = use_signal(|| false);
    let Some(driver) = driver else {
        return rsx! {};
    };
    let title = translator.tr_with(
        "kits-remove-title",
        &[("name", MessageArg::from(name.clone()))],
    );
    let confirm = move |_| match driver.remove(&name) {
        Ok(()) => on_removed.call(()),
        Err(error) => {
            removal_failed(&error);
            refused.set(true);
        }
    };
    rsx! {
        Dialog {
            title_id: "kit-remove-title",
            title,
            description: translator.tr("kits-remove-text"),
            alert: true,
            on_close: on_cancel,
            if refused() {
                FormMessage {
                    text: translator.tr("kits-remove-failed"),
                    tone: FormMessageTone::Error,
                }
            }
            div { class: "dialog__actions",
                SecondaryButton {
                    label: translator.tr("kits-remove-cancel"),
                    onclick: move |_| on_cancel.call(()),
                }
                PrimaryButton {
                    label: translator.tr("kits-remove-confirm"),
                    inline: true,
                    destructive: true,
                    onclick: confirm,
                }
            }
        }
    }
}

fn removal_failed(error: &crate::services::KitStoreError) {
    tracing::warn!(%error, "kit was not removed");
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use dioxus::core::ElementId;
    use dioxus::html::{
        PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData, set_event_converter,
    };

    use super::*;
    use crate::components::key_events::{listeners_of, press_key};
    use crate::i18n::Translator;
    use crate::i18n::recording::RecordingSubscriber;
    use crate::services::{InMemoryKitStore, Kit, KitStore, KitStoreError};
    use crate::state::{KitPorts, use_kit_contexts};

    /// Índice com um kit, que recusa a remoção.
    struct LockedKitStore(InMemoryKitStore);

    impl KitStore for LockedKitStore {
        fn list(&self) -> Result<Vec<Kit>, KitStoreError> {
            self.0.list()
        }

        fn save(&self, kit: Kit) -> Result<(), KitStoreError> {
            self.0.save(kit)
        }

        fn remove(&self, _: &str) -> Result<(), KitStoreError> {
            Err(KitStoreError::Storage {
                path: "index.json".to_owned(),
                reason: "locked".to_owned(),
            })
        }
    }

    #[derive(Clone)]
    struct DialogCase {
        store: Arc<dyn KitStore>,
        calls: Rc<RefCell<Vec<&'static str>>>,
    }

    impl PartialEq for DialogCase {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.calls, &other.calls)
        }
    }

    impl DialogCase {
        fn over(store: Arc<dyn KitStore>) -> Self {
            let kit = Kit {
                name: "Navio pirata".to_owned(),
                objects: Vec::new(),
                textures: Vec::new(),
            };
            store.save(kit).expect("saves");
            Self {
                store,
                calls: Rc::default(),
            }
        }

        fn dom(&self) -> VirtualDom {
            let props = HostedDialogProps { case: self.clone() };
            let dom = VirtualDom::new_with_props(HostedDialog, props);
            dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
            dom
        }

        fn kits_left(&self) -> usize {
            self.store.list().expect("lists").len()
        }
    }

    #[component]
    fn HostedDialog(case: DialogCase) -> Element {
        let store = Arc::clone(&case.store);
        use_kit_contexts(move || KitPorts::in_memory(store));
        let (cancelled, removed) = (Rc::clone(&case.calls), case.calls);
        rsx! {
            KitRemoveDialog {
                name: "Navio pirata",
                on_cancel: move |()| cancelled.borrow_mut().push("cancel"),
                on_removed: move |()| removed.borrow_mut().push("removed"),
            }
        }
    }

    fn click(dom: &VirtualDom, target: ElementId) {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = PlatformEventData::new(Box::<SerializedMouseData>::default());
        let payload: Rc<dyn std::any::Any> = Rc::new(data);
        let event = Event::new(payload, true);
        dom.runtime().handle_event("click", event, target);
    }

    /// Os botões do diálogo, na ordem em que aparecem: Cancelar, Remover kit.
    fn buttons(dom: &mut VirtualDom) -> [ElementId; 2] {
        let mut found = listeners_of(dom, "click");
        found.sort_by_key(|id| id.0);
        // O Dioxus monta os nós dinâmicos de trás para frente: o último id é o primeiro botão.
        found.reverse();
        found
            .try_into()
            .expect("cancel and confirm listen to clicks")
    }

    fn case() -> DialogCase {
        DialogCase::over(Arc::new(InMemoryKitStore::default()))
    }

    #[test]
    fn asks_with_the_text_of_the_approved_screen() {
        let (html, events) = RecordingSubscriber::capture(|| {
            let mut dom = case().dom();
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        });
        assert!(!format!("{events:?}").contains("WARN"), "{events:?}");
        for text in [
            "Remover o kit “Navio pirata”?",
            "Ele sai do painel Objetos e da aba Textura. Os mapas que já usam objetos ou texturas dele continuam iguais.",
            "Cancelar",
            "Remover kit",
        ] {
            assert!(html.contains(text), "missing {text:?} in {html}");
        }
    }

    #[test]
    fn it_is_an_alert_whose_secondary_action_is_cancel() {
        let mut dom = case().dom();
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("role=\"alertdialog\""), "{html}");
        let actions = html.find("dialog__actions").expect("has actions");
        let secondary = html[actions..]
            .find("secondary-button")
            .expect("has cancel");
        let cancel = html[actions..].find("Cancelar").expect("has cancel text");
        let primary = html[actions..].find("primary-button--destructive");
        assert!(secondary < cancel && Some(cancel) < primary, "{html}");
    }

    #[test]
    fn cancel_removes_nothing() {
        let case = case();
        let mut dom = case.dom();
        let [cancel, _] = buttons(&mut dom);
        click(&dom, cancel);
        assert_eq!(*case.calls.borrow(), ["cancel"]);
        assert_eq!(case.kits_left(), 1);
    }

    #[test]
    fn escape_cancels() {
        let case = case();
        let mut dom = case.dom();
        let dialog = listeners_of(&mut dom, "keydown");
        press_key(&dom, dialog[0], Key::Escape);
        assert_eq!(*case.calls.borrow(), ["cancel"]);
        assert_eq!(case.kits_left(), 1);
    }

    #[test]
    fn confirm_removes_the_kit_and_tells_the_screen() {
        let case = case();
        let mut dom = case.dom();
        let [_, confirm] = buttons(&mut dom);
        click(&dom, confirm);
        assert_eq!(*case.calls.borrow(), ["removed"]);
        assert_eq!(case.kits_left(), 0);
    }

    #[test]
    fn a_refused_removal_keeps_the_dialog_open_with_the_reason() {
        let case = DialogCase::over(Arc::new(LockedKitStore(InMemoryKitStore::default())));
        let mut dom = case.dom();
        let [_, confirm] = buttons(&mut dom);
        click(&dom, confirm);
        dom.render_immediate_to_vec();
        let html = dioxus_ssr::render(&dom);
        assert!(case.calls.borrow().is_empty());
        let text = "Não deu para remover o kit neste computador. Tente de novo.";
        assert!(html.contains(text), "{html}");
        assert!(!html.contains("locked"), "{html}");
    }
}
