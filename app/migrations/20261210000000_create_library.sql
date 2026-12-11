-- Biblioteca local (um dono só: o usuário do computador, por isso não há owner_id).
-- Ids são texto (UUID v7 gerado pelo app) e datas, milissegundos Unix.
--
-- name_key é o nome em minúsculas calculado pelo app: o lower() do SQLite só
-- conhece ASCII, e "Árvore" tem de casar com "árvore" na busca, na ordem e na tag.
--
-- Lixeira: deleted_at preenchido = está na lixeira. trash_root_id diz com qual pasta
-- o item foi junto; NULL com deleted_at preenchido = apagado direto, e é o que a
-- lista da lixeira mostra. Restaurar a pasta traz de volta quem aponta para ela.
--
-- As FKs entre itens são RESTRICT: apagar de vez é ordem explícita (mapas e depois
-- pastas, das mais fundas para cima, numa transação). Nada some por cascata escondida.

CREATE TABLE folders (
    id TEXT NOT NULL PRIMARY KEY,
    parent_id TEXT NULL REFERENCES folders (id) ON DELETE RESTRICT,
    -- Segunda barreira: a primeira é o FolderName do core.
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    created_at INTEGER NOT NULL,
    deleted_at INTEGER NULL,
    trash_root_id TEXT NULL REFERENCES folders (id) ON DELETE RESTRICT,
    CHECK (parent_id <> id),
    CHECK (trash_root_id IS NULL OR deleted_at IS NOT NULL)
) STRICT;

CREATE INDEX folders_parent_id_idx ON folders (parent_id);
CREATE INDEX folders_trash_root_id_idx ON folders (trash_root_id);
CREATE INDEX folders_trashed_idx ON folders (deleted_at) WHERE deleted_at IS NOT NULL;

CREATE TABLE maps (
    id TEXT NOT NULL PRIMARY KEY,
    folder_id TEXT NULL REFERENCES folders (id) ON DELETE RESTRICT,
    -- Segunda barreira: a primeira é o MapName do core.
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    name_key TEXT NOT NULL,
    document TEXT NOT NULL,
    schema_version INTEGER NOT NULL CHECK (schema_version >= 1),
    -- Concorrência otimista: salvar com versão velha é recusado, nunca sobrescreve.
    doc_version INTEGER NOT NULL CHECK (doc_version >= 1),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER NULL,
    trash_root_id TEXT NULL REFERENCES folders (id) ON DELETE RESTRICT,
    CHECK (trash_root_id IS NULL OR deleted_at IS NOT NULL)
) STRICT;

CREATE INDEX maps_folder_id_idx ON maps (folder_id);
CREATE INDEX maps_trash_root_id_idx ON maps (trash_root_id);
CREATE INDEX maps_trashed_idx ON maps (deleted_at) WHERE deleted_at IS NOT NULL;

CREATE TABLE tags (
    id TEXT NOT NULL PRIMARY KEY,
    -- Segunda barreira: a primeira é o TagName do core.
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 40),
    -- "Masmorra" e "masmorra" são a mesma tag.
    name_key TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL
) STRICT;

-- Apagar a tag tira a tag dos mapas; apagar o mapa tira as ligações dele.
CREATE TABLE map_tags (
    map_id TEXT NOT NULL REFERENCES maps (id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (map_id, tag_id)
) STRICT;

CREATE INDEX map_tags_tag_id_idx ON map_tags (tag_id);
