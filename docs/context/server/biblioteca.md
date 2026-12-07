# server — biblioteca

Os módulos da biblioteca de mapas (`server/src/modules/<m>/`). Tabelas em [`esquema.md`](esquema.md#biblioteca); tipos do contrato em [`../api.md`](../api.md#biblioteca); regra da árvore e dos nomes no core ([`../core.md`](../core.md#biblioteca)). Hoje: `folders`, `maps`, `tags` e `trash`.

## Regras comuns

- Toda rota pede `AuthUser`: sem sessão é 401 (`AuthErrorBody` do auth, antes de ler o corpo). O dono é `auth.user_id`, nunca o corpo.
- Toda consulta filtra por `owner_id` **e** `deleted_at IS NULL`. Pasta de outro dono, inexistente, na lixeira ou com id que não é UUID → 404 `NOT_FOUND` (nunca 403).
- Corpo de erro: `LibraryErrorBody { code }`. Corpo fora da forma (JSON inválido, campo desconhecido, nome fora de 1..=80, `PATCH` vazio) → 400 `INVALID_BODY`. Banco ou árvore corrompida → 500 `UNEXPECTED` com `tracing::error!`; recusas → `tracing::info!` com o motivo (id e profundidade).
- Ids no JSON são o UUID em texto (`FolderId::new(uuid.to_string())`); a rota recebe `Path<String>` e o domínio converte (`folder_uuid`, `map_uuid`, `tag_uuid`). Id que não é UUID → 404.
- Datas da API em `UnixMillis` (`maps::unix_millis`, satura em vez de entrar em pânico).

## `/folders` (`server/src/modules/folders/`)

| Rota | Sucesso | Recusas |
| ---- | ------- | ------- |
| `GET /folders` | 200 `FolderListResponse`: as pastas vivas do dono (ordem de criação); `map_count`/`folder_count` contam só os filhos **diretos vivos**; `root_map_count` são os mapas vivos sem pasta | — |
| `POST /folders` `CreateFolderRequest` | 201 `FolderSummary` (contagens 0) | pai não vivo do dono → 404; 17º nível → 422 `FOLDER_TOO_DEEP` |
| `PATCH /folders/{id}` `UpdateFolderRequest` | 200 `FolderSummary` com o nome/pai novos | pasta ou destino não vivo do dono → 404; destino nela mesma ou numa descendente → 422 `FOLDER_INTO_ITSELF`; subárvore passaria de 16 níveis → 422 `FOLDER_TOO_DEEP` |
| `DELETE /folders/{id}` | 204 | não viva do dono (inclusive já na lixeira) → 404 |

- Nomes repetidos entre irmãs são aceitos. Renomear/mover é última escrita vence (sem versão: a pasta não tem documento).
- `PATCH` sem `parent_id` não mexe no pai; `"parent_id": null` move para a raiz.

### Árvore

- `domain.rs`: `LiveFolders::tree()` monta o `FolderTree<Uuid>` do core com as pastas vivas do dono; `check_create(tree, parent)` e `updated(live, folder, request)` (que chama `check_move`) traduzem `FolderMoveError` → `FoldersError`: `UnknownFolder` vira `NotFound`, `IntoItself { folder, target }` e `TooDeep { target, depth }` viram as variantes de mesmo nome. Pai fora da lista ou ciclo vindo do banco é `CorruptTree` (500).
- A checagem lê a árvore e grava depois, sem trava: dois `PATCH` simultâneos que se cruzam podem passar os dois. Aceito por ora (última escrita vence); ver Armadilhas.

### `DELETE` (lixeira da subárvore)

Numa transação (`PgFolderRepository::trash_subtree`):

1. A pasta: `deleted_at = now` (pelo `Clock`) e `trash_root_id = NULL` — ela é a raiz do que foi apagado. 0 linhas → rollback e 404.
2. Cada pasta descendente **viva** (CTE recursiva no próprio banco, dentro da transação): mesmo `deleted_at` e `trash_root_id = id`.
3. Cada mapa vivo da pasta ou dessas descendentes: mesmo `deleted_at` e `trash_root_id = id`.

O que já estava na lixeira antes fica com a marca própria. Restaurar e apagar de vez leem o `trash_root_id` (ver `/trash`).

## Peças

| Arquivo | O que tem |
| ------- | --------- |
| `domain.rs` | `Folder { id, owner_id, parent_id, name: FolderName, created_at }`, `FolderEntry { folder, map_count, folder_count }` (+ `summary()`), `LiveFolders { entries, root_map_count }` (+ `find`, `tree`) |
| `repository.rs` | `trait FolderRepository` (`list_live`, `insert`, `update -> bool`, `trash_subtree -> bool`), futuro em caixa `FolderRepositoryFuture`; `PgFolderRepository`; `FolderRepositoryError::{CorruptRow { id, reason }, Database}` |
| `service.rs` | `FoldersService::new(Arc<dyn FolderRepository>, Arc<dyn IdGenerator>, Arc<dyn Clock>)` com `list`, `create`, `update`, `trash`; testes no `service/tests.rs` |
| `error.rs` | `FoldersError::{InvalidBody { expected, reason }, NotFound { folder }, IntoItself, TooDeep, CorruptTree, Repository}` → status + `LibraryErrorCode` |
| `routes.rs` / `mod.rs` | as quatro rotas; `pub(crate) fn router()`. `modules::folders` é `pub` porque `AppState.folders: Arc<FoldersService>` é público |

## `/maps` (`server/src/modules/maps/`)

| Rota | Sucesso | Recusas |
| ---- | ------- | ------- |
| `GET /maps?…` | 200 `MapListResponse`: mapas **vivos** do dono no escopo, na ordem pedida | query inválida (`MapListQuery::from_query_pairs`) → 400 `INVALID_BODY`; pasta não viva ou tag de outro dono → 404 |
| `POST /maps` `CreateMapRequest` | 201 `MapSummary`: `MapDocument::new(name)` (schema 5, com as camadas "Chão" e "Paredes"), `doc_version` 1, sem tags | pasta não viva do dono → 404 |
| `GET /maps/{id}` | 200 `MapResponse { summary, document }`, documento lido (e migrado) pelo core | não vivo do dono → 404; documento ilegível → 500 `UNEXPECTED` (`CorruptRow` cita o id e o erro do serde) |
| `PATCH /maps/{id}` `RenameMapRequest` | 200 `MapSummary`: coluna `name` e `document.name` mudam juntas, `doc_version + 1`, `updated_at` = agora | não vivo do dono → 404; `doc_version` diferente do banco → 409 `DOC_VERSION_CONFLICT` |
| `PUT /maps/{id}/document` `SaveMapDocumentRequest` | 200 `MapSummary`: documento inteiro trocado, coluna `name` = `document.name`, `doc_version + 1`, `updated_at` = agora (o autosave) | não vivo do dono (outro dono, lixeira) → 404; versão diferente → 409 e nada muda; corpo > `MAX_MAP_DOCUMENT_BYTES` (8 MiB) → 413 `DOCUMENT_TOO_LARGE`; documento que o core recusa → 400 `INVALID_BODY` |
| `PUT /maps/{id}/folder` `MoveMapRequest` | 200 `MapSummary`: só `folder_id` e `updated_at` mudam (documento e versão ficam) | mapa ou destino não vivo do dono → 404 |
| `POST /maps/{id}/duplicate` | 201 `MapSummary`: cópia na mesma pasta, `copy_name` do core no nome e no documento, versão 1, as mesmas tags | não vivo do dono → 404 |
| `DELETE /maps/{id}` | 204: `deleted_at` = agora, `trash_root_id = NULL` (apagado direto) | não vivo do dono (inclusive já na lixeira) → 404 |

- **Escopo** (`ListFilter`): `folder=root` → `folder_id IS NULL`; `folder=<id>` → só o nível imediato; `tag=<id>` → mapas com a tag, de qualquer pasta; `q=<texto>` → biblioteca toda, `m.name ILIKE p` **ou** alguma tag com `t.name ILIKE p`. O padrão vem de `like_pattern`: `%texto%` com `%`, `_` e `\` escapados (`q=100%` não casa tudo).
- **Ordem** (`MapSort`): `edited` (padrão) = `updated_at DESC`; `name` = `lower(name) ASC`; `created` = `created_at DESC`; desempate por `id`. O `ORDER BY` e o filtro saem de `const fn` sobre literais e entram com `sqlx::AssertSqlSafe(format!(…))`.
- **Uma consulta só**: as tags vêm do mesmo `SELECT` em dois `ARRAY(…)` com a mesma ordem (`lower(t.name), t.id`); o `preview` sai do documento. O documento trafega como texto (`document::text` na leitura, `$n::jsonb` na escrita) e o `serde_json` lê/escreve o `MapDocument` (`repository/rows.rs`).
- **Pasta viva no mesmo comando**: `INSERT … SELECT … WHERE $folder IS NULL OR EXISTS (pasta viva do dono)` e o `UPDATE` do mover com a mesma condição; 0 linhas → 404. As tags do `insert` entram por `INSERT INTO map_tags SELECT $map, id FROM tags WHERE owner_id = $dono AND id = ANY($ids)`: tag apagada no meio fica de fora em vez de estourar a FK.

### Documento schema 5 (textura e paredes)

O server não tem regra de pintura: o core valida. A forma leva `fill` e `stroke.paint` como `Paint` (`{"kind":"color","color":"#8a8273"}` ou `{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"}|{"kind":"upload","hash":<64 hex>},"scale":2.0,"fallback":"#8a8273"}`); `stroke` é `{"paint":…,"width":0.1}`. O schema 3 antigo (`"fill":"#rrggbb"`, `stroke{color,width}`) é aceito no PUT e volta no schema 4. Escala fora de 0,25..=8 ou hash que não tem 64 dígitos → 400 `INVALID_BODY`. A camada Paredes (`{"kind":"walls","walls":[{"id","points":[[x,y],…],"closed","thickness","paint","openings":[{"id","kind":"door"|"window","segment","center","width"}]}]}`) também é validada só pelo core: abertura que não cabe no segmento, espessura fora de (0, 1], id de parede ou abertura repetido → 400 `INVALID_BODY`; o schema 4 antigo (só Chão) entra e volta no 5. Sem tabela nem migration de banco. Cobertura: `server/tests/maps_document.rs`, `server/tests/maps_walls.rs` e `service/tests.rs`.

### Renomear e salvar o documento: 404 × 409

`PATCH /maps/{id}` e `PUT /maps/{id}/document` seguem o mesmo caminho (`MapsService::persist_versioned`):

1. `find_live` lê o mapa; `rename_outcome` ou `save_document_outcome(found, request, agora)` (domínio, puro, os dois sobre `versioned_save`) devolve `SaveDocumentOutcome::Missing` (→ 404), `Stale { current }` (→ 409) ou `Saved(map)` com o documento mudado, a versão seguinte e o `updated_at`.
2. `save_versioned(map, esperado)` (`SAVE_VERSIONED`, o único `UPDATE` de documento: nome, documento, schema, versão, `updated_at`) `WHERE id AND owner_id AND deleted_at IS NULL AND doc_version = esperado` (atômico por si).
3. 0 linhas = outra escrita passou entre 1 e 2: relê (`lost_race`) — sumiu → 404, existe → 409 citando as duas versões. Versão velha nunca sobrescreve: mesmo sem a checagem do passo 1, a condição do passo 2 segura (provado por mutação).

### Peças de `maps`

| Arquivo | O que tem |
| ------- | --------- |
| `domain.rs` | `StoredMap { id, owner_id, folder_id, document, doc_version: u64, created_at, updated_at, tags: Vec<MapTag> }` (+ `new`, `summary()`; o nome é o do documento), `MapTag { id, name: TagName }`, `ListFilter::{Root, Folder, Tag, Search}`, `like_pattern`, `SaveDocumentOutcome` + `rename_outcome`/`save_document_outcome`, `duplicate_of`, `unix_millis` |
| `repository.rs` (+ `repository/rows.rs`) | `trait MapRepository` (`folder_is_live`, `tag_exists`, `list`, `find_live`, `insert -> bool`, `save_versioned -> bool`, `move_to(&StoredMap) -> bool`, `trash -> bool`), `MapRepositoryFuture`, `PgMapRepository`, `MapRepositoryError::{CorruptRow { id, reason }, Database}`; `rows.rs`: `MapRow` (`FromRow`), `WrittenMap` |
| `service.rs` | `MapsService::new(Arc<dyn MapRepository>, Arc<dyn IdGenerator>, Arc<dyn Clock>)` com `list`, `create`, `open`, `rename`, `save_document`, `move_to`, `duplicate`, `trash`; testes no `service/tests.rs` (corrida perdida pelo fake `RacingMapRepository`) |
| `error.rs` | `MapsError::{InvalidBody { expected, reason }, NotFound { kind, id }, DocVersionConflict { map, current, got }, DocumentTooLarge { limit }, Repository}` → 400/404/409/413/500 + `LibraryErrorCode` |
| `routes.rs` / `mod.rs` | as oito rotas (o `GET /maps` extrai `Query<Vec<(String, String)>>`); `pub(crate) fn router()`. Só o `PUT …/document` tem `DefaultBodyLimit::max(MAX_MAP_DOCUMENT_BYTES)`; o `JsonRejection` 413 vira `DocumentTooLarge`, o resto `InvalidBody`. `modules::maps` é `pub` (`AppState.maps: Arc<MapsService>`) |

## `/tags` (`server/src/modules/tags/`)

| Rota | Sucesso | Recusas |
| ---- | ------- | ------- |
| `GET /tags` | 200 `TagListResponse`: as tags do dono em ordem de `lower(name), id`; `map_count` conta só os mapas **vivos** | — |
| `POST /tags` `CreateTagRequest` | 201 `TagSummary` (`map_count` 0) | outra tag do dono com o mesmo nome sem caixa → 409 `TAG_EXISTS` |
| `PATCH /tags/{id}` `RenameTagRequest` | 200 `TagSummary` (o `RemoteLibraryRepository::rename_tag` do app lê esse corpo) | tag de outro dono → 404; nome de **outra** tag do dono → 409 `TAG_EXISTS`; trocar só a caixa da própria ("masmorra" → "Masmorra") passa |
| `DELETE /tags/{id}` | 204: apaga a tag; a cascata de `map_tags` a tira dos mapas, mapa nenhum é apagado (o `updated_at` deles fica) | tag de outro dono → 404 |
| `PUT /maps/{id}/tags` `SetMapTagsRequest` | 200 `MapSummary` com as tags novas (ordem `lower(name), id`, a do `/maps`); `doc_version` fica, `updated_at` anda | mapa não vivo do dono (outro dono, lixeira, id não UUID) ou alguma tag de outro dono → 404 e nada muda; mais de 20 ids ou repetido → 400 `INVALID_BODY` (o `SetMapTagsRequest` recusa no extrator) |

- **Colisão sem caixa**: a unicidade é do índice `tags_owner_name_lower_key` (`UNIQUE (owner_id, lower(name))`). O repositório não lê antes: tenta gravar e, se o erro do Postgres cita essa constraint (`domain::is_name_collision`), devolve `TagWrite::NameTaken`, que o `domain::written_entry` traduz em `TagsError::Exists` (409). Qualquer outra violação é 500. Renomear a própria tag só na caixa não viola (mesma linha).
- **`PUT /maps/{id}/tags`** mora no router de `tags` (o `maps` não depende das tags). Numa transação: `SELECT … FOR UPDATE` no mapa vivo do dono (0 linhas → `MapMissing`), `SELECT id FROM tags … FOR SHARE` das tags do dono (menos que o pedido → `TagMissing`; a trava impede a FK estourar se a tag for apagada no meio), `DELETE` das ligações do mapa, `INSERT … unnest($2::uuid[])` e `UPDATE maps SET updated_at`. Depois do commit, o resumo vem do `MapsService::open` (o `TagsService` recebe o `Arc<MapsService>`); um erro dele responde como o `/maps` (`TagsError::Maps`).
- `TOO_MANY_TAGS` existe no `LibraryErrorCode`, mas o server não o emite: o limite de 20 é do tipo da API e cai no 400 do extrator.

### Peças de `tags`

| Arquivo | O que tem |
| ------- | --------- |
| `domain.rs` | `Tag { id, owner_id, name: TagName, created_at }`, `TagEntry { tag, map_count }` (+ `summary()`), `TagWrite::{Saved(TagEntry), NameTaken, Missing}`, `MapTagsChange { owner_id, map_id, tag_ids, at }`, `MapTagsWrite::{Saved, MapMissing, TagMissing}`, `UNIQUE_NAME_INDEX`, `is_name_collision`, `written_entry`, `tag_uuid` (não UUID → 404) |
| `repository.rs` | `trait TagRepository` (`list`, `insert -> TagWrite`, `rename(owner, id, &TagName) -> TagWrite`, `delete -> bool`, `set_map_tags(&MapTagsChange) -> MapTagsWrite`), `TagRepositoryFuture`, `TagRepositoryError::{CorruptRow { id, reason }, Database}`, `PgTagRepository`; lista e renomear usam as mesmas colunas (`TAG_COLUMNS`, contagem só de mapas vivos) |
| `service.rs` | `TagsService::new(Arc<dyn TagRepository>, Arc<MapsService>, Arc<dyn IdGenerator>, Arc<dyn Clock>)` com `list`, `create`, `rename`, `delete`, `set_map_tags`; testes no `service/tests.rs` |
| `error.rs` | `TagsError::{InvalidBody { expected, reason }, NotFound { kind, id }, Exists { name }, Repository, Maps(MapsError)}` → 400/404/409 `TAG_EXISTS`/500; `Maps` delega a resposta ao `MapsError` |
| `routes.rs` / `mod.rs` | as cinco rotas; `pub(crate) fn router()`. `modules::tags` é `pub` (`AppState.tags: Arc<TagsService>`) |

## `/trash` (`server/src/modules/trash/`)

**Item da lixeira** = linha do dono com `deleted_at` preenchido e `trash_root_id IS NULL` (apagado direto). Quem tem `trash_root_id = <pasta>` foi junto com ela: não aparece na lista, não restaura nem apaga sozinho (404) e anda com a pasta.

| Rota | Sucesso | Recusas |
| ---- | ------- | ------- |
| `GET /trash` | 200 `TrashListResponse`: pastas e mapas apagados direto, `deleted_at DESC, id DESC`. Pasta: `contents` conta as linhas com `trash_root_id` = ela (todos os níveis). Mapa: `preview` do documento. `origin` = nome da pasta de origem, viva ou não (`None` = raiz). `purge_at = deleted_at + TRASH_RETENTION` (30 dias) | — |
| `POST /trash/{kind}/{id}/restore` | 200 `RestoreResponse`: `original` ou `root` | fora da lixeira do dono (vivo, levado por pasta, outro dono, id não UUID) → 404 |
| `DELETE /trash/{kind}/{id}` | 204: o item e o que ele levou somem do banco (`map_tags` em cascata) | idem → 404 (inclusive pasta já expurgada) |
| `DELETE /trash` | 204: o mesmo para todos os itens do dono | — |

- `kind` sai do `Path<(TrashKind, String)>`: fora de `map|folder` → 400 `INVALID_BODY` (`TrashError::InvalidPath`).
- **Restaurar** (uma transação, `PgTrashRepository::restore`): `SELECT … FOR UPDATE` do item apagado direto (0 linhas → 404), a pasta de origem (`folder_id`/`parent_id`) está viva? → `domain::restore_target` decide `Original` (viva ou raiz) ou `Root` (morta: na lixeira ou apagada). O item perde o `deleted_at` (e o pai, se `Root`); se é pasta, toda linha com `trash_root_id = id` perde `deleted_at` e `trash_root_id`, mantendo `parent_id`/`folder_id`: a hierarquia volta igual. A pasta restaurada não reconfere os 16 níveis.
- **Apagar de vez** uma pasta (mesma transação para o item; o `DELETE /trash` faz todos numa só): trava a pasta → `DELETE` dos mapas levados → **solta** quem ainda aponta para as pastas da subárvore sem ter ido junto (mapa ou pasta apagado direto antes dela: `folder_id`/`parent_id = NULL`, segue na lixeira com origem raiz) → lê `(id, parent_id)` da subárvore e apaga na ordem de `domain::deletion_order` (mais funda primeiro, pelo `FolderTree` do core), com a raiz por último (as outras a citam no `trash_root_id`). As FKs são `RESTRICT`: qualquer outra ordem estoura.
- O `TrashService` não tem `Clock`: o "agora" do expurgo chega por parâmetro (`purge_expired(now)`), lido do `Clock` pelo laço.

### Expurgo automático

- `TrashService::purge_expired(now) -> Result<PurgeReport { maps, folders }, TrashError>`: `TrashRepository::expired_roots(now - TRASH_RETENTION)` lista os itens apagados direto com `deleted_at <= cutoff` (30 dias exatos já saem) — mapas, depois pastas — e cada um passa por `TrashRepository::purge(owner, kind, id)`, **uma transação por item**, com a mesma ordem do `DELETE /trash/{kind}/{id}`. O relatório conta só os apagados direto (não o que a pasta levou); `purge` → `false` (restaurado entre a lista e a transação) não conta.
- **Sem filtro de dono:** é a única consulta da biblioteca sem `owner_id` — é o housekeeping do server, não atende pedido de usuário, e o `ExpiredTrashItem { owner_id, kind, id }` leva o dono de volta ao `purge`, que filtra por ele.
- **Falha por item:** erro do banco num item vira `tracing::warn!` com `id`, `owner_id` e `kind`, e os outros seguem; só a falha ao listar os vencidos derruba a volta (`TrashError::Repository`).
- `purge.rs`: `spawn_trash_purge(Arc<TrashService>, Arc<dyn Clock>, every) -> JoinHandle<()>` — `tokio::time::interval` com `MissedTickBehavior::Skip`, a primeira volta já no boot; volta com algo apagado loga `info` `purged expired trash items` com `maps` e `folders`; volta que falha loga `error` e a próxima tenta de novo. Intervalo abaixo de 1 s vira 1 s (`interval` entra em pânico com zero). Sem `SystemTime`: o "agora" vem do `Clock`. Subido pelo `main.rs` a cada 1 h (ver [`../server.md`](../server.md)).

### Peças de `trash`

| Arquivo | O que tem |
| ------- | --------- |
| `domain.rs` | `TRASH_RETENTION`, `purge_at`, `TrashEntry { kind, id, name, origin, deleted_at, preview, contents }` (+ `item()`), `RestoreTarget::{Original, Root}` (+ `restored_to()`), `restore_target(origin, origin_is_live)`, `deletion_order(&[(id, pai)])`, `item_uuid` (não UUID → 404) |
| `repository.rs` (+ `rows.rs`, `statements.rs`) | `trait TrashRepository` (`list`, `restore -> Option<RestoreTarget>`, `purge -> bool`, `empty`, `expired_roots(cutoff) -> Vec<ExpiredTrashItem>`), `TrashRepositoryFuture`, `TrashRepositoryError::{CorruptRow { id, reason }, Database}`, `PgTrashRepository`; `rows.rs`: `TrashRow` (o `UNION ALL` de pastas e mapas) → `TrashEntry`; `statements.rs`: o SQL |
| `service.rs` | `TrashService::new(Arc<dyn TrashRepository>)` com `list`, `restore`, `purge`, `empty`, `purge_expired(now)`; `PurgeReport`; testes no `service/tests.rs` |
| `purge.rs` | `spawn_trash_purge` (o laço do expurgo) e os testes do laço com o tempo pausado do Tokio |
| `error.rs` | `TrashError::{InvalidPath { expected, reason }, NotFound { kind, id }, Repository}` → 400/404/500 + `LibraryErrorCode` |
| `routes.rs` / `mod.rs` | as quatro rotas; `pub(crate) fn router()`. `modules::trash` é `pub` (`AppState.trash: Arc<TrashService>`) |

## Testes

- Unit (sem banco): `domain.rs`, `error.rs` e `service/tests.rs` com `InMemoryFolderRepository` (`server/src/test_support.rs`; guarda `StoredFolder { folder, deleted_at, trash_root_id }`, sem mapas: `map_count` e `root_map_count` são 0), `SequentialIds` e `FakeClock`.
- Integração: `server/tests/folders.rs` pelo router real. Apoio em `server/tests/support/mod.rs`: `two_owners(pool, clock) -> TwoOwners { router, token_a, token_b }` (contas `mestre` e `icaro`, já logadas), `json_request(method, uri, token, body)`, `send(router, request) -> Reply { status, body }` e `create_folder(router, token, name, parent) -> id`. O apoio tem `#![allow(dead_code)]`: cada arquivo de `tests/` é um binário que usa só parte dele.
- Mapas nos testes de pasta entram por SQL direto (`INSERT INTO maps … SELECT … FROM users WHERE username = $2`).
- `maps`: unit em `domain.rs`, `error.rs`, `repository/rows.rs` e `service/tests.rs` com `InMemoryMapRepository` (`server/src/test_support/maps.rs`, reexportado por `test_support`; `add_folder(owner, id, viva)`, `add_tag(owner, MapTag)`, `seed(StoredMap)`, `stored() -> Vec<StoredMapRow { map, deleted_at }>`). Integração em `server/tests/maps.rs` (13 cenários, isolamento por dono em todas as rotas) e `server/tests/maps_document.rs` (8 cenários do `PUT …/document`, com 8 MiB + 1 byte → 413 e 8 MiB exatos → 200); o apoio ganhou `create_map(router, token, name, folder) -> id`; tags entram por SQL direto nesse arquivo.
- `trash`: unit em `domain.rs`, `error.rs`, `repository/rows.rs` e `service/tests.rs` com `InMemoryTrashRepository` (`server/src/test_support/trash.rs`: `add_folder(TrashFolderRow)`, `add_map(TrashMapRow)`, `folders()`, `maps()`). Integração em `server/tests/trash.rs` (10 cenários: ordem, contagem e prazo; restaurar pasta e órfão; apagar de vez com subpastas, mapas, `map_tags` e o apagado-antes que fica solto; apagar duas vezes; esvaziar; isolamento por dono; vivo é 404; `kind` desconhecido 400; 401). Itens vão à lixeira pelas rotas `DELETE /folders|maps/{id}`, com o relógio andando um minuto por vez.
- Expurgo: unit em `service/tests.rs` (`FakeClock` em 1 jan 2027: 30 dias exatos sai, 29 fica, de qualquer dono; `BrokenItemTrashRepository` falha num item e o outro sai) e em `purge.rs` (`#[tokio::test(start_paused = true)]` com um `CountingTrashRepository`: 1 volta no boot, nenhuma em 3599 s, a 2ª em 3600 s; o `cutoff` vem do `Clock`; intervalo zero não derruba a tarefa — o `server/Cargo.toml` tem `tokio` com `test-util` em `[dev-dependencies]` para isso). Integração em `server/tests/trash_purge.rs` (A e B com 31 dias e A com 10: as velhas somem com subpasta, mapas e `map_tags`, a de 10 fica; a segunda volta não acha nada); o serviço é montado direto sobre o `PgTrashRepository`.
- `tags`: unit em `domain.rs`, `error.rs`, `repository.rs` (linha → `TagEntry`) e `service/tests.rs` com `InMemoryTagRepository` (`server/src/test_support/tags.rs`: `add_map(owner, id, vivo)`, `links() -> Vec<(mapa, tag)>`, `touched() -> Vec<(mapa, at)>`; colisão pelo `folded`) e um `MapsService` sobre o `InMemoryMapRepository` com o mesmo mapa. Integração em `server/tests/tags.rs` (11 cenários: contagem, `PUT` que substitui e anda o `updated_at`, 409 sem caixa, renomear, `DELETE` que mantém o mapa, `GET /maps?tag=`, mapa na lixeira, isolamento por dono, ids e corpos recusados, 401); o apoio ganhou `create_tag(router, token, name) -> id`.

## Armadilhas

- O SQLx 0.9 só aceita `&'static str` em `sqlx::query`: SQL montado com `format!` não compila direto. Para escolher entre consultas, `match` sobre `const`/literais; para juntar pedaços fixos (filtro e `ORDER BY` do `GET /maps`), `sqlx::AssertSqlSafe(format!(…))` — só com pedaços `&'static str`, nunca texto do pedido (esse vai por `bind`).
- O `serde_json` é dependência normal do server desde o `maps` (o documento jsonb é lido e escrito como texto); o SQLx não tem a feature `json`.
- Executar várias instruções na mesma transação: a função recebe `&mut PgConnection` e é chamada com `&mut transaction` (o `Transaction` faz deref; `&mut *transaction` o Clippy recusa).
- Corrida de dois `PATCH` cruzados (A para dentro de B e B para dentro de A) pode gravar um ciclo; o `GET` não sofre (não monta a árvore), mas `POST`/`PATCH` desse dono passam a responder 500 `CorruptTree`. Se acontecer, a correção é travar as pastas do dono na transação (`SELECT … FOR UPDATE`) antes de checar.
- Tag com nome repetido: não conferir antes de gravar (corrida); deixar o índice `tags_owner_name_lower_key` recusar e traduzir pela constraint do `DatabaseError` (`is_name_collision`). Mudar o nome do índice na migração quebra o 409 em silêncio (vira 500): o teste `same_name_in_another_case_is_409` pega.
- Apagar de vez uma pasta com um mapa (ou pasta) apagado direto **antes** dela ainda apontando para a subárvore: o `RESTRICT` de `folder_id`/`parent_id` estoura. O `DETACH_*` solta esses itens na raiz antes do `DELETE` (eles seguem na lixeira, com `origin` nula e restauram como `original` na raiz); o teste `purging_the_folder_takes_subfolders_maps_and_tags` pega a falta.
