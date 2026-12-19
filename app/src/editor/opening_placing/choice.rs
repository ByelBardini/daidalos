//! A escolha da barra da porta e janela: o tipo, o desenho de cada tipo,
//! "Aberta" e os espelhos, e as mudanças que a barra e o teclado fazem.

use daidalos_core::document::{Opening, OpeningId, OpeningKind, OpeningSpan, OpeningSprite};
use dioxus::prelude::{Key, Modifiers};

use crate::editor::object_placing::Mirror;

/// Uma mudança da barra ou do teclado numa abertura, a próxima ou a
/// selecionada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningEdit {
    /// Porta ↔ janela.
    Kind(OpeningKind),
    /// Outro desenho.
    Sprite(OpeningSprite),
    /// Porta aberta ou fechada.
    Open(bool),
    /// Horizontal troca o lado da dobradiça; vertical, o de abrir.
    Flip(Mirror),
}

impl OpeningEdit {
    /// `X` e `Y`; com Ctrl ou Alt, nada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::object_placing::Mirror;
    /// use daidalos_app::editor::opening_placing::OpeningEdit;
    /// use dioxus::prelude::{Key, Modifiers};
    ///
    /// let x = Key::Character("x".to_owned());
    /// let edit = OpeningEdit::from_key(&x, Modifiers::empty());
    /// assert_eq!(edit, Some(OpeningEdit::Flip(Mirror::Horizontal)));
    /// ```
    #[must_use]
    pub fn from_key(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let Key::Character(text) = key else {
            return None;
        };
        let chord = Modifiers::CONTROL | Modifiers::META | Modifiers::ALT;
        if modifiers.intersects(chord) {
            return None;
        }
        match text.to_ascii_lowercase().as_str() {
            "x" => Some(Self::Flip(Mirror::Horizontal)),
            "y" => Some(Self::Flip(Mirror::Vertical)),
            _ => None,
        }
    }

    /// `opening` com esta mudança. Trocar o tipo põe o desenho padrão dele;
    /// desenho de outro tipo e janela aberta não mudam nada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::opening_placing::{OpeningChoice, OpeningEdit};
    /// use daidalos_core::document::{OpeningId, OpeningSpan, OpeningWidth, SegmentFraction};
    /// use uuid::Uuid;
    ///
    /// let span = OpeningSpan {
    ///     segment: 0,
    ///     center: SegmentFraction::MIDDLE,
    ///     width: OpeningWidth::DEFAULT,
    /// };
    /// let door = OpeningChoice::default().opening(OpeningId::from_uuid(Uuid::nil()), span);
    /// assert!(OpeningEdit::Open(true).applied(&door).open);
    /// ```
    #[must_use]
    pub fn applied(self, opening: &Opening) -> Opening {
        let mut next = opening.clone();
        match self {
            Self::Kind(kind) => return opening.with_kind(kind),
            Self::Sprite(sprite) if sprite.kind() == next.kind => next.sprite = sprite,
            Self::Sprite(_) => {}
            Self::Open(open) => next.open = open && next.kind == OpeningKind::Door,
            Self::Flip(Mirror::Horizontal) => next.flip_x = !next.flip_x,
            Self::Flip(Mirror::Vertical) => next.flip_y = !next.flip_y,
        }
        next
    }
}

/// O que a ferramenta Porta/Janela coloca no próximo clique.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::opening_placing::{OpeningChoice, OpeningEdit};
/// use daidalos_core::document::{OpeningKind, OpeningSprite};
///
/// let window = OpeningChoice::default().edited(OpeningEdit::Kind(OpeningKind::Window));
/// assert_eq!(window.sprite(), OpeningSprite::WindowGlass);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningChoice {
    kind: OpeningKind,
    door: OpeningSprite,
    window: OpeningSprite,
    open: bool,
    flip_x: bool,
    flip_y: bool,
}

impl Default for OpeningChoice {
    fn default() -> Self {
        Self {
            kind: OpeningKind::Door,
            door: OpeningSprite::default_for(OpeningKind::Door),
            window: OpeningSprite::default_for(OpeningKind::Window),
            open: false,
            flip_x: false,
            flip_y: false,
        }
    }
}

impl OpeningChoice {
    /// A escolha que mostra a abertura `opening` na barra.
    #[must_use]
    pub fn of(opening: &Opening) -> Self {
        let base = Self {
            kind: opening.kind,
            open: opening.open,
            flip_x: opening.flip_x,
            flip_y: opening.flip_y,
            ..Self::default()
        };
        base.with_sprite(opening.sprite)
    }

    fn with_sprite(mut self, sprite: OpeningSprite) -> Self {
        self.kind = sprite.kind();
        match self.kind {
            OpeningKind::Door => self.door = sprite,
            OpeningKind::Window => self.window = sprite,
        }
        self
    }

    /// Porta ou janela.
    #[must_use]
    pub const fn kind(self) -> OpeningKind {
        self.kind
    }

    /// O desenho do tipo escolhido.
    #[must_use]
    pub const fn sprite(self) -> OpeningSprite {
        match self.kind {
            OpeningKind::Door => self.door,
            OpeningKind::Window => self.window,
        }
    }

    /// Porta escolhida para nascer aberta.
    #[must_use]
    pub fn is_open(self) -> bool {
        self.open && self.kind == OpeningKind::Door
    }

    /// Os espelhos (dobradiça, lado de abrir).
    #[must_use]
    pub const fn flipped(self) -> (bool, bool) {
        (self.flip_x, self.flip_y)
    }

    /// A escolha com a mudança `edit`. O desenho de cada tipo e o "Aberta" da
    /// porta ficam guardados ao trocar Porta ↔ Janela.
    #[must_use]
    pub fn edited(mut self, edit: OpeningEdit) -> Self {
        match edit {
            OpeningEdit::Kind(kind) => self.kind = kind,
            OpeningEdit::Sprite(sprite) => return self.with_sprite(sprite),
            OpeningEdit::Open(open) => self.open = open,
            OpeningEdit::Flip(Mirror::Horizontal) => self.flip_x = !self.flip_x,
            OpeningEdit::Flip(Mirror::Vertical) => self.flip_y = !self.flip_y,
        }
        self
    }

    /// A abertura de id `id` no vão `span`, com esta escolha.
    #[must_use]
    pub fn opening(self, id: OpeningId, span: OpeningSpan) -> Opening {
        let mut opening = span.into_opening(id, self.kind);
        opening.sprite = self.sprite();
        opening.open = self.is_open();
        opening.flip_x = self.flip_x;
        opening.flip_y = self.flip_y;
        opening
    }
}
