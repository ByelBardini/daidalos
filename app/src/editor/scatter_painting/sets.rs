//! O pincel e os conjuntos salvos: aplicar um, dizer se o pincel mudou desde
//! então e virar um conjunto para gravar.

use super::{ScatterBrush, ScatterPainting};
use crate::editor::frame::ObjectChoice;
use crate::services::{ScatterSet, ScatterSetError, ScatterSetName, SetBrush, SetObject};

impl ScatterPainting {
    /// Marca os objetos do conjunto, na ordem dele, ajusta a barra (presa nas
    /// faixas dela) e desiste do arraste em curso.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::scatter_painting::{ScatterBrush, ScatterPainting};
    /// use daidalos_app::services::{ScatterSet, ScatterSetName, SetBrush, SetObject};
    /// use daidalos_core::document::{ObjectAssetId, ObjectRef, ObjectSize};
    ///
    /// let barrel = SetObject {
    ///     asset: ObjectRef::Builtin { id: ObjectAssetId::new("barril")? },
    ///     size: ObjectSize::new(1.0, 1.0)?,
    ///     light: None,
    ///     blocks_light: false,
    /// };
    /// let brush = SetBrush {
    ///     radius: 99.0,
    ///     density: 3,
    ///     scale_min: 60,
    ///     scale_max: 110,
    ///     random_rotation: true,
    /// };
    /// let set = ScatterSet::new(ScatterSetName::new("Adega")?, vec![barrel], brush)?;
    /// let mut painting = ScatterPainting::default();
    /// painting.apply(&set);
    /// assert_eq!(painting.chosen().len(), 1);
    /// assert_eq!(painting.brush().radius(), ScatterBrush::MAX_RADIUS);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn apply(&mut self, set: &ScatterSet) {
        self.brush = bar_of(set.brush());
        self.chosen.clear();
        for object in set.objects() {
            if self
                .chosen
                .iter()
                .all(|marked| marked.asset != object.asset)
            {
                self.chosen.push(choice_of(object));
            }
        }
        self.stroke = None;
    }

    /// Se os objetos marcados ou a barra já não são os que [`Self::apply`]
    /// deixaria. A ordem das marcas não conta: o painel não a mostra.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::scatter_painting::ScatterPainting;
    /// use daidalos_app::services::{ScatterSet, ScatterSetName, SetBrush, SetObject};
    /// use daidalos_core::document::{ObjectAssetId, ObjectRef, ObjectSize};
    ///
    /// let barrel = SetObject {
    ///     asset: ObjectRef::Builtin { id: ObjectAssetId::new("barril")? },
    ///     size: ObjectSize::new(1.0, 1.0)?,
    ///     light: None,
    ///     blocks_light: false,
    /// };
    /// let brush = SetBrush {
    ///     radius: 1.5,
    ///     density: 3,
    ///     scale_min: 60,
    ///     scale_max: 110,
    ///     random_rotation: true,
    /// };
    /// let set = ScatterSet::new(ScatterSetName::new("Adega")?, vec![barrel], brush)?;
    /// let mut painting = ScatterPainting::default();
    /// painting.apply(&set);
    /// assert!(!painting.is_changed_from(&set));
    /// painting.set_brush(painting.brush().with_density(5));
    /// assert!(painting.is_changed_from(&set));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn is_changed_from(&self, set: &ScatterSet) -> bool {
        let mut saved = Self::default();
        saved.apply(set);
        // Os marcados não repetem asset, então mesmo tamanho + contidos = mesmos.
        let same_marks = self.chosen.len() == saved.chosen.len()
            && self.chosen.iter().all(|mark| saved.chosen.contains(mark));
        self.brush != saved.brush || !same_marks
    }

    /// Os marcados e a barra como um conjunto de nome `name`.
    ///
    /// # Errors
    ///
    /// [`ScatterSetError::ObjectCount`] sem objeto marcado ou com mais de 100.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::scatter_painting::ScatterPainting;
    /// use daidalos_app::services::{ScatterSetError, ScatterSetName};
    ///
    /// let name = ScatterSetName::new("Adega")?;
    /// let error = ScatterPainting::default().as_set(name).unwrap_err();
    /// assert_eq!(error, ScatterSetError::ObjectCount { count: 0 });
    /// # Ok::<(), ScatterSetError>(())
    /// ```
    pub fn as_set(&self, name: ScatterSetName) -> Result<ScatterSet, ScatterSetError> {
        let objects = self.chosen.iter().map(set_object).collect();
        ScatterSet::new(name, objects, saved_brush(self.brush))
    }
}

/// A barra do arquivo, presa nas faixas pelos construtores dela.
fn bar_of(saved: SetBrush) -> ScatterBrush {
    ScatterBrush::default()
        .with_radius(saved.radius)
        .with_density(saved.density)
        .with_scale_min(saved.scale_min)
        .with_scale_max(saved.scale_max)
        .with_random_rotation(saved.random_rotation)
}

fn choice_of(object: &SetObject) -> ObjectChoice {
    ObjectChoice {
        asset: object.asset.clone(),
        size: object.size,
        light: object.light,
        blocks_light: object.blocks_light,
    }
}

fn set_object(choice: &ObjectChoice) -> SetObject {
    SetObject {
        asset: choice.asset.clone(),
        size: choice.size,
        light: choice.light,
        blocks_light: choice.blocks_light,
    }
}

