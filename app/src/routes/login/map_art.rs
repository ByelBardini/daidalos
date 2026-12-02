//! O trecho de mapa de batalha da coluna da esquerda: salas, paredes, porta,
//! escada, mobília, o grid e um tapete selecionado como no editor. O produto
//! se mostra em vez de uma metáfora (o labirinto foi reprovado).

use dioxus::prelude::*;

/// O SVG aprovado nas telas do plano. Conteúdo fixo do próprio repositório,
/// sem cor crua: cada forma tem uma classe `map-*` do `theme.css`.
const MAP_SVG: &str = include_str!("../../../assets/login/painel-mapa.svg");

/// A janela do mapa (`div.auth-art__window`), decorativa: fica fora da árvore
/// de acessibilidade.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::login::MapArt;
/// use dioxus::prelude::*;
///
/// let mut dom = VirtualDom::new(MapArt);
/// dom.rebuild_in_place();
/// assert!(dioxus_ssr::render(&dom).contains("aria-hidden=\"true\""));
/// ```
#[component]
pub fn MapArt() -> Element {
    rsx! {
        div {
            class: "auth-art__window",
            "aria-hidden": "true",
            dangerous_inner_html: MAP_SVG,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_is_decorative_and_drawn_by_theme_classes() {
        let mut dom = VirtualDom::new(MapArt);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.starts_with("<div class=\"auth-art__window\" aria-hidden=\"true\""),
            "{html}"
        );
        assert!(html.contains("class=\"auth-art__map\""), "{html}");
        assert!(html.contains("class=\"map-wall\""), "{html}");
    }
}
