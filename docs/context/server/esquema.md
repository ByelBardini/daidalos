# Esquema do Postgres

Migrações em `server/migrations/`, aplicadas no boot (`database::migrate`). Os ids são `uuid` **sem `DEFAULT`**: o server gera UUID v7 (ordenável no tempo, testável por porta). Datas em `timestamptz`.

## `users` — `20261201000000_create_users_and_sessions.sql`

| Coluna | Tipo | Restrição |
| ------ | ---- | --------- |
| `id` | `uuid` | `PRIMARY KEY` |
| `username` | `text` | `NOT NULL`; único sem diferença de maiúscula (índice `users_username_lower_key` em `lower(username)`) |
| `password_hash` | `text` | `NOT NULL` (argon2, quando o login nascer) |
| `role` | `text` | `NOT NULL`, `CHECK (role IN ('admin','user'))` (`users_role_check`) |
| `created_at` | `timestamptz` | `NOT NULL DEFAULT now()` |

- `role` é `text` + `CHECK` em vez de enum do Postgres: vira enum Rust sem tipo custom no SQLx.
- `Mestre` e `mestre` são a mesma conta; o login deve buscar por `lower(username) = lower($1)` para usar o índice.

## `sessions` — mesma migração (+ `persistent` em `20261202000000_add_sessions_persistent.sql`)

| Coluna | Tipo | Restrição |
| ------ | ---- | --------- |
| `id` | `uuid` | `PRIMARY KEY` |
| `user_id` | `uuid` | `NOT NULL REFERENCES users(id) ON DELETE CASCADE` (`sessions_user_id_fkey`); índice `sessions_user_id_idx` |
| `token_hash` | `bytea` | `NOT NULL UNIQUE` (`sessions_token_hash_key`) |
| `expires_at` | `timestamptz` | `NOT NULL` |
| `created_at` | `timestamptz` | `NOT NULL DEFAULT now()` |
| `persistent` | `boolean` | `NOT NULL DEFAULT false` — "Manter conectado": prazo deslizante de 30 dias (`true`) ou 12 h (`false`) |

- O server guarda só o SHA-256 do token (spec §8): vazar a tabela não entrega sessões válidas.
- Apagar o usuário apaga as sessões dele (cascade); o índice em `user_id` serve ao cascade e ao "sair de todas as sessões".
- `persistent` veio numa migração nova porque migração aplicada não se edita; linha gravada sem a coluna vale como sessão de 12 h.

## Biblioteca — `20261203000000_create_library.sql`

Lixeira em todas as tabelas com `deleted_at`: preenchido = na lixeira. `trash_root_id` diz **com qual pasta** o item foi junto (`CHECK (trash_root_id IS NULL OR deleted_at IS NOT NULL)`, `<tabela>_trash_root_requires_deleted_at`); `deleted_at` preenchido e `trash_root_id` nulo = apagado direto, e é o que a lista da lixeira mostra. Restaurar a pasta traz quem aponta para ela.

As FKs entre itens (`parent_id`, `folder_id`, `trash_root_id`) são `ON DELETE RESTRICT`: apagar de vez é ordem explícita do módulo `trash` (mapas, depois pastas das mais fundas para cima, numa transação) — nada some por cascata escondida. Só `owner_id` é `ON DELETE CASCADE`: apagar o usuário leva a biblioteca inteira (provado com pasta aninhada, mapa dentro e mapa na lixeira apontando para a pasta). Os nomes têm `CHECK` de tamanho como segunda barreira (a primeira é `MapName`/`FolderName`/`TagName` do core). A miniatura (`thumbnail_key`) entra com a exportação WebP, numa migração própria.

### `folders`

| Coluna | Tipo | Restrição |
| ------ | ---- | --------- |
| `id` | `uuid` | `PRIMARY KEY`; `CHECK (parent_id <> id)` (`folders_parent_not_self`) |
| `owner_id` | `uuid` | `NOT NULL REFERENCES users ON DELETE CASCADE` |
| `parent_id` | `uuid` | `NULL` (raiz) `REFERENCES folders ON DELETE RESTRICT` (`folders_parent_id_fkey`) |
| `name` | `text` | `NOT NULL`, 1..=80 caracteres (`folders_name_check`) |
| `created_at` | `timestamptz` | `NOT NULL DEFAULT now()` |
| `deleted_at` | `timestamptz` | `NULL` |
| `trash_root_id` | `uuid` | `NULL REFERENCES folders ON DELETE RESTRICT` |

