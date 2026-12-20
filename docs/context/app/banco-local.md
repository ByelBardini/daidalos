# app — banco local da biblioteca (SQLite)

Índice: [`../app.md`](../app.md). `app/src/services/local_library/`, o único lugar do app que importa `sqlx` (feature `sqlite-bundled`; `postgres` e `tls-rustls` são declaradas só pelo server). É onde o app guarda tudo: o `LocalLibraryOpener` (`opener.rs`) abre o banco, roda o expurgo uma vez, apaga as miniaturas sem mapa e entrega o repositório ao `LibraryBoot` ([`../app.md`](../app.md)).

## A porta (`repository.rs`)

- `LocalLibraryRepository` implementa o `LibraryRepository` inteiro entregando cada método ao store (`LocalMaps`, `LocalFolders`, `LocalTags`, `LocalTrash`), sem regra própria.
- `new(database, ids, clock)` sobre um banco aberto; o `LocalLibraryOpener::in_data_dir(ids, clock, thumbnails)` abre `library_path(data_base())` e falha com `LibraryFailure::Storage` quando o sistema não informa a pasta.
- `purge_expired(now)` não é da porta: quem monta o app chama no tipo concreto, antes de embrulhar em `Arc<dyn LibraryRepository>`.
- Depois do expurgo, o opener chama `ThumbnailStore::keep_only` com os ids de todos os mapas do banco, vivos e na lixeira (`LocalMaps::all_ids`, pelo `map_ids` do repositório, também fora da porta). Falha na leitura dos ids (nada é apagado) ou no store vira `warn` e a biblioteca abre.

## Arquivo e abertura (`database.rs`)

- Caminho: `library_path(data_dir)` = `<base>/.daidalos/library.db` (em produção a base é o perfil, `services::data_base()`; quem chama passa a base). Todos os stores usam a mesma base e `APP_FOLDER`.
- **Fora do `AppData` de propósito** (`services/data_folder.rs`): o Windows dá aos programas abertos por um app da loja (o Claude desktop, e o `--mcp` com ele) uma cópia privada do `AppData`. `migrate_data_folder(%APPDATA%, perfil)` copia os dados antigos quando há `library.db` lá e nenhum na pasta nova; o banco chega por último e a pasta antiga fica como reserva. Só o app com janela migra (`main::move_old_data`); se falhar, a biblioteca não abre e a cópia roda de novo na próxima vez.
- `LocalDatabase::open(path)` cria a pasta e o arquivo, liga WAL, `foreign_keys` e `busy_timeout` de 5 s e aplica `app/migrations/`. `close()` solta o arquivo. `Clone` divide o mesmo pool.
- `change_stamp()` da porta é o `PRAGMA data_version` (`LocalDatabase::data_version`): muda só quando outra conexão (outro processo) grava. Depende de a conexão única nunca ser reciclada.
- **Uma conexão só** (`max_connections(1)`): não pegue uma segunda com uma transação aberta, que a chamada espera a primeira até o tempo limite do pool e falha. Escrita que lê antes usa `write()` (`BEGIN IMMEDIATE`).
- Banco que já existe é conferido por uma conexão só de leitura, antes de qualquer escrita: migração que o app não conhece → `NewerThanApp { path, found, latest }` e o arquivo fica intacto; migração pendente → cópia `library.db.bak` (`VACUUM INTO` num `.bak.part` renomeado) antes de aplicar. Só há uma cópia: a da última migração.
- `LocalDatabaseError`: `NoDataDir` (o único sem caminho), `Directory`, `NewerThanApp`, `Open` (arquivo que não é SQLite), `Backup`, `Migrate`; os demais citam o caminho.
- Migração nova: `app/migrations/<AAAAMMDDhhmmss>_<nome>.sql`, só `up`, nunca editar uma já distribuída. O `.gitattributes` fixa `eol=lf` nelas (o checksum é dos bytes). Sem `build.rs`: depois de **criar** um arquivo de migração, `cargo clean -p daidalos-app` se o teste não o enxergar.

## Esquema (`20261210000000_create_library.sql`)

