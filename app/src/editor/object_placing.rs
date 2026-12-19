//! O "próximo objeto" da ferramenta Objeto, sem UI: o escolhido no painel, o
//! giro, a escala e o espelho que a roda e as teclas X e Y mudam, e o
//! [`PlacedObject`] que o clique coloca. O snap é de quem traduz o ponteiro.

use daidalos_core::document::{MapDocument, ObjectId, ObjectScale, PlacedObject, Rotation};
use daidalos_core::geometry::WorldPoint;
use daidalos_core::lighting::nudge_off_walls;
use dioxus::html::geometry::WheelDelta;
use dioxus::prelude::{Key, Modifiers};

use crate::editor::frame::ObjectChoice;

/// Quanto um passo da roda com Shift gira.
const TURN_DEGREES: f32 = 15.0;

/// Passos de escala por unidade: um passo da roda com Alt vale 10 %.
const SCALE_STEPS_PER_UNIT: f32 = 10.0;

/// A faixa do [`ObjectScale`] do core, onde a roda para.
const SCALE_LIMITS: (f32, f32) = (0.1, 10.0);

/// O eixo de um espelhamento.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_placing::Mirror;
///
/// assert_ne!(Mirror::Horizontal, Mirror::Vertical);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mirror {
    /// Esquerda ↔ direita (`X`).
    Horizontal,
    /// Cima ↔ baixo (`Y`).
    Vertical,
}

/// O que o próximo clique da ferramenta Objeto coloca.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_placing::ObjectPlacing;
///
/// assert!(ObjectPlacing::default().choice().is_none());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPlacing {
    choice: Option<ObjectChoice>,
    rotation: Rotation,
    scale: ObjectScale,
    flip_x: bool,
    flip_y: bool,
}

impl Default for ObjectPlacing {
    fn default() -> Self {
        Self {
            choice: None,
            rotation: Rotation::default(),
            scale: ObjectScale::DEFAULT,
            flip_x: false,
            flip_y: false,
        }
    }
}

impl ObjectPlacing {
    /// O objeto escolhido, se há.
    #[must_use]
    pub const fn choice(&self) -> Option<&ObjectChoice> {
        self.choice.as_ref()
    }

    /// O giro do próximo objeto.
    #[must_use]
    pub const fn rotation(&self) -> Rotation {
        self.rotation
    }

    /// A escala do próximo objeto.
    #[must_use]
    pub const fn scale(&self) -> ObjectScale {
        self.scale
    }

    /// Se o próximo objeto sai espelhado no eixo `axis`.
    #[must_use]
    pub const fn mirrored(&self, axis: Mirror) -> bool {
        match axis {
            Mirror::Horizontal => self.flip_x,
            Mirror::Vertical => self.flip_y,
        }
    }

    /// Escolhe o objeto; giro, escala e espelho continuam.
    pub fn pick(&mut self, choice: ObjectChoice) {
        self.choice = Some(choice);
    }

    /// Liga ou desliga o espelho do eixo.
    pub const fn mirror(&mut self, axis: Mirror) {
        match axis {
            Mirror::Horizontal => self.flip_x = !self.flip_x,
            Mirror::Vertical => self.flip_y = !self.flip_y,
        }
    }

    /// `X` e `Y` espelham; com Ctrl, Alt ou Meta a tecla é de outro atalho.
    /// Devolve se a tecla foi usada.
    pub fn key(&mut self, key: &Key, modifiers: Modifiers) -> bool {
        let command = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
        let Key::Character(text) = key else {
            return false;
        };
        if modifiers.intersects(command) {
            return false;
        }
        let axis = match text.as_str() {
            "x" | "X" => Mirror::Horizontal,
            "y" | "Y" => Mirror::Vertical,
            _ => return false,
        };
        self.mirror(axis);
        true
    }

    /// A roda: com Shift gira 15° (para baixo soma), com Alt muda a escala em
    /// 10 % (para cima aumenta). Devolve `false` sem Shift nem Alt: a roda é
    /// do zoom.
    pub fn wheel(&mut self, delta: WheelDelta, modifiers: Modifiers) -> bool {
        if modifiers.contains(Modifiers::SHIFT) {
            self.turn(wheel_direction(delta));
            return true;
        }
        if modifiers.contains(Modifiers::ALT) {
            self.resize(-wheel_direction(delta));
            return true;
        }
        false
    }