fn saved_brush(brush: ScatterBrush) -> SetBrush {
    let (scale_min, scale_max) = brush.scales();
    SetBrush {
        radius: brush.radius(),
        density: brush.density(),
        scale_min,
        scale_max,
        random_rotation: brush.random_rotation(),
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::ObjectSize;

    use super::*;
    use crate::editor::paint_settings::SizeStep;
    use crate::services::ObjectPack;

    fn choice(name: &str) -> ObjectChoice {
        ObjectPack::find(name)
            .and_then(ObjectChoice::of_pack)
            .expect("in the pack")
    }

    fn object(name: &str) -> SetObject {
        let choice = choice(name);
        SetObject {
            asset: choice.asset,
            size: ObjectSize::new(2.0, 3.0).expect("valid size"),
            light: choice.light,
            blocks_light: !choice.blocks_light,
        }
    }

    const BRUSH: SetBrush = SetBrush {
        radius: 4.0,
        density: 7,
        scale_min: 80,
        scale_max: 140,
        random_rotation: false,
    };

    fn name() -> ScatterSetName {
        ScatterSetName::new("Floresta").expect("valid name")
    }

    fn set_of(objects: Vec<SetObject>, brush: SetBrush) -> ScatterSet {
        ScatterSet::new(name(), objects, brush).expect("valid set")
    }

    fn forest() -> ScatterSet {
        set_of(vec![object("tocha"), object("barril")], BRUSH)
    }

    fn applied(set: &ScatterSet) -> ScatterPainting {
        let mut painting = ScatterPainting::default();
        painting.apply(set);
        painting
    }

    fn marked(painting: &ScatterPainting) -> Vec<SetObject> {
        painting.chosen().iter().map(set_object).collect()
    }

    #[test]
    fn applying_a_set_replaces_the_marks_in_order_and_adjusts_the_bar() {
        let mut painting = ScatterPainting::default();
        painting.toggle(choice("pilar"));
        painting.apply(&forest());
        assert_eq!(marked(&painting), forest().objects());
        assert_eq!(saved_brush(painting.brush()), BRUSH);
    }

    #[test]
    fn applying_a_set_drops_the_stroke_in_course() {
        let mut painting = applied(&forest());
        painting.begin(
            daidalos_core::geometry::WorldPoint::new(1.0, 1.0).expect("finite"),
            7,
        );
        assert!(painting.is_painting());
        painting.apply(&forest());
        assert!(!painting.is_painting());
    }

    #[test]
    fn values_out_of_range_are_clamped_and_do_not_count_as_a_change() {
        let wild = SetBrush {
            radius: 99.0,
            density: 0,
            scale_min: 1,
            scale_max: 999,
            random_rotation: true,
        };
        let set = set_of(vec![object("tocha")], wild);
        let painting = applied(&set);
        let brush = painting.brush();
        assert_eq!((brush.radius(), brush.density()), (10.0, 1));
        assert_eq!(brush.scales(), (10, 300));
        assert!(!painting.is_changed_from(&set));
    }

    #[test]
    fn a_repeated_object_in_the_set_is_marked_once_and_is_not_a_change() {
        let set = set_of(vec![object("tocha"), object("tocha")], BRUSH);
        let painting = applied(&set);
        assert_eq!(marked(&painting), [object("tocha")]);
        assert!(!painting.is_changed_from(&set));
    }

    #[test]
    fn a_freshly_applied_set_is_not_changed() {
        assert!(!applied(&forest()).is_changed_from(&forest()));
    }

    #[test]
    fn marking_one_more_is_a_change_and_unmarking_it_clears() {
        let mut painting = applied(&forest());
        painting.toggle(choice("pilar"));
        assert!(painting.is_changed_from(&forest()));
        painting.toggle(choice("pilar"));
        assert!(!painting.is_changed_from(&forest()));
    }

    #[test]
    fn unmarking_is_a_change_and_marking_back_clears_even_in_another_order() {
        let mut painting = applied(&forest());
        let torch = painting.chosen()[0].clone();
        painting.toggle(torch.clone());
        assert!(painting.is_changed_from(&forest()));
        painting.toggle(torch);
        assert!(!painting.is_changed_from(&forest()));
    }

    #[test]
    fn the_same_object_with_another_size_is_a_change() {
        let mut painting = applied(&forest());
        painting.toggle(choice("tocha"));
        painting.toggle(choice("tocha"));
        assert!(painting.is_changed_from(&forest()));
    }

    #[test]
    fn every_value_of_the_bar_is_a_change_until_it_goes_back() {
        let start = applied(&forest()).brush();
        let changes = [
            start.stepped_radius(SizeStep::Up),
            start.with_density(2),
            start.with_scale_min(90),
            start.with_scale_max(150),
            start.with_random_rotation(true),
        ];
        for changed in changes {
            let mut painting = applied(&forest());
            painting.set_brush(changed);
            assert!(painting.is_changed_from(&forest()), "{changed:?}");
            painting.set_brush(start);
            assert!(!painting.is_changed_from(&forest()), "{changed:?}");
        }
    }

    #[test]
    fn the_marks_and_the_bar_become_a_set_with_the_given_name() {
        let painting = applied(&forest());
        assert_eq!(painting.as_set(name()), Ok(forest()));
    }

    #[test]
    fn a_set_without_marks_is_refused() {
        let error = ScatterPainting::default().as_set(name());
        assert_eq!(error, Err(ScatterSetError::ObjectCount { count: 0 }));
    }
}
