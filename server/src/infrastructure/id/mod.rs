//! Ids UUID v7: ordenados pelo tempo, bons para índice do Postgres.

use uuid::Uuid;

use crate::ports::IdGenerator;

/// [`IdGenerator`] de UUID v7.
///
/// # Examples
///
/// ```
/// use daidalos_server::infrastructure::UuidV7Generator;
/// use daidalos_server::ports::IdGenerator;
///
/// assert_eq!(UuidV7Generator.new_id().get_version_num(), 7);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct UuidV7Generator;

impl IdGenerator for UuidV7Generator {
    fn new_id(&self) -> Uuid {
        Uuid::now_v7()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_id_is_version_7() {
        assert_eq!(UuidV7Generator.new_id().get_version_num(), 7);
    }

    #[test]
    fn consecutive_ids_increase() {
        let first = UuidV7Generator.new_id();

        let second = UuidV7Generator.new_id();

        assert!(first < second, "{first} < {second}");
    }
}
