//! O SQL da lixeira.

pub(super) const LIST: &str = "SELECT 'folder' AS kind, f.id AS id, f.name AS name, o.name AS origin, \
       f.deleted_at AS deleted_at, NULL AS document, \
       (SELECT count(*) FROM maps m WHERE m.trash_root_id = f.id) AS map_count, \
       (SELECT count(*) FROM folders c WHERE c.trash_root_id = f.id) AS folder_count \
     FROM folders f LEFT JOIN folders o ON o.id = f.parent_id \
     WHERE f.deleted_at IS NOT NULL AND f.trash_root_id IS NULL \
     UNION ALL \
     SELECT 'map', m.id, m.name, o.name, m.deleted_at, m.document, 0, 0 \
     FROM maps m LEFT JOIN folders o ON o.id = m.folder_id \
     WHERE m.deleted_at IS NOT NULL AND m.trash_root_id IS NULL \
     ORDER BY deleted_at DESC, id DESC";

// Os itens apagados até o instante dado: os mapas antes das pastas.
// `deleted_at <= ?1` já exclui o vivo (`NULL`).
pub(super) const ROOTS_UNTIL: &str = "SELECT 'map' AS kind, id FROM maps \
     WHERE deleted_at <= ?1 AND trash_root_id IS NULL \
     UNION ALL \
     SELECT 'folder', id FROM folders WHERE deleted_at <= ?1 AND trash_root_id IS NULL \
     ORDER BY kind DESC, id";

pub(super) const FIND_MAP: &str = "SELECT folder_id FROM maps \
     WHERE id = ? AND deleted_at IS NOT NULL AND trash_root_id IS NULL";

pub(super) const FIND_FOLDER: &str = "SELECT parent_id FROM folders \
     WHERE id = ? AND deleted_at IS NOT NULL AND trash_root_id IS NULL";

// `?2` = volta para a raiz.
pub(super) const RESTORE_MAP: &str = "UPDATE maps SET deleted_at = NULL, \
     folder_id = CASE WHEN ?2 THEN NULL ELSE folder_id END WHERE id = ?1";

pub(super) const RESTORE_FOLDER: &str = "UPDATE folders SET deleted_at = NULL, \
     parent_id = CASE WHEN ?2 THEN NULL ELSE parent_id END WHERE id = ?1";

// Os levados mantêm o `parent_id`/`folder_id`: a hierarquia entre eles volta igual.
pub(super) const RESTORE_CARRIED_FOLDERS: &str =
    "UPDATE folders SET deleted_at = NULL, trash_root_id = NULL WHERE trash_root_id = ?";

pub(super) const RESTORE_CARRIED_MAPS: &str =
    "UPDATE maps SET deleted_at = NULL, trash_root_id = NULL WHERE trash_root_id = ?";

pub(super) const PURGE_MAP: &str = "DELETE FROM maps WHERE id = ?";

pub(super) const PURGE_CARRIED_MAPS: &str = "DELETE FROM maps WHERE trash_root_id = ?";

// Um mapa ou uma pasta apagado direto antes da pasta ainda aponta para ela:
// fica na lixeira, com origem na raiz.
pub(super) const DETACH_MAPS: &str = "UPDATE maps SET folder_id = NULL \
     WHERE folder_id IN (SELECT id FROM folders WHERE id = ?1 OR trash_root_id = ?1)";

pub(super) const DETACH_FOLDERS: &str = "UPDATE folders SET parent_id = NULL \
     WHERE id <> ?1 AND trash_root_id IS NOT ?1 AND parent_id IN \
       (SELECT id FROM folders WHERE id = ?1 OR trash_root_id = ?1)";

pub(super) const SUBTREE: &str =
    "SELECT id, parent_id FROM folders WHERE id = ?1 OR trash_root_id = ?1";

pub(super) const PURGE_FOLDER: &str = "DELETE FROM folders WHERE id = ?";
