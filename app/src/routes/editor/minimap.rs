//! O minimapa na moldura: quando aparece (M e o rodapé), a vista que ele
//! mostra, o clique que a leva ao ponto e o desenho da imagem em segundo plano.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::geometry::{WorldPoint, WorldRect};
use dioxus::core::Task;
use dioxus::prelude::*;

use super::view_state::ViewState;
use crate::editor::frame::Minimap;
use crate::editor::map_editing::MapEditing;
use crate::services::{ObjectStore, TextureStore};
use crate::state::{ExportExecutor, MinimapImage, MinimapPorts, MinimapRender, ThreadExecutor};

/// Se o minimapa está à vista. Vai no contexto da raiz do app, para a escolha
/// sobreviver à troca de mapa; sem ele, cada editor nasce com o minimapa ligado.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::MinimapShown;
/// use dioxus::prelude::*;
///
/// fn root() -> Element {
///     use_context_provider(|| MinimapShown(Signal::new(true)));
///     rsx! {}
/// }
/// # VirtualDom::new(root).rebuild_in_place();
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimapShown(pub Signal<bool>);

/// O que a moldura usa do minimapa.
#[derive(Clone, Copy)]
pub(super) struct MinimapLink {
    shown: Signal<bool>,
    image: Signal<Option<MinimapImage>>,
    view: ViewState,
}

impl MinimapLink {
    /// Se está à vista, para o botão do rodapé.
    pub(super) fn shown(self) -> bool {
        (self.shown)()
    }

    pub(super) fn toggle(mut self) {
        self.shown.toggle();
    }

    /// Fica com o M, sem Ctrl, Alt nem Meta.
    pub(super) fn takes_key(self, event: &KeyboardEvent) -> bool {
        let taken = is_minimap_key(&event.key(), event.modifiers());
        if taken {
            self.toggle();
        }
        taken
    }

    /// O minimapa no canto do viewport; `None` escondido. `content` é a caixa
    /// do mapa enquanto a imagem não chega.
    pub(super) fn corner(self, content: Option<WorldRect>) -> Option<Element> {
        if !self.shown() {
            return None;
        }
        let image = (self.image)();
        // A área da imagem tem a margem da exportação: sem ela o desenho sairia cortado.
        let content = image.as_ref().map(|image| image.area.bounds()).or(content);
        let view = (self.view.camera)().visible_rect((self.view.size)());
        let on_center = move |point| center_on(self.view, point);
        Some(rsx! { Minimap { image, content, view, on_center } })
    }
}

fn center_on(mut view: ViewState, point: WorldPoint) {
    let size = *view.size.peek();
    let moved = view.camera.peek().centered_on(point, size);
    match moved {
        Ok(camera) => view.camera.set(camera),
        Err(error) => tracing::warn!(%error, "camera kept as it was"),
    }
}

fn is_minimap_key(key: &Key, modifiers: Modifiers) -> bool {
    let letter = matches!(key, Key::Character(text) if text.eq_ignore_ascii_case("m"));
    let blocked = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
    letter && !modifiers.intersects(blocked)
}

/// As portas do desenho; sem os stores no contexto, o minimapa mostra só a
/// vista.
fn minimap_ports() -> Option<MinimapPorts> {
    let textures = try_consume_context::<Arc<dyn TextureStore>>()?;
    let objects = try_consume_context::<Arc<dyn ObjectStore>>()?;
    let executor = try_consume_context::<Arc<dyn ExportExecutor>>()
        .unwrap_or_else(|| Arc::new(ThreadExecutor));
    Some(MinimapPorts {
        textures,
        objects,
        executor,
    })
}

/// Redesenha a imagem a cada revisão enquanto o minimapa está à vista;
/// escondido, a tarefa é cancelada.
fn use_minimap_drawing(
    editing: Signal<Option<MapEditing>>,
    shown: Signal<bool>,
    image: Signal<Option<MinimapImage>>,
) {
    let render =
        use_hook(|| minimap_ports().map(|ports| MinimapRender::new(ports, editing, image)));
    let revision = use_memo(move || editing.read().as_ref().map(MapEditing::revision));
    let running = use_hook(|| Rc::new(Cell::new(None::<Task>)));
    use_effect(move || {
        let (_, shown) = (revision(), shown());
        let Some(render) = render.clone() else { return };
        let task = running.take();
        if !shown {
            if let Some(task) = task {
                task.cancel();
            }
            return;
        }
        let task = task.unwrap_or_else(|| start(render.clone()));
        running.set(Some(task));
        render.edited();
    });
}

fn start(render: MinimapRender) -> Task {
    spawn(async move { render.run().await })
}

/// Liga o minimapa à moldura: a escolha da sessão, a imagem e o desenho dela.
pub(super) fn use_minimap(editing: Signal<Option<MapEditing>>, view: ViewState) -> MinimapLink {
    let session = use_hook(try_consume_context::<MinimapShown>);
    let local = use_signal(|| true);
    let shown = session.map_or(local, |session| session.0);
    let image = use_signal(|| None);
    use_minimap_drawing(editing, shown, image);
    MinimapLink { shown, image, view }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_or_shifted_m_toggles() {
        let letter = Key::Character("m".to_owned());
        assert!(is_minimap_key(&letter, Modifiers::empty()));
        assert!(is_minimap_key(
            &Key::Character("M".to_owned()),
            Modifiers::SHIFT
        ));
        assert!(!is_minimap_key(&letter, Modifiers::CONTROL));
        assert!(!is_minimap_key(
            &Key::Character("n".to_owned()),
            Modifiers::empty()
        ));
    }
}
