//! Componentes de interface compartilhados por 2+ telas. Cada um desenha só
//! com as classes do `app/assets/theme.css`; o texto chega pronto do i18n.

mod checkbox_field;
mod form_message;
mod icon;
mod icon_button;
mod panel_section;
mod password_field;
mod primary_button;
mod text_field;
mod window_controls;

pub use checkbox_field::{CheckboxField, CheckboxFieldProps};
pub use form_message::{FormMessage, FormMessageProps, FormMessageTone};
pub use icon::{Icon, IconName, IconProps};
pub use icon_button::{IconButton, IconButtonProps, IconButtonSize};
pub use panel_section::{PanelSection, PanelSectionProps};
pub use password_field::{PasswordField, PasswordFieldProps};
pub use primary_button::{PrimaryButton, PrimaryButtonKind, PrimaryButtonProps};
pub use text_field::{TextField, TextFieldProps};
pub use window_controls::{
    WindowControlLabels, WindowControls, WindowControlsProps, WindowDragRegion,
    use_window_control_labels,
};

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
    fn theme_has_the_auth_screen_classes() {
        let classes = css_after_root_tokens();
        let expected = [
            ".auth-screen",
            ".auth-art__map",
            ".map-wall",
            ".auth-column__body",
            ".login-form",
            ".form-field__error",
            ".text-input[aria-invalid='true']",
            ".password-input",
            ".form-message--error",
            ".checkbox-field__input:focus-visible + .checkbox-box",
            ".checkbox-box[data-checked='true']",
            ".primary-button--inline",
            ".boot-status__detail",
            ".title-bar__account",
            ".title-bar__user",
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
}
