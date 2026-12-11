# api

`daidalos-api` (`crates/api`): os tipos de request e response entre o app e o servidor, e os tipos da biblioteca. O servidor hoje só tem `health` e auth: os da biblioteca (`library`, `folders`, `maps`, `tags`, `trash`) são o contrato interno do app (porta `LibraryRepository`) e a base da futura biblioteca compartilhada. Depende só de `serde` e `daidalos-core`.

## Regras

- Um arquivo por área em `crates/api/src/<área>.rs`, registrado como `pub mod <área>;` no `lib.rs`.
- Todo struct de request/response leva `#[serde(deny_unknown_fields)]`; valor com regra própria entra por construtor que valida ou `TryFrom` (a recusa cita o valor e a forma esperada).
- Enums de estado serializam em minúsculas (`#[serde(rename_all = "lowercase")]`).
- Sem regra de negócio, SQL ou tipo do Axum aqui. `serde_json` só em `[dev-dependencies]`, para os testes da forma serializada.
- Unit só para o tipo com forma ou validação própria (o JSON exato e a recusa de campo desconhecido).

## Áreas

| Arquivo | Tipos | Rota |
| ------- | ----- | ---- |
| `health.rs` | `HealthResponse { status: HealthStatus, database: DatabaseStatus }`; `HealthStatus::{Ok, Degraded}`; `DatabaseStatus::{Ok, Unavailable}` | `GET /health` |
| `auth.rs` | `LoginRequest { username, password, remember }` (campos privados, leitura por `username()`, `password()`, `remember()`); `LoginRequestError::{EmptyUsername, UsernameTooLong { length }, EmptyPassword, PasswordTooLong { length }}`; `UserRole::{Admin, User}`; `SessionUser { id: String, username, role }`; `LoginResponse { token, user }`; `MeResponse { user }`; `AuthErrorCode::{InvalidBody, InvalidCredentials, Unauthenticated, RateLimited, Unexpected}`; `AuthErrorBody { code }` | `POST /auth/login`, `POST /auth/logout`, `GET /me` |
| `library.rs` | `UnixMillis(i64)` (`new`, `get`; `Copy + Ord`); `MapId`, `FolderId`, `TagId` (texto, `new`, `as_str`, `Display`); `LibraryErrorCode::{InvalidBody, NotFound, DocVersionConflict, DocumentTooLarge, FolderIntoItself, FolderTooDeep, TagExists, TooManyTags, Unexpected}`; `LibraryErrorBody { code }` | corpo de erro de toda rota abaixo |
| `folders.rs` | `FolderSummary { id, parent_id, name: FolderName, map_count, folder_count }`; `FolderListResponse { folders, root_map_count }`; `CreateFolderRequest { name, parent_id }`; `UpdateFolderRequest` (privado: `new(name, parent_id)`, `name()`, `parent_id()`); `UpdateFolderRequestError::NothingToChange` | `GET /folders`, `POST /folders`, `PATCH /folders/{id}` |
| `maps.rs` (+ `maps/query.rs`, `maps/document.rs`) | `MapPreview { background, grid }` (`MapPreview::of(&MapDocument)`); `TagRef { id, name }`; `MapSummary { id, name: MapName, folder_id, doc_version, created_at, updated_at, tags, preview }`; `MapListResponse { maps }`; `MapResponse { summary, document }`; `CreateMapRequest { name, folder_id }`; `RenameMapRequest { doc_version, name }`; `MoveMapRequest { folder_id }`; `SetMapTagsRequest` (`new(Vec<TagId>)`, `tag_ids()`) e `SetMapTagsRequestError::{TooMany { count }, Repeated { id }}`; `MapListQuery { scope, sort }`, `MapScope::{Folder(Option<FolderId>), Tag, Search}`, `MapSort::{Edited, Name, Created}`, `SearchText` (trim, 1..=120), `MapListQueryError`; `SaveMapDocumentRequest { doc_version, document: MapDocument }` (o documento é o do core, no `schema_version` atual; schema antigo também entra e volta migrado, ver [`core.md`](core.md); `new`; responde `MapSummary` com a versão nova) e `MAX_MAP_DOCUMENT_BYTES` = 8 MiB (teto do contrato antigo, que o banco local não aplica) | `GET /maps`, `POST /maps`, `GET /maps/{id}`, `PATCH /maps/{id}`, `PUT /maps/{id}/folder`, `PUT /maps/{id}/tags`, `PUT /maps/{id}/document` |
| `tags.rs` | `TagSummary { id, name: TagName, map_count }`; `TagListResponse { tags }`; `CreateTagRequest { name }`; `RenameTagRequest { name }` | `GET /tags`, `POST /tags`, `PATCH /tags/{id}` |
| `trash.rs` | `TrashKind::{Map, Folder}` (`as_str`); `TrashItem { kind, id, name, origin, deleted_at, purge_at, preview, contents }`; `TrashContents { maps, folders }`; `TrashListResponse { items }`; `RestoredTo::{Original, Root}`; `RestoreResponse { restored_to }` | `GET /trash`, `POST /trash/{kind}/{id}/restore`, `DELETE /trash/{kind}/{id}`, `DELETE /trash` |