Índices: `folders_owner_deleted_idx (owner_id, deleted_at)`, `folders_parent_id_idx`, `folders_trash_root_id_idx`, parcial `folders_trashed_idx (deleted_at) WHERE deleted_at IS NOT NULL`.

### `maps`

| Coluna | Tipo | Restrição |
| ------ | ---- | --------- |
| `id` | `uuid` | `PRIMARY KEY` |
| `owner_id` | `uuid` | `NOT NULL REFERENCES users ON DELETE CASCADE` |
| `folder_id` | `uuid` | `NULL` (raiz "Biblioteca") `REFERENCES folders ON DELETE RESTRICT` (`maps_folder_id_fkey`) |
| `name` | `text` | `NOT NULL`, 1..=120 caracteres (`maps_name_check`) |
| `document` | `jsonb` | `NOT NULL` (o `MapDocument`) |
| `schema_version` | `integer` | `NOT NULL`, `>= 1` |
| `doc_version` | `bigint` | `NOT NULL DEFAULT 1`, `>= 1` — concorrência otimista (versão velha = `409`) |
| `created_at`, `updated_at` | `timestamptz` | `NOT NULL DEFAULT now()` |
| `deleted_at` | `timestamptz` | `NULL` |
| `trash_root_id` | `uuid` | `NULL REFERENCES folders ON DELETE RESTRICT` (`maps_trash_root_id_fkey`) |

Índices: `maps_owner_deleted_idx (owner_id, deleted_at)`, `maps_folder_id_idx`, `maps_trash_root_id_idx`, parcial `maps_trashed_idx (deleted_at) WHERE deleted_at IS NOT NULL`.

### `tags` e `map_tags`

| Tabela | Coluna | Restrição |
| ------ | ------ | --------- |
| `tags` | `id uuid` | `PRIMARY KEY` |
| `tags` | `owner_id uuid` | `NOT NULL REFERENCES users ON DELETE CASCADE` |
| `tags` | `name text` | `NOT NULL`, 1..=40 caracteres (`tags_name_check`); único por dono sem diferença de maiúscula (`tags_owner_name_lower_key` em `(owner_id, lower(name))`) |
| `tags` | `created_at timestamptz` | `NOT NULL DEFAULT now()` |
| `map_tags` | `map_id uuid` | `REFERENCES maps ON DELETE CASCADE` |
| `map_tags` | `tag_id uuid` | `REFERENCES tags ON DELETE CASCADE`; índice `map_tags_tag_id_idx` |
| `map_tags` | — | `PRIMARY KEY (map_id, tag_id)` |

- A busca de tag pelo nome usa `lower(name) = lower($1)` com o `owner_id` para pegar o índice.
- Apagar a tag tira a tag dos mapas (sem apagar mapa); apagar o mapa tira as ligações dele.
- O índice parcial `WHERE deleted_at IS NOT NULL` serve ao expurgo de 30 dias e à vista da lixeira, que leem só o apagado; `(owner_id, deleted_at)` serve à listagem viva por dono.

## Provas

`server/tests/schema.rs`: papéis `admin`/`user` aceitos, `owner` recusado pelo CHECK, `Mestre`/`mestre` colidem, sessão de usuário inexistente recusada pela FK, cascade apaga as sessões, `token_hash` repetido recusado. `server/tests/sessions.rs`: `persistent` nasce `false` numa linha inserida sem ela. Biblioteca: as quatro tabelas existem; tag `Masmorra`/`masmorra` colide no mesmo dono e passa em donos diferentes; nome vazio ou longo demais recusado (mapa 120, pasta 80, tag 40); `trash_root_id` sem `deleted_at` recusado (mapa e pasta); apagar pasta com mapa, com subpasta ou que é `trash_root_id` de um mapa é recusado pela FK; pasta não é pai de si mesma; apagar o mapa tira as ligações com tags; apagar o usuário leva pastas, mapas, tags e `map_tags`.
