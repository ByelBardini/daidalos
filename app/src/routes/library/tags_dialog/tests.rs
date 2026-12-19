use daidalos_api::library::TagId;

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::tag_ref;

fn summary(name: &str, maps: u32) -> TagSummary {
    TagSummary {
        id: TagId::new(name),
        name: TagName::new(name).expect("valid"),
        map_count: maps,
    }
}

fn crypt_tags() -> Element {
    rsx! {
        MapTagsDialog {
            map_name: "Cripta do Rei Afogado — térreo",
            tags: vec![summary("sessão 14", 2), summary("masmorra", 11)],
            marked: vec![tag_ref("masmorra")],
            on_save: |_| {},
            on_close: |()| {},
        }
    }
}

#[test]
fn the_map_dialog_names_the_map_and_shows_its_tags_with_the_map_counts() {
    let mut dom = VirtualDom::new(crypt_tags);
    dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("Tags de “Cripta do Rei Afogado — térreo”"),
        "{html}"
    );
    assert!(
        html.contains("<span class=\"tag-option__count\">11</span>"),
        "{html}"
    );
    assert_eq!(html.matches("data-checked=\"true\"").count(), 1, "{html}");
    assert!(html.contains("1 de 20 tags neste mapa."), "{html}");
}