    fn turn(&mut self, direction: f32) {
        let degrees = self.rotation.degrees() + direction * TURN_DEGREES;
        match Rotation::new(degrees) {
            Ok(rotation) => self.rotation = rotation,
            Err(error) => tracing::warn!(%error, "object turn refused"),
        }
    }

    fn resize(&mut self, direction: f32) {
        // Contar em passos inteiros não acumula erro de 0,1 em 0,1.
        let steps = (self.scale.get() * SCALE_STEPS_PER_UNIT).round() + direction;
        let (min, max) = SCALE_LIMITS;
        match ObjectScale::new((steps / SCALE_STEPS_PER_UNIT).clamp(min, max)) {
            Ok(scale) => self.scale = scale,
            Err(error) => tracing::warn!(%error, "object scale refused"),
        }
    }

    /// O que o clique põe no mapa: o objeto em `at` (já com o snap), encostado
    /// fora da parede para o lado de `toward`, o cursor sem snap. A tupla é
    /// `(at, toward)`.
    pub(crate) fn placed_on(
        &self,
        id: ObjectId,
        (at, toward): (WorldPoint, WorldPoint),
        document: &MapDocument,
    ) -> Option<PlacedObject> {
        self.object_at(id, at)
            .map(|object| off_walls(object, toward, document))
    }

    /// O objeto centrado em `position`; sem escolha, nenhum.
    #[must_use]
    pub fn object_at(&self, id: ObjectId, position: WorldPoint) -> Option<PlacedObject> {
        let choice = self.choice.as_ref()?;
        Some(PlacedObject {
            id,
            asset: choice.asset.clone(),
            position,
            size: choice.size,
            rotation: self.rotation,
            scale: self.scale,
            flip_x: self.flip_x,
            flip_y: self.flip_y,
            light: choice.light,
            blocks_light: choice.blocks_light,
            tint: None,
            group: None,
        })
    }
}

/// O objeto aceso posto sobre uma parede vai para o lado de `toward`, para
/// clarear um cômodo só; o apagado fica onde está.
pub(crate) fn off_walls(
    object: PlacedObject,
    toward: WorldPoint,
    document: &MapDocument,
) -> PlacedObject {
    if object.light.is_none() {
        return object;
    }
    let position = nudge_off_walls(object.position, toward, document);
    PlacedObject { position, ..object }
}

