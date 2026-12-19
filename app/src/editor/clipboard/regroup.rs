use std::collections::HashMap;

use daidalos_core::document::GroupId;

use crate::services::IdSource;

/// O grupo de cada cópia, na ordem de `old`: quem foi copiado junto de outro
/// membro (2+) ganha o mesmo grupo novo; membro sozinho sai sem grupo.
pub(crate) fn regrouped(old: &[Option<GroupId>], ids: &dyn IdSource) -> Vec<Option<GroupId>> {
    let mut members: HashMap<GroupId, usize> = HashMap::new();
    for group in old.iter().flatten() {
        *members.entry(*group).or_default() += 1;
    }
    let mut renamed: HashMap<GroupId, GroupId> = HashMap::new();
    let together = |group: &GroupId| members.get(group).is_some_and(|&count| count >= 2);
    old.iter()
        .map(|group| {
            let group = (*group).filter(together)?;
            Some(*renamed.entry(group).or_insert_with(|| ids.group_id()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::test_support::SequentialIdSource;

    #[test]
    fn each_copied_group_gets_its_own_new_id() {
        let group = |n| Some(GroupId::from_uuid(Uuid::from_u128(n)));
        let ids = SequentialIdSource::default();
        let old = [
            group(100),
            group(200),
            None,
            group(100),
            group(200),
            group(300),
        ];
        let new = regrouped(&old, &ids);
        assert_eq!(new, [group(1), group(2), None, group(1), group(2), None]);
    }
}
