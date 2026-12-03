//! O SQL da lixeira. Nos comandos de um item, `$1` é o item e `$2` o dono.

/// Os apagados direto do dono, com a origem (viva ou não) e o que a pasta levou.
pub(super) const LIST: &str = "SELECT 'folder'::text AS kind, f.id, f.name, o.name AS origin, \
       f.deleted_at, NULL::text AS document, \
       (SELECT count(*) FROM maps m WHERE m.trash_root_id = f.id) AS map_count, \
       (SELECT count(*) FROM folders c WHERE c.trash_root_id = f.id) AS folder_count \
     FROM folders f LEFT JOIN folders o ON o.id = f.parent_id \
     WHERE f.owner_id = $1 AND f.deleted_at IS NOT NULL AND f.trash_root_id IS NULL \
     UNION ALL \
     SELECT 'map'::text, m.id, m.name, o.name, m.deleted_at, m.document::text, 0, 0 \
     FROM maps m LEFT JOIN folders o ON o.id = m.folder_id \
     WHERE m.owner_id = $1 AND m.deleted_at IS NOT NULL AND m.trash_root_id IS NULL \
     ORDER BY deleted_at DESC, id DESC";

pub(super) const LOCK_ROOT_MAP: &str = "SELECT folder_id FROM maps \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NOT NULL AND trash_root_id IS NULL \
     FOR UPDATE";

pub(super) const LOCK_ROOT_FOLDER: &str = "SELECT parent_id FROM folders \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NOT NULL AND trash_root_id IS NULL \
     FOR UPDATE";

pub(super) const FOLDER_IS_LIVE: &str = "SELECT EXISTS (SELECT 1 FROM folders \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL)";

// `$3` = volta para a raiz.
pub(super) const RESTORE_MAP: &str = "UPDATE maps SET deleted_at = NULL, \
     folder_id = CASE WHEN $3 THEN NULL ELSE folder_id END \
     WHERE id = $1 AND owner_id = $2";

pub(super) const RESTORE_FOLDER: &str = "UPDATE folders SET deleted_at = NULL, \
     parent_id = CASE WHEN $3 THEN NULL ELSE parent_id END \
     WHERE id = $1 AND owner_id = $2";

// Os levados mantêm o `parent_id`/`folder_id`: a hierarquia entre eles volta igual.
pub(super) const RESTORE_CARRIED_FOLDERS: &str = "UPDATE folders \
     SET deleted_at = NULL, trash_root_id = NULL WHERE trash_root_id = $1 AND owner_id = $2";

pub(super) const RESTORE_CARRIED_MAPS: &str = "UPDATE maps \
     SET deleted_at = NULL, trash_root_id = NULL WHERE trash_root_id = $1 AND owner_id = $2";

pub(super) const PURGE_MAP: &str = "DELETE FROM maps \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NOT NULL AND trash_root_id IS NULL";

pub(super) const PURGE_CARRIED_MAPS: &str =
    "DELETE FROM maps WHERE trash_root_id = $1 AND owner_id = $2";

// Um mapa ou uma pasta apagado direto antes da pasta ainda aponta para ela (o
// FK é RESTRICT): fica na lixeira, com origem na raiz.
pub(super) const DETACH_MAPS: &str = "UPDATE maps SET folder_id = NULL \
     WHERE owner_id = $2 AND folder_id IN \
       (SELECT id FROM folders WHERE owner_id = $2 AND (id = $1 OR trash_root_id = $1))";

pub(super) const DETACH_FOLDERS: &str = "UPDATE folders SET parent_id = NULL \
     WHERE owner_id = $2 AND id <> $1 AND trash_root_id IS DISTINCT FROM $1 AND parent_id IN \
       (SELECT id FROM folders WHERE owner_id = $2 AND (id = $1 OR trash_root_id = $1))";

pub(super) const SUBTREE: &str = "SELECT id, parent_id FROM folders \
     WHERE owner_id = $2 AND (id = $1 OR trash_root_id = $1)";

pub(super) const PURGE_FOLDER: &str = "DELETE FROM folders WHERE id = $1 AND owner_id = $2";

pub(super) const PURGE_ROOT_MAPS: &str = "DELETE FROM maps \
     WHERE owner_id = $1 AND deleted_at IS NOT NULL AND trash_root_id IS NULL";

pub(super) const ROOT_FOLDERS: &str = "SELECT id FROM folders \
     WHERE owner_id = $1 AND deleted_at IS NOT NULL AND trash_root_id IS NULL";

// Sem `owner_id`: o expurgo é o housekeeping do server e atende todos os donos.
// `deleted_at <= $1` já exclui o vivo (`NULL`).
pub(super) const EXPIRED_ROOT_MAPS: &str = "SELECT owner_id, id FROM maps \
     WHERE deleted_at <= $1 AND trash_root_id IS NULL ORDER BY deleted_at, id";

pub(super) const EXPIRED_ROOT_FOLDERS: &str = "SELECT owner_id, id FROM folders \
     WHERE deleted_at <= $1 AND trash_root_id IS NULL ORDER BY deleted_at, id";
