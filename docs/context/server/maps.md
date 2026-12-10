# server — mapas

O módulo `maps` (`server/src/modules/maps/`): listar, criar, abrir, renomear, salvar o documento, mover, duplicar e apagar. Regras comuns da biblioteca (dono, 404, corpo de erro, ids e datas) e armadilhas: [`biblioteca.md`](biblioteca.md). Hub: [`../server.md`](../server.md).

## `/maps` (`server/src/modules/maps/`)

| Rota | Sucesso | Recusas |
| ---- | ------- | ------- |
| `GET /maps?…` | 200 `MapListResponse`: mapas **vivos** do dono no escopo, na ordem pedida | query inválida (`MapListQuery::from_query_pairs`) → 400 `INVALID_BODY`; pasta não viva ou tag de outro dono → 404 |
| `POST /maps` `CreateMapRequest` | 201 `MapSummary`: `MapDocument::new(name)` (schema 8, iluminação desligada, camadas "Chão", "Paredes", "Objetos" e "Iluminação"), `doc_version` 1, sem tags | pasta não viva do dono → 404 |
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

### Documento schema 8 (textura, pintura, paredes, objetos, luz)

O server não tem regra de documento: o core valida e a recusa é 400 `INVALID_BODY`, sem gravar. Formas em [`../core/documento.md`](../core/documento.md) e [`../core/objetos.md`](../core/objetos.md).

- **Pintura** (`fill`, `stroke.paint`): recusa escala de textura fora de 0,25..=8 e hash sem 64 dígitos.
- **Chão pintado** (traço, células, `erasures`): recusa largura fora de 0,25..=10, desfoque fora de 0..=1, traço sem ponto e célula repetida ([`../core/pintura.md`](../core/pintura.md)).
- **Paredes**: recusa abertura que não cabe no segmento, espessura fora de (0, 1] e id de parede ou abertura repetido.
- **Objetos**: recusa valor fora da faixa (ex.: escala 11) e id repetido; o hash do importado não é conferido contra arquivo (o upload é só local).
- **Iluminação**: recusa faixa (ex.: raio 41) e id repetido.
- Schema antigo é aceito no PUT e lido do banco: volta no 8, sem ganhar camada. Sem tabela nem migration de banco.
- Cobertura: `server/tests/{maps_document,maps_walls,maps_objects,maps_lighting,maps_painting}.rs` e `service/tests.rs`.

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

## Testes

- `maps`: unit em `domain.rs`, `error.rs`, `repository/rows.rs` e `service/tests.rs` com `InMemoryMapRepository` (`server/src/test_support/maps.rs`, reexportado por `test_support`; `add_folder(owner, id, viva)`, `add_tag(owner, MapTag)`, `seed(StoredMap)`, `stored() -> Vec<StoredMapRow { map, deleted_at }>`). Integração em `server/tests/maps.rs` (13 cenários, isolamento por dono em todas as rotas) e `server/tests/maps_document.rs` (8 cenários do `PUT …/document`, com 8 MiB + 1 byte → 413 e 8 MiB exatos → 200); o apoio ganhou `create_map(router, token, name, folder) -> id`; tags entram por SQL direto nesse arquivo.
