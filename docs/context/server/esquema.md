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

## Biblioteca (removida) — `20261210000000_drop_library.sql`

`20261203000000_create_library.sql` criou `folders`, `maps`, `tags` e `map_tags`; ela já foi aplicada em bancos de dev e por isso continua no repositório. A `20261210000000_drop_library.sql` apaga as quatro tabelas (`map_tags`, `tags`, `maps`, `folders`, na ordem das FKs), **com os dados**: a biblioteca mora no banco local do app ([`../app/banco-local.md`](../app/banco-local.md)). Depois das migrações o banco só tem `users` e `sessions`.

## Provas

`server/tests/schema.rs`: papéis `admin`/`user` aceitos, `owner` recusado pelo CHECK, `Mestre`/`mestre` colidem, sessão de usuário inexistente recusada pela FK, cascade apaga as sessões, `token_hash` repetido recusado. `server/tests/sessions.rs`: `persistent` nasce `false` numa linha inserida sem ela. `server/tests/schema.rs` prova também que depois das migrações só existem essas duas tabelas e que `GET /maps` com sessão válida é `404`.