/// `1` para baixo (ou direita), `-1` para cima, `0` parado. Com Shift o
/// webview entrega a roda no eixo horizontal, então vale o eixo que mexeu.
pub(crate) fn wheel_direction(delta: WheelDelta) -> f32 {
    let (x, y) = match delta {
        WheelDelta::Pixels(vector) => (vector.x, vector.y),
        WheelDelta::Lines(vector) => (vector.x, vector.y),
        WheelDelta::Pages(vector) => (vector.x, vector.y),
    };
    let moved = if y == 0.0 { x } else { y };
    if moved > 0.0 {
        1.0
    } else if moved < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{
        Color, ContentHash, DocumentName, Layer, LayerId, LayerName, LightRadius, LightSource,
        ObjectSize, Paint, Wall, WallId, WallThickness,
    };
    use uuid::Uuid;

    use crate::services::{KitObject, ObjectPack};

    use super::*;

    fn barrel() -> ObjectChoice {
        ObjectChoice {
            size: ObjectSize::new(1.0, 2.0).expect("valid size"),
            ..builtin("barril")
        }
    }

    fn placed(placing: &ObjectPlacing) -> Option<PlacedObject> {
        let at = WorldPoint::new(1.5, 2.0).expect("finite");
        placing.object_at(ObjectId::from_uuid(Uuid::from_u128(7)), at)
    }

    fn down() -> WheelDelta {
        WheelDelta::pixels(0.0, 100.0, 0.0)
    }

    fn up() -> WheelDelta {
        WheelDelta::pixels(0.0, -100.0, 0.0)
    }

    fn builtin(id: &str) -> ObjectChoice {
        let object = ObjectPack::find(id).expect("in the pack");
        ObjectChoice::of_pack(object).expect("valid id")
    }

    fn of_kit(light: Option<LightSource>, blocks_light: bool) -> ObjectChoice {
        ObjectChoice::of_kit(&KitObject {
            hash: ContentHash::from_hex(&"b".repeat(64)).expect("valid hash"),
            name: "Trono de gelo".to_owned(),
            group: None,
            size: ObjectSize::new(2.0, 3.0).expect("valid size"),
            light,
            blocks_light,
        })
    }

    #[test]
    fn a_kit_object_with_light_in_the_kit_is_born_lit() {
        let light = LightSource {
            color: Color::from_hex("#ffb45c").expect("valid color"),
            radius: LightRadius::new(6.0).expect("in range"),
            ..LightSource::DEFAULT
        };
        let object = placed(&chosen(of_kit(Some(light), false))).expect("chosen");
        assert_eq!((object.light, object.blocks_light), (Some(light), false));
    }

    #[test]
    fn a_kit_object_that_blocks_in_the_kit_is_born_blocking() {
        let object = placed(&chosen(of_kit(None, true))).expect("chosen");
        assert_eq!((object.light, object.blocks_light), (None, true));
    }

    fn chosen(choice: ObjectChoice) -> ObjectPlacing {
        let mut placing = ObjectPlacing::default();
        placing.pick(choice);
        placing
    }

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    /// Uma parede de (0, 0) a (4, 0).
    fn walled() -> MapDocument {
        let mut map = MapDocument::new(DocumentName::new("Cripta").expect("name"));
        let layer = LayerId::from_uuid(Uuid::from_u128(99));
        let name = LayerName::new("Paredes").expect("name");
        let add = EditCommand::AddLayer {
            layer: Layer::walls_layer(layer, name),
            index: 1,
        };
        add.apply(&mut map).expect("adds the layer");
        let wall = Wall::new(
            WallId::from_uuid(Uuid::from_u128(1)),
            vec![point(0.0, 0.0), point(4.0, 0.0)],
            false,
            WallThickness::DEFAULT,
            Paint::Solid(Color::rgb(0, 0, 0)),
            Vec::new(),
        )
        .expect("valid wall");
        let add = EditCommand::AddWall { layer, wall };
        add.apply(&mut map).expect("adds the wall");
        map
    }

    /// Onde cai o objeto posto sobre a parede com o cursor em `toward`.
    fn dropped(id: &str, toward: (f32, f32)) -> WorldPoint {
        let object = chosen(builtin(id)).placed_on(
            ObjectId::from_uuid(Uuid::from_u128(7)),
            (point(1.0, 0.0), point(toward.0, toward.1)),
            &walled(),
        );
        object.expect("chosen").position
    }

    #[test]
    fn a_torch_is_born_lit_and_a_pillar_blocks() {
        let torch = placed(&chosen(builtin("tocha"))).expect("chosen");
        let light = torch.light.expect("lit");
        assert_eq!((light.radius.get(), torch.blocks_light), (6.0, false));
        let pillar = placed(&chosen(builtin("pilar"))).expect("chosen");
        assert_eq!((pillar.light, pillar.blocks_light), (None, true));
    }

    #[test]
    fn a_barrel_and_an_imported_object_are_born_plain() {
        let hash = ContentHash::from_hex(&"a".repeat(64)).expect("valid hash");
        let imported = ObjectChoice::upload(hash, barrel().size);
        for choice in [barrel(), imported] {
            let object = placed(&chosen(choice)).expect("chosen");
            assert_eq!((object.light, object.blocks_light), (None, false));
        }
    }

    #[test]
    fn a_lit_object_on_a_wall_goes_to_the_side_of_the_raw_cursor() {
        assert_eq!(dropped("tocha", (1.1, 0.3)), point(1.0, 0.15));
        assert_eq!(dropped("tocha", (1.1, -0.3)), point(1.0, -0.15));
    }

    #[test]
    fn an_unlit_object_stays_on_the_wall() {
        assert_eq!(dropped("barril", (1.1, 0.3)), point(1.0, 0.0));
        assert_eq!(dropped("pilar", (1.1, 0.3)), point(1.0, 0.0));
    }

    #[test]
    fn nothing_chosen_places_nothing() {
        assert_eq!(placed(&ObjectPlacing::default()), None);
    }

    #[test]
    fn the_chosen_object_carries_turn_scale_and_mirrors() {
        let mut placing = ObjectPlacing::default();
        placing.pick(barrel());
        placing.wheel(down(), Modifiers::SHIFT);
        placing.wheel(up(), Modifiers::ALT);
        assert!(placing.key(&Key::Character("x".to_owned()), Modifiers::empty()));

        let object = placed(&placing).expect("chosen");
        assert_eq!(object.asset, barrel().asset);
        assert_eq!(object.size, barrel().size);
        assert_eq!(object.position, WorldPoint::new(1.5, 2.0).expect("finite"));
        assert_eq!(object.rotation, Rotation::new(15.0).expect("finite"));
        assert_eq!(object.scale, ObjectScale::new(1.1).expect("in range"));
        assert!(object.flip_x && !object.flip_y);
    }

    #[test]
    fn shift_wheel_turns_on_either_axis_and_wraps_around() {
        let mut placing = ObjectPlacing::default();
        assert!(placing.wheel(WheelDelta::pixels(-100.0, 0.0, 0.0), Modifiers::SHIFT));
        assert_eq!(placing.rotation().degrees(), 345.0);
        placing.wheel(WheelDelta::lines(3.0, 0.0, 0.0), Modifiers::SHIFT);
        assert_eq!(placing.rotation().degrees(), 0.0);
        placing.wheel(WheelDelta::pages(0.0, 1.0, 0.0), Modifiers::SHIFT);
        assert_eq!(placing.rotation().degrees(), 15.0);
        assert_eq!(placing.scale(), ObjectScale::DEFAULT);
    }

    #[test]
    fn alt_wheel_scales_ten_percent_and_stops_at_the_limits() {
        let mut placing = ObjectPlacing::default();
        placing.wheel(down(), Modifiers::ALT);
        assert_eq!(placing.scale().get(), 0.9);
        for _ in 0..200 {
            placing.wheel(down(), Modifiers::ALT);
        }
        assert_eq!(placing.scale().get(), 0.1);
        for _ in 0..200 {
            placing.wheel(up(), Modifiers::ALT);
        }
        assert_eq!(placing.scale().get(), 10.0);
        assert_eq!(placing.rotation(), Rotation::default());
    }

    #[test]
    fn a_plain_or_ctrl_wheel_is_left_to_the_zoom() {
        let mut placing = ObjectPlacing::default();
        for modifiers in [Modifiers::empty(), Modifiers::CONTROL] {
            assert!(!placing.wheel(down(), modifiers), "{modifiers:?}");
        }
        assert_eq!(placing, ObjectPlacing::default());
    }

    #[test]
    fn x_and_y_toggle_each_mirror() {
        let mut placing = ObjectPlacing::default();
        let y = Key::Character("Y".to_owned());
        assert!(placing.key(&y, Modifiers::SHIFT));
        assert!(placing.mirrored(Mirror::Vertical));
        assert!(!placing.mirrored(Mirror::Horizontal));
        placing.key(&y, Modifiers::empty());
        assert!(!placing.mirrored(Mirror::Vertical));
    }

    #[test]
    fn shortcuts_with_ctrl_and_other_keys_do_not_mirror() {
        let mut placing = ObjectPlacing::default();
        let x = Key::Character("x".to_owned());
        assert!(!placing.key(&x, Modifiers::CONTROL));
        assert!(!placing.key(&Key::Character("o".to_owned()), Modifiers::empty()));
        assert!(!placing.key(&Key::Enter, Modifiers::empty()));
        assert_eq!(placing, ObjectPlacing::default());
    }
}
