//! Componentes de interface compartilhados por 2+ telas. Cada um desenha só
//! com as classes do `app/assets/theme.css`; o texto chega pronto do i18n.

mod action_menu;
mod checkbox_field;
mod dialog;
mod export_strip;
mod form_message;
mod icon;
mod icon_button;
mod kit_job;
mod kit_remove_dialog;
mod panel_section;
mod primary_button;
mod search_field;
mod secondary_button;
mod tags_dialog;
mod text_field;
mod window_controls;

pub use action_menu::{ActionMenu, ActionMenuItem, ActionMenuProps};
pub use checkbox_field::{CheckboxField, CheckboxFieldProps};
pub use dialog::{Dialog, DialogProps};
pub use export_strip::{ExportStrip, ExportStripAction, ExportStripView, ExportStripViewProps};
pub use form_message::{FormMessage, FormMessageProps, FormMessageTone};
pub use icon::{Icon, IconName, IconProps};
pub use icon_button::{IconButton, IconButtonProps, IconButtonSize};
pub use kit_job::{KitJob, KitJobAction, KitJobView, KitJobViewProps, kit_counts};
pub use kit_remove_dialog::{KitRemoveDialog, KitRemoveDialogProps};
pub use panel_section::{PanelSection, PanelSectionProps};
pub use primary_button::{PrimaryButton, PrimaryButtonKind, PrimaryButtonProps};
pub use search_field::{SearchField, SearchFieldProps};
pub use secondary_button::{
    SecondaryButton, SecondaryButtonProps, SecondaryButtonSize, TextButton, TextButtonProps,
};
pub use tags_dialog::{TagChoice, TagsDialog, TagsDialogProps};
pub use text_field::{TextField, TextFieldProps};
pub use window_controls::{
    WindowControlLabels, WindowControls, WindowControlsProps, WindowDragRegion,
    use_window_control_labels,
};

/// Despacha teclas e acha os ouvintes no `VirtualDom` dos testes dos
/// componentes, como o clique do Sair em `editor/frame/title_bar.rs`.
#[cfg(test)]
pub(crate) mod key_events {
    use std::rc::Rc;

    use dioxus::core::{ElementId, Mutation};
    use dioxus::html::{
        Code, Location, Modifiers, PlatformEventData, SerializedHtmlEventConverter,
        SerializedKeyboardData, set_event_converter,
    };
    use dioxus::prelude::*;

    /// Monta o DOM e devolve os elementos que ouvem `event_name`.
    pub(crate) fn listeners_of(dom: &mut VirtualDom, event_name: &str) -> Vec<ElementId> {
        dom.rebuild_to_vec()
            .edits
            .into_iter()
            .filter_map(|edit| match edit {
                Mutation::NewEventListener { name, id } if name == event_name => Some(id),
                _ => None,
            })
            .collect()
    }

    /// Um `keydown` de `key` no elemento `target`, subindo pelos pais.
    pub(crate) fn press_key(dom: &VirtualDom, target: ElementId, key: Key) {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedKeyboardData::new(
            key,
            Code::Unidentified,
            Location::Standard,
            false,
            Modifiers::empty(),
            false,
        );
        let event = PlatformEventData::new(Box::new(data));
        dom.runtime()
            .handle_event("keydown", Event::new(Rc::new(event), true), target);
    }
}

#[cfg(test)]
mod tests {
    const THEME_CSS: &str = include_str!("../../assets/theme.css");

    /// Tudo o que vem depois do bloco `:root`: as classes dos componentes.
    fn css_after_root_tokens() -> &'static str {
        let root_start = THEME_CSS.find(":root {").expect("theme.css has :root");
        let root_end = THEME_CSS[root_start..].find('}').expect(":root closes") + root_start;
        &THEME_CSS[root_end + 1..]
    }

    /// `#` seguido de 3, 4, 6 ou 8 dígitos hex e fim de palavra: uma cor crua.
    fn raw_hex_colors(css: &str) -> Vec<String> {
        css.match_indices('#')
            .filter_map(|(start, _)| {
                let rest = &css[start + 1..];
                let digits = rest.chars().take_while(char::is_ascii_hexdigit).count();
                let ends_word = !rest[digits..]
                    .starts_with(|next: char| next.is_ascii_alphanumeric() || next == '-');
                ([3, 4, 6, 8].contains(&digits) && ends_word).then(|| rest[..digits].to_owned())
            })
            .collect()
    }

    // Os padrões proibidos são montados por `concat!`: escritos inteiros, a
    // lente de interface do `refatorar` (grep em `app/src/`) acusaria este teste.
    const RAW_RGB: &str = concat!("rgb", "(");
    const TRANSITION_ALL: &str = concat!("transition", ": all");
    const RAW_GOLD: &str = concat!("a { color: #", "c5a46d; }");

    #[test]
    fn theme_classes_use_only_color_tokens() {
        let classes = css_after_root_tokens();
        assert_eq!(raw_hex_colors(classes), Vec::<String>::new());
        assert!(!classes.contains(RAW_RGB), "raw {RAW_RGB} outside :root");
        assert!(
            !classes.contains(TRANSITION_ALL),
            "{TRANSITION_ALL} in theme.css"
        );
    }

    #[test]
    fn raw_color_finder_bites() {
        assert_eq!(raw_hex_colors(RAW_GOLD), vec!["c5a46d"]);
        assert_eq!(
            raw_hex_colors("#main { height: 100%; }"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn theme_has_the_form_and_window_classes() {
        let classes = css_after_root_tokens();
        let expected = [
            ".form-field__error",
            ".text-input[aria-invalid='true']",
            ".form-message--error",
            ".checkbox-field__input:focus-visible + .checkbox-box",
            ".checkbox-box[data-checked='true']",
            ".primary-button--inline",
            ".boot-window",
            ".boot-status",
            ".window-bar",
            ".window-drag",
            ".window-controls",
            ".window-control--close:hover",
        ];
        let missing: Vec<&str> = expected
            .into_iter()
            .filter(|class| !classes.contains(class))
            .collect();
        assert!(missing.is_empty(), "theme.css misses {missing:?}");
    }

    #[test]
    fn theme_has_the_library_component_classes() {
        let classes = css_after_root_tokens();
        let expected = [
            ".secondary-button",
            ".secondary-button--small",
            ".text-button",
            ".text-button--destructive",
            ".dialog-backdrop",
            ".dialog__title",
            ".dialog__actions",
            ".menu__item--focused",
            ".menu__item--destructive",
            ".menu__separator",
            ".search-input",
            ".skeleton",
        ];
        let missing: Vec<&str> = expected
            .into_iter()
            .filter(|class| !classes.contains(class))
            .collect();
        assert!(missing.is_empty(), "theme.css misses {missing:?}");
    }
}
