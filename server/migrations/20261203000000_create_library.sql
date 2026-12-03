-- Biblioteca de mapas (spec §6, §8): pastas, mapas, tags e a ligação mapa ↔ tag.
-- Os ids não têm DEFAULT: o server gera UUID v7. A miniatura (thumbnail_key) entra
-- com a exportação WebP, numa migração própria.
--
-- Lixeira: deleted_at preenchido = está na lixeira. trash_root_id diz com qual pasta
-- o item foi junto; NULL com deleted_at preenchido = apagado direto, e é o que a
-- lista da lixeira mostra. Restaurar a pasta traz de volta quem aponta para ela.
--
-- As FKs entre itens da biblioteca são RESTRICT: apagar de vez é ordem explícita do
-- módulo trash (mapas e depois pastas, das mais fundas para cima, numa transação).
-- Nada some por cascata escondida. Só o dono leva tudo junto (ON DELETE CASCADE).

CREATE TABLE folders (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    parent_id uuid NULL REFERENCES folders (id) ON DELETE RESTRICT,
    -- Segunda barreira: a primeira é o FolderName do core.
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    created_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL,
    trash_root_id uuid NULL REFERENCES folders (id) ON DELETE RESTRICT,
    CONSTRAINT folders_parent_not_self CHECK (parent_id <> id),
    CONSTRAINT folders_trash_root_requires_deleted_at
        CHECK (trash_root_id IS NULL OR deleted_at IS NOT NULL)
);

CREATE INDEX folders_owner_deleted_idx ON folders (owner_id, deleted_at);
CREATE INDEX folders_parent_id_idx ON folders (parent_id);
CREATE INDEX folders_trash_root_id_idx ON folders (trash_root_id);
-- O expurgo de 30 dias e a vista da lixeira leem só o que está apagado.
CREATE INDEX folders_trashed_idx ON folders (deleted_at) WHERE deleted_at IS NOT NULL;

CREATE TABLE maps (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    folder_id uuid NULL REFERENCES folders (id) ON DELETE RESTRICT,
    -- Segunda barreira: a primeira é o MapName do core.
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 120),
    document jsonb NOT NULL,
    schema_version integer NOT NULL CHECK (schema_version >= 1),
    -- Concorrência otimista: salvar com versão velha é 409, nunca sobrescreve.
    doc_version bigint NOT NULL DEFAULT 1 CHECK (doc_version >= 1),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL,
    trash_root_id uuid NULL REFERENCES folders (id) ON DELETE RESTRICT,
    CONSTRAINT maps_trash_root_requires_deleted_at
        CHECK (trash_root_id IS NULL OR deleted_at IS NOT NULL)
);

CREATE INDEX maps_owner_deleted_idx ON maps (owner_id, deleted_at);
CREATE INDEX maps_folder_id_idx ON maps (folder_id);
CREATE INDEX maps_trash_root_id_idx ON maps (trash_root_id);
-- O expurgo de 30 dias e a vista da lixeira leem só o que está apagado.
CREATE INDEX maps_trashed_idx ON maps (deleted_at) WHERE deleted_at IS NOT NULL;

CREATE TABLE tags (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- Segunda barreira: a primeira é o TagName do core.
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 40),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- "Masmorra" e "masmorra" são a mesma tag do mesmo dono; outro dono tem as suas.
CREATE UNIQUE INDEX tags_owner_name_lower_key ON tags (owner_id, lower(name));

-- Apagar a tag tira a tag dos mapas; apagar o mapa tira as ligações dele.
CREATE TABLE map_tags (
    map_id uuid NOT NULL REFERENCES maps (id) ON DELETE CASCADE,
    tag_id uuid NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (map_id, tag_id)
);

CREATE INDEX map_tags_tag_id_idx ON map_tags (tag_id);