- `HealthResponse::from_database(DatabaseStatus)` deriva o `status`: `ok` só quando o banco responde. Forma: `{"status":"ok","database":"ok"}` ou `{"status":"degraded","database":"unavailable"}`.

- `LoginRequest::new(username, password, remember)` é o único caminho: o JSON entra por `#[serde(try_from = "RawLoginRequest")]` e passa pela mesma validação. `username` perde o espaço das pontas e fica com 1..=64 caracteres; `password` tem 1..=256 caracteres, sem trim (espaço é parte da senha). Tamanho conta `char`, não byte.
- `LoginRequestError` cita o tamanho recebido e a faixa (`"password must have 1..=256 characters, got 257"`), nunca a senha. `Display`/`Error` à mão: o crate não tem `thiserror`.
- Segredo fora do `Debug`: `LoginRequest` mostra `password: "***"` e `LoginResponse` mostra `token: "***"`. O `Serialize` manda os dois normalmente (o app envia a senha; o server devolve o token).
- `SessionUser.id` é texto (o crate não depende de `uuid`). `UserRole` serializa em minúsculas (`"admin"`); `AuthErrorCode` em `SCREAMING_SNAKE_CASE` (`{"code":"RATE_LIMITED"}`). Todo erro do auth tem esse corpo só: sem mensagem livre nem tempo de espera.

## Biblioteca

Sem rota no servidor: o app usa esses tipos como a forma dos pedidos e respostas da porta `LibraryRepository` sobre o banco local; as rotas e os códigos HTTP da tabela são o contrato antigo.

- Datas como `UnixMillis` (milissegundos Unix, número cru no JSON): o crate não depende de `time`. Ids como texto cru (`"m-1"`; o banco local grava UUID v7 e id desconhecido é não encontrado).
- Nomes (`MapName`, `FolderName`, `TagName`) vêm do `daidalos_core::library` e validam na desserialização: o JSON com nome inválido não vira o tipo.
- Todo erro da biblioteca é `LibraryErrorBody { code }` em `SCREAMING_SNAKE_CASE` (`{"code":"DOC_VERSION_CONFLICT"}`), sem mensagem livre, como o do auth.
- `UpdateFolderRequest` distingue três estados de `parent_id`: ausente = não move, `null` = raiz, `"<id>"` = para a pasta. Sem nenhum campo recusa (`update must change name or parent_id`). Só serializa o que muda.
- `SetMapTagsRequest` é o conjunto inteiro: até `MAX_TAGS_PER_MAP` (20) e sem repetidos (`a map can have at most 20 tags, got 21`; `tag_ids must not repeat, got t-1 twice`).
- `TrashItem`: `id` e `name` em texto (mapa ou pasta); `origin` é o nome da pasta de onde saiu (`None` = raiz); `preview` só em mapa e `contents` (todos os níveis) só em pasta. `TrashKind` é também o segmento `{kind}` da rota.

### Query do `GET /maps`

`MapListQuery` é o único lugar que conhece a query string; `to_query_string()` (sem o `?`) escreve e `from_query_pairs(&[(String, String)])` lê os pares já decodificados. Hoje a porta recebe o `MapListQuery` pronto: a forma em texto é do contrato antigo, para a biblioteca compartilhada.

| Escopo | Forma |
| ------ | ----- |
| Raiz | `folder=root&sort=edited` |
| Pasta | `folder=<id>&sort=name` |
| Tag | `tag=<id>&sort=created` |
| Busca | `q=<texto>&sort=edited` (`ruína` → `q=ru%C3%ADna`) |

- Exatamente um de `folder`, `tag`, `q`; `sort` é opcional (padrão `edited`) e aparece no máximo uma vez. O resto recusa com `MapListQueryError` citando o valor: `MissingScope`, `ManyScopes { first, second }`, `RepeatedSort`, `UnknownSort { value }`, `UnknownParam { name }`, `EmptyId { param }` e `Search(SearchTextError)`.
- O valor sai codificado em percentual (só `A-Z a-z 0-9 - . _ ~` passam crus; espaço vira `%20`). Uma pasta cujo id fosse literalmente `root` não teria forma: os ids são UUID.