- Tabelas `STRICT`: `folders(id, parent_id, name, created_at, deleted_at, trash_root_id)`, `maps(id, folder_id, name, name_key, document, schema_version, doc_version, created_at, updated_at, deleted_at, trash_root_id)`, `tags(id, name, name_key UNIQUE, created_at)`, `map_tags(map_id, tag_id)`.
- Não há `owner_id`. Ids são texto (UUID v7 do `IdSource`: `map_id`, `folder_id`, `tag_id`); datas são milissegundos Unix do `WallClock`; o documento é JSON em texto.
- `name_key` é o nome em minúsculas calculado no Rust: o `lower()` do SQLite só conhece ASCII. Busca, ordem por nome e unicidade de tag passam por ele.
- Lixeira como no server: `deleted_at` preenchido; `trash_root_id` = a pasta com que o item foi junto (`NULL` = apagado direto).

## Mapas (`maps.rs`, `map_row.rs`)

- `LocalMaps::new(database, ids, clock)`: `create`, `open`, `rename`, `save_document`, `move_to`, `duplicate`, `trash`, `all_ids` (os da lixeira inclusive); tipos de `daidalos_api::maps`, falhas em `LibraryFailure`.
- Só mapa vivo existe: id desconhecido ou na lixeira → `NotFound`; pasta de destino que não está viva → `NotFound`.
- `rename` e `save_document` exigem a `doc_version` atual (`VersionConflict`); `move_to` não mexe nela. `duplicate` fica na mesma pasta, com as mesmas tags, nome pelo `copy_name`, versão 1.
- Documento de `schema_version` anterior abre migrado pelo core; ilegível → `Storage` com `tracing::error!` (erro de banco também).
- O documento não tem teto de tamanho.

## Pastas (`folders.rs`)

- `LocalFolders::new(database, ids, clock)`: `list` (da mais antiga para a mais nova; contagens só de filhos diretos vivos, e `root_map_count`), `create`, `update` (renomear e/ou mover), `trash`.
- Ciclo e 16 níveis pelo `FolderTree` do core: `FolderIntoItself`, `FolderTooDeep`.
- `trash` leva a pasta, as descendentes vivas e os mapas delas numa transação, com `trash_root_id` na pasta; o que já estava na lixeira continua item próprio.

## Lista e busca (`listing.rs`)

- `LocalMaps::list(&MapListQuery)`: só mapas vivos; pasta (nível imediato) ou raiz, tag, ou busca na biblioteca toda. Pasta que não está viva e tag desconhecida → `NotFound`.
- Busca: parte do nome do mapa ou de uma tag, por `instr` sobre o `name_key` com o texto em minúsculas (`%` e `_` são texto comum). Ignora caixa, **não** acento (como o server).
- Ordem: `Edited` e `Created` pelo SQL, mais recente primeiro; `Name` reordena no Rust sem caixa nem acento (o SQLite compara bytes). Desempate por id.

## Tags (`tags.rs`)

- `LocalTags::new(database, ids, clock)`: `list` (por `name_key`, contando só mapas vivos), `create`, `rename`, `delete` (a cascata tira dos mapas), `set_map_tags`.
- Nome repetido com outra caixa → `TagExists` (índice único de `name_key`).
- `set_map_tags` troca o conjunto e atualiza `updated_at`, sem mudar `doc_version`; tag ou mapa vivo desconhecido → `NotFound` e nada muda. O limite de 20 é do `SetMapTagsRequest`.

## Lixeira (`trash.rs`, `trash/statements.rs`)

- `LocalTrash::new(database)`: `list` (do apagado mais recente ao mais antigo; `purge_at` = `deleted_at` + 30 dias; pasta com `contents`, mapa com `preview`), `restore`, `purge`, `empty` (uma transação), `purge_expired(now)`.
- Só o item apagado direto existe para `restore` e `purge`; o levado por uma pasta → `NotFound`. Origem que não está viva → volta para a raiz (`RestoredTo::Root`).
- Apagar pasta de vez: mapas levados, depois solta na raiz quem ainda aponta para a subárvore (itens apagados antes dela) e apaga da pasta mais funda para cima (FKs `RESTRICT`).
- `purge_expired(now)` apaga o que tem 30 dias ou mais e devolve `PurgeReport { maps, folders }`; um item que falha vai para o log e os outros seguem.

## Testes

Unit no próprio módulo (`*/tests.rs`), com `fixtures.rs`: banco em memória (`LocalDatabase::in_memory`), `FixedWallClock`, `SequentialIdSource` e `ScratchDir` para os que precisam de arquivo.
