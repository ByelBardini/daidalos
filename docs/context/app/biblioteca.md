# app — biblioteca: repositório, relógio, estado, driver, telas e fakes

Índice: [`../app.md`](../app.md). As portas ficam em `app/src/services/` (`daidalos_app::services`); o estado e o driver, em `app/src/state/` (`daidalos_app::state`). Os dados ficam no computador: o banco local (SQLite) está em [`banco-local.md`](banco-local.md); os tipos que a porta recebe e devolve são os do `daidalos_api` ([`../api.md`](../api.md)).

## `LibraryRepository` (`library_repository.rs`)

- `trait LibraryRepository: Send + Sync`; todo método devolve `LibraryFuture<'_, T>` (`Pin<Box<dyn Future<Output = Result<T, LibraryFailure>> + Send>>`), para caber em `Arc<dyn LibraryRepository>`. A implementação do app é o `LocalLibraryRepository` ([`banco-local.md`](banco-local.md)).

| Método | Devolve |
| ------ | ------- |
| `list_maps(&MapListQuery)` | `MapListResponse` |
| `create_map(&CreateMapRequest)` | `MapSummary` |
| `get_map(&MapId)` | `MapResponse` |
| `rename_map(&MapId, &RenameMapRequest)` | `MapSummary` |
| `save_map_document(&MapId, &SaveMapDocumentRequest)` | `MapSummary` (`doc_version` novo); chamado só pelo `MapSaveDriver` do autosave ([`../editor/salvamento.md`](../editor/salvamento.md)) |
| `move_map(&MapId, &MoveMapRequest)` | `MapSummary` |
| `duplicate_map(&MapId)` | `MapSummary` |
| `trash_map(&MapId)` | `()` |
| `list_folders()` | `FolderListResponse` |
| `create_folder(&CreateFolderRequest)` | `FolderSummary` |
| `update_folder(&FolderId, &UpdateFolderRequest)` | `FolderSummary` |
| `trash_folder(&FolderId)` | `()` |
| `list_tags()` | `TagListResponse` |
| `create_tag(&CreateTagRequest)` | `TagSummary` |
| `rename_tag(&TagId, &RenameTagRequest)` | `TagSummary` |
| `delete_tag(&TagId)` | `()` |
| `set_map_tags(&MapId, &SetMapTagsRequest)` | `MapSummary` |
| `list_trash()` | `TrashListResponse` |
| `restore(TrashKind, &str)` | `RestoreResponse` |
| `purge(TrashKind, &str)` / `empty_trash()` | `()` |

- `LibraryFailure` (`Copy`, `thiserror`): `NotFound`, `VersionConflict` (o `doc_version` mudou: outra janela gravou), `TagExists`, `FolderIntoItself`, `FolderTooDeep`, `Storage` (o `library.db` não abre, não lê ou não grava, ou uma linha está corrompida) e `Unexpected` (o pedido não se monta).
- `trait LibraryOpener: Send + Sync { fn open(&self) -> LibraryFuture<'_, Arc<dyn LibraryRepository>>; }`: abrir a biblioteca. `LocalLibraryOpener::{in_data_dir(ids, clock), under(data_dir, ids, clock)}` abre o `library.db` e roda `purge_expired(clock.now())` uma vez (expurgo que falha vira `warn` e não impede o uso). Sem pasta de dados ou banco que não abre → `Storage`; o arquivo nunca é apagado.

## `WallClock` (`wall_clock.rs`)

- `trait WallClock: Send + Sync { fn now(&self) -> UnixMillis; fn offset(&self) -> UtcOffset; }`. `SystemWallClock` é o único `SystemTime` do app (relógio antes de 1970 → 0; acima de `i64` → `i64::MAX`, sem pânico) e o único lugar que usa o crate `time` (feature `local-offset`): `offset()` relê o fuso da máquina a cada chamada (horário de verão); ilegível ou fora de ±14 h → `tracing::warn!` e UTC.

## Estado da biblioteca (`state/library.rs`, `state/library/navigation.rs`)

Máquina pura: sem async, I/O nem relógio, e sem texto (o de cada aviso e rótulo vem do Fluent da tela).

- `LibraryPlace::{Folder(Option<FolderId>) (None = raiz, o padrão), Tag(TagId), Search(SearchText), Trash}`; `map_query(sort)` monta o `MapListQuery` (a lixeira não tem: lê `list_trash`).
- `LibraryView { place, sort, load, folders, tags, maps, trash, notice, before_search }` (campos públicos; `Default` = raiz, `Edited`, `Loading`). `LoadState::{Loading, Ready, Failed(LibraryFailure)}`.
- Cada transição devolve `LibraryTransition = (LibraryView, Vec<LibraryEffect>)`; o único efeito é `Fetch(FetchRequest { place, sort })`: ler pastas, tags e a lista do lugar.

| Transição | Vista seguinte | Efeito |
| --------- | -------------- | ------ |
| `go_to(place)` | `Loading`, aviso some; entrar na busca guarda o lugar em `before_search` | `Fetch` |
| `set_sort(sort)` / `retry()` | `Loading` | `Fetch` |
| `search(text)` | texto válido → `go_to(Search)`; em branco dentro da busca → `go_to(before_search)`; em branco fora dela ou longo demais → nada | o do `go_to` |
| `on_fetched(request, Ok(LibraryContents))` | `Ready` com pastas, tags e `maps` ou `trash` (`LibraryListing`); o aviso fica | — |
| `on_fetched(request, Err(f))` | `Failed(f)` | — |
| `on_fetched` de um `request` que não é o aberto | nada (resposta atrasada de outro lugar) | — |
| `on_action_done(action, Ok(Done))` | aviso some | `Fetch` (a área fica `Ready` enquanto relê) |
| `on_action_done(action, Ok(RestoredToRoot { name, origin }))` | `notice = RestoredToRoot` | `Fetch` |
| `on_action_done(action, Err(VersionConflict))` | `notice = VersionConflict` | `Fetch` (o nome certo aparece) |
| `on_action_done(action, Err(f))` | `notice = ActionFailed { action, failure: f }`, a grade não muda | — |

- `LibraryAction` (13 variantes: `CreateMap`, `RenameMap`, `MoveItem`, `DuplicateMap`, `TrashItem`, `CreateFolder`, `RenameFolder`, `SetTags`, `RenameTag`, `DeleteTag`, `Restore`, `Purge`, `EmptyTrash`) diz qual ação falhou. `LibraryNotice::{ActionFailed { action, failure }, RestoredToRoot { name, origin }, VersionConflict}`.
- `current_folder()`: a pasta aberta (onde nascem o mapa e a pasta novos); fora de uma pasta, `None`.
- Derivados (`navigation.rs`), todos da vista:
  - `breadcrumb(&view) -> Vec<Crumb { label: CrumbLabel, place }>`: "Biblioteca" (`CrumbLabel::Library`) e depois as pastas até a aberta, ou a tag, a busca ou a lixeira. `folder_path(&view, Option<&FolderId>)` é o mesmo caminho para qualquer pasta (o "em <pasta>" da busca e da tag); pasta desconhecida → só a raiz.
  - `subfolders(&view)`: as filhas da pasta aberta, na ordem da biblioteca.
  - `move_targets(&view, &LibraryItem) -> Vec<MoveTarget { folder, name, depth, enabled }>`: a raiz (`folder: None`, `depth` 0) e as pastas em pré-ordem. Desabilita onde o item já está e o que o `FolderTree::check_move` do core recusa (a pasta nela mesma ou numa descendente, fundo demais). Mapa vai a qualquer pasta menos a dele. Item fora da vista ou árvore inconsistente → vazio.
  - `can_drop(&view, &dragged, Option<&FolderId>)`: a mesma regra; destino desconhecido → `false`.
  - `LibraryItem::{Map(MapId), Folder(FolderId)}`. A árvore do core pede id `Copy`: o `FolderIndex` interno usa a posição na lista de pastas.

## `LibraryDriver` (`state/library_driver.rs`)

- `LibraryDriver::new(Arc<dyn LibraryRepository>, Signal<LibraryView>)`, `Clone`; não é `Send` (rode com o `spawn` do Dioxus).
- Navegação: `open(place)`, `set_sort(sort)`, `search(&str)`, `retry()`. A leitura é `list_folders` → `list_tags` → `list_maps(query)` ou `list_trash`, em sequência.
- Ações (todas devolvem `Result<_, LibraryFailure>`, e a falha já virou aviso): `create_map(MapName) -> MapId` (na pasta aberta; o id é para a tela abrir o editor), `rename_map(&MapId, doc_version, MapName)`, `move_item(&LibraryItem, Option<FolderId>)` (mapa → `move_map`; pasta → `update_folder` com só o `parent_id`), `duplicate(&MapId)`, `trash_item(&LibraryItem)`, `create_folder(FolderName)` (dentro da pasta aberta), `rename_folder(&FolderId, FolderName)`, `set_tags(&MapId, &[TagName])`, `rename_tag(&TagId, TagName)`, `delete_tag(&TagId)`, `restore(&TrashItem)`, `purge(&TrashItem)`, `empty_trash()`.
- `set_tags` tira os nomes repetidos (pelo `folded`), usa o id das tags que a vista já tem, cria as novas por `create_tag` e manda o `set_map_tags` com todos os ids. Um `TagExists` no criar (outra janela criou) relê `list_tags` e usa a existente.
- `restore` com `restored_to: Root` → `RestoredToRoot` com o `name` e o `origin` do `TrashItem`.
- Apagar a tag aberta ou mandar à lixeira a pasta aberta → `open(Folder(None))` em vez de reler um lugar que sumiu.

## Tela (`app/src/routes/library/`, `daidalos_app::routes::library`)

Guiada só pela `LibraryView`; a rota `/` é a `LibraryRoute` (abaixo). Todo texto no `pt-BR/library.ftl` (chaves `library-*`).

- `LibraryScreen { view, now: UnixMillis, on: LibraryEvents, offset: UtcOffset (padrão UTC) }` → `div.library-frame` com `LibraryBar`, `SidePanel` e `main.library-main` (`aria-busy` carregando), mais a `ExportStrip` na última linha. `LibraryEvents` (`Copy`) é um struct de `EventHandler`: `open_place`, `search` (a cada digitação; texto vazio = limpar), `sort`, `open_map`, `create(NewItemRequest)`, `rename(RenameRequest)`, `move_item(MoveRequest)`, `duplicate_map(MapId)`, `trash_item(LibraryItem)`, `set_tags(SetTagsRequest)`, `rename_tag(RenameTagRequest)`, `delete_tag(TagId)`, `restore(TrashItem)`, `purge(TrashItem)`, `empty_trash`, `retry`. As ações chegam validadas (nomes do core), uma por chamada do `LibraryDriver`; menu, renomear, diálogos e arraste são estado local da tela (ver "Ações da tela").
- `LibraryBar` (`library_bar.rs`): a `title-bar` do editor sem desfazer/refazer; o caminho é o `breadcrumb` (cada nível antes do último é `a` que chama `open_place`; busca = "Busca “texto”"), depois `WindowDragRegion`, `span.title-bar__version` ("versão x.y.z", o `CARGO_PKG_VERSION`) e os `WindowControls`.
- `SidePanel` (`side_panel.rs`): árvore `role="tree"` com a raiz "Biblioteca" (`root_map_count`) e as pastas em pré-ordem (`--depth`, `aria-level`, `aria-expanded` só com filhas, `aria-current="page"` na aberta). O caminho até a pasta aberta fica aberto sozinho; o resto, fechado até alguém abrir (seta ou →). Teclado pelo `aria-activedescendant` (o foco fica na lista): ↑/↓ andam, → abre, ← fecha, Enter abre o lugar. Tags com contagem (`role="link"`, clique e Enter) ou "As tags aparecem aqui quando você marcar um mapa."; Lixeira embaixo (contagem só dentro dela). Nome em `span.side-item__name` numa linha, cortado com "…", nome inteiro no `title`.
- Área (`mod.rs`): cabeçalho (título = pasta, "Biblioteca", a tag, "Resultados para “x”" ou "Lixeira"; contagem "5 mapas · 2 pastas", "3 mapas em toda a biblioteca", "11 mapas com esta tag"; ações: Nova pasta + Novo mapa na pasta e na busca, Renomear/Apagar tag na tag), o aviso, `LibraryTools` (`SearchField` + `select` de ordem) e o conteúdo. A lixeira pronta é a `TrashView` inteira (sem busca nem ordem; ver "Lixeira").
- `map_grid.rs`: `LibraryGrid` é uma grade só (`ul.map-grid`), sem títulos de seção: as subpastas primeiro (só na vista de pasta), em `FolderTile` do tamanho do mapa (`li.map-tile.folder-tile`: capa 4:3 com o ícone de pasta grande, nome, "7 mapas · 1 pasta" pelo `library-meta-folder` e o "…"; recebe o item arrastado), depois os `MapTile`: miniatura, nome, pasta na busca e na tag ("Campanha de Ravenloft / Castelo Ravenloft"; na raiz, "Biblioteca"), "editado há 12 minutos" com a data completa no `title`, tags unidas por " · " (caixa alta pelo CSS) e o "…" (`aria-label` "Ações de <nome>", abre o menu; o Enter nele não abre o mapa). Duplo clique e Enter abrem o cartão, de mapa ou de pasta. Os cartões têm `id` `library-map-<id>`/`library-folder-<id>` (o foco volta a eles quando o menu ou o renomear fecham).
- `MapThumbnail { preview: MapPreview, id: MapId }` (`map_thumbnail.rs`, público): `svg` 160 × 120 `aria-hidden` com `rect` do fundo e um `pattern` de 16 unidades (`id` "map-grid-<id do mapa>"); cor, opacidade e pontilhado do `GridSettings`, espessura `thumbnail_stroke_width` (a do documento × 16, no mínimo 1), `stroke-dasharray` pelo `grid_dash_array` do viewport. Grid invisível → só o fundo.

| Estado | Texto |
| ------ | ----- |
| `Loading` | esqueleto de 8 cartões + "Abrindo a biblioteca…" (`role="status"`) |
| raiz pronta sem mapa nem pasta | "Nenhum mapa ainda" / "Crie o primeiro mapa ou uma pasta para a campanha." + Novo mapa e Nova pasta |
| `Failed(_)` | "Não deu para abrir sua biblioteca neste computador." + "Tentar de novo" |
| busca sem resultado | "Nenhum mapa com “x” no nome ou nas tags." + "Limpar busca" |
| tag sem mapa | "Nenhum mapa com esta tag." |
| `VersionConflict` | erro: "Este mapa mudou em outra janela do Daidalos. A biblioteca foi atualizada: confira o nome e renomeie de novo." |
| `ActionFailed` | erro: "Não deu para <ação>. <falha>" (seletores `$action`/`$failure` no `library-notice-failed`) |
| `RestoredToRoot` | neutro: "“Ponte de Tser” voltou para Biblioteca: a pasta “Estradas” está na lixeira." |

## Rota `/` (`routes/library/library_route.rs`, `daidalos_app::routes::LibraryRoute`)

- Lê do contexto (posto pelo `LibraryBoot`, ver [`../app.md`](../app.md)) o `Signal<LibraryView>`, o `LibraryDriver` e o `Arc<dyn WallClock>`.
- Na chegada (`use_hook`), uma tarefa relê o lugar que a vista guarda, lido **na hora em que a tarefa roda** (na primeira vez, a raiz). É assim que o caminho do editor abre uma pasta: ele chama `driver.open(pasta)` e troca a rota; qualquer ordem entre as duas leituras termina na pasta (o último `open` vence e a resposta velha é descartada).
- `now`/`offset`: um `use_memo` que lê a vista e relê o relógio a cada vista nova (sem relógio correndo na tela).
- Cada `LibraryEvents` vira uma chamada do driver num `spawn`: `open_place` → `open`, `search` → `search` (a cada tecla, sem atraso), `sort` → `set_sort`, `retry` → `retry`; as ações (`rename` → `rename_map(id, doc_version, name)`/`rename_folder`, `move_item`, `duplicate`, `trash_item`, `set_tags`, `rename_tag`, `delete_tag`, `restore`, `purge`, `empty_trash`) descartam o `Result`: a falha já é o aviso do topo.
- `create`: mapa criado → `navigator().push(Route::Editor { id })` sem chamar `settled` (o diálogo some com a rota); pasta criada ou qualquer falha → `request.settled`. `open_map` → o mesmo `push`.

## Aviso de atualização (`update_host.rs`, `update_notice.rs`)

- `UpdateHost { children }` (público, no `main.rs` acima do `LibraryBoot` e do `Router`; a cena de carga não tem): lê o `Arc<dyn UpdateSource>` do contexto, põe o `Signal<AppUpdate>` e as `UpdateActions { download, postpone, install }` (`Callback`) e chama `check` uma vez. As tarefas nascem no escopo dele, então o download continua com o editor aberto.
- O aviso (`div.update-notice`) fica logo abaixo do cabeçalho da área (pasta, busca, tag, primeiro uso e lixeira; não aparece carregando nem com a leitura falhada). Sem o `UpdateHost` no contexto, nada.

| `AppUpdate` | Aviso |
| ----------- | ----- |
| `Available` | "A versão 0.2.0 está disponível." + "O app fecha, instala e abre de novo. Seus mapas ficam como estão." · "Depois", "Atualizar agora" |
| `Downloading` | "Baixando a versão 0.2.0…", `progress` (`aria-label` "Download da atualização") e "42%"; sem tamanho, barra indeterminada e sem porcentagem |
| `Failed` | `role="alert"`: "Não deu para baixar a atualização. Confira sua internet e tente de novo." · "Depois", "Tentar de novo" (também quando é o instalador que não roda) |
| `Idle`, `Downloaded`, `Installing`, `Postponed` | nenhum |

- **Instalação** (`use_install_when_ready`, na `LibraryRoute`): pede o `install` em `Downloaded` só com a biblioteca na tela e nenhuma ação dela a caminho (`tracked` conta criar, renomear, mover, duplicar, lixeira, tags e apagar). Baixou com o editor aberto: instala ao voltar, depois que a guarda de saída gravou o pendente ([`../editor/salvamento.md`](../editor/salvamento.md)). O processo encerra com `exit(0)`.

## Ações da tela (`item_menu.rs`, `library_dialogs.rs` e um arquivo por diálogo)

- Estado local: `LibraryActions { overlay: Signal<LibraryOverlay>, drag: Signal<DragState>, on }` (`use_library_actions`). `LibraryOverlay` = `Closed`, `Menu(item)`, `Rename(item)`, `NewItem(Map|Folder)`, `Move(item)`, `Tags(MapId)`, `TrashFolder(FolderId)`, `RenameTag(TagId)`, `DeleteTag(TagId)`: um aberto por vez. `LibraryDialogs` mostra o diálogo do overlay com o que ele precisa da vista; item que sumiu da vista não abre nada. Todo diálogo fecha antes de pedir: a falha volta como aviso no topo.
- Menu (`ItemMenu` sobre o `MenuLayer`, que embrulha o `ActionMenu` com o fundo que fecha): pelo "…" ou Shift+F10 fica ancorado no cartão; pelo botão direito abre colado ao cursor (`MenuPoint` em `LibraryActions.menu_at`, `div.menu-at-cursor` com `position: fixed`), e o evento não sobe para a área. mapa = Abrir (Enter), Renomear (F2), Mover para…, Tags…, Duplicar como modelo, Mover para a lixeira (Del); pasta = Abrir, Renomear, Mover para…, Mover para a lixeira. Abre pelo "…", pelo botão direito e por Shift+F10 (ou a tecla de menu). Os atalhos valem no item focado sem o menu; com o menu aberto nenhuma tecla ou clique chega ao item. Clique fora (`div.menu-dismiss`) fecha.
- Botão direito no espaço vazio da área (`area_menu.rs`, ouvinte no `main.library-main`): `AreaMenu` "Criar na biblioteca" com Novo mapa e Nova pasta, que abrem os mesmos diálogos do cabeçalho. Só onde o cabeçalho cria (`area_creates`: pasta ou busca, já lida); na lixeira, na tag e carregando fica o menu do sistema.
- Renomear no lugar (`RenameField`): o campo toma o lugar do nome com o texto selecionado; Enter valida por `MapName`/`FolderName` ("Dê um nome ao mapa." / "Esse nome é longo demais: até 120 caracteres.", 80 para pasta) e emite `RenameRequest::Map { id, doc_version, name }` (a versão do `MapSummary`: a versão velha vira o aviso `VersionConflict`) ou `::Folder`; Esc ou perder o foco sem mudança desiste, perder o foco com mudança vale Enter. As teclas do campo não sobem (Del não apaga o item).
- Quem confirma: **pasta** na lixeira (`TrashConfirmDialog`, `alertdialog`: "Vão junto 7 mapas e 1 pasta…", contados na subárvore por `folder_contents`) e apagar tag (`DeleteTagDialog`, "Ela sai de 11 mapas; os mapas continuam onde estão."). **Mapa** vai direto: a lixeira desfaz. Duplicar e Abrir também vão direto.
- "Novo mapa"/"Nova pasta" (`NewItemDialog`): "Em <pasta aberta>." (raiz = "Biblioteca"), nome padrão selecionado, mesma validação do renomear com o erro sob o campo; o envio emite `NewItemRequest { name: NewItemName, settled }` e o botão fica "Criando…" até alguém chamar `settled` (quem cria chama quando fica na biblioteca: pasta criada ou falha; mapa criado leva ao editor, sem chamar). "Renomear tag" usa o mesmo diálogo de um campo.
- "Mover para…" (`MoveDialog`): árvore `ul.folder-picker` do `move_targets`; destino recusado com `aria-disabled`, onde o item está com "aqui"; o botão diz o destino ("Mover para Vilarejo de Barovia", raiz "Mover para Biblioteca") e fica desabilitado sem escolha.
- "Tags…" (`TagsDialog`): o campo filtra pelo `folded`; texto que não bate com nenhuma → "Enter cria a tag “x”" (Enter cria já marcada); "<n> de 20 tags neste mapa."; na 20ª as caixas desmarcadas ficam `disabled` e criar não acontece (o `SetMapTagsRequest` recusaria a 21ª). "Salvar tags" emite os nomes marcados.
- Arrastar (`drag_drop.rs`): cartão e linha da pasta são `draggable` (não no renomear nem com o menu); o arrastado ganha `--dragging`. Linha da pasta e item da árvore (raiz inclusa) aceitam o `dragover` só quando `can_drop` deixa (aí `prevent_default` e `--drop`); `drop` emite `move_item` com o destino. **No Windows o arraste HTML só funciona com `with_disable_drag_drop_handler(true)` no `Config` do desktop** (posto em `window_config`, `main.rs`).
- Testes: `fixtures::EventLog` anota os eventos da tela; `fixtures::dom_events` despacha teclas (com modificadores), `input`, `submit`, mouse e arraste no `VirtualDom`. A ordem de criação dos ouvintes não é a do DOM e o evento não sobe de um filho sem ouvinte: ache o alvo por um atributo dinâmico dele (`Listeners::with_attr("id", …)`).

## Lixeira (`trash_view.rs`)

- `TrashView { items: Vec<TrashItem>, now: LocalNow, notice, on_restore, on_purge, on_empty }`, mostrada pela `ReadyArea` quando o lugar é `Trash` (os handlers são `restore`/`purge`/`empty_trash` do `LibraryEvents`). Cabeçalho "Lixeira" / "Cada item some de vez 30 dias depois de apagado." + "Esvaziar lixeira" (só com itens); o aviso (`RestoredToRoot` neutro, `role="status"`); vazia → "A lixeira está vazia. O que você apagar fica aqui por 30 dias.".
- `ul.trash-list` > `li.trash-row` na ordem da biblioteca: `MapThumbnail` (mapa com `preview`; sem ele, ícone `Library`) ou ícone `Folder`, nome (`title`), detalhe e as ações "Restaurar" (`SecondaryButton` `Small`, ícone `Restore`, emite direto) e "Apagar de vez" (`TextButton` destrutivo, só abre a confirmação).
- Detalhe: mapa "de <origem> · apagado <quando> · some em <dias>"; pasta "Pasta com 7 mapas e 1 pasta · de … · apagada …" ("Pasta com 2 mapas", "Pasta vazia"). Origem `None` = "Biblioteca".
- Confirmação (`ConfirmDialog` de `trash_confirm_dialog.rs` com `destructive`: `PrimaryButton` `primary-button--destructive`, a única exceção ao "um principal por tela"): "Apagar “<nome>” de vez?" / "Isso não tem volta." (pasta: "A pasta e os 7 mapas dentro dela serão apagados de vez. Isso não tem volta."); "Esvaziar a lixeira?" / "11 mapas e 2 pastas serão apagados de vez. Isso não tem volta." — `trash_totals` soma cada mapa, cada pasta e o que elas levam (`contents`). Só o botão do diálogo emite `purge`/`empty_trash`; Cancelar e Esc fecham sem nada.

## Data relativa (`app/src/i18n/relative_time.rs`)

- `relative_age(then, LocalNow { at, offset }) -> RelativeAge`: < 1 min (ou futuro) `JustNow`; < 60 min `Minutes`; mesmo dia do calendário local `Hours`; dia anterior `Yesterday` (ontem 23:00 visto às 08:00 é ontem); 2–6 dias `Days`; 7–34 dias `Weeks`; depois meses do calendário (`Months`, mínimo 1) e `Years`.
- `format_edited(&Translator, age)` → "editado agora há pouco", "editado há 1 minuto"/"12 minutos", "editado ontem", "editado há 2 semanas", "1 mês"/"3 meses"… (plural do Fluent). `format_full_date(&Translator, at, offset)` → "2 de dezembro de 2026, 14:08" (dia e ano como texto: o formatador de número poria "2.026").
- Lixeira: `days_until(purge_at, now) -> u32` arredonda para cima e nunca dá menos de 1 (o expurgo roda uma vez, ao abrir: o que vence com o app aberto aparece até a próxima abertura); `calendar_days_since(then, LocalNow)` conta dias do calendário local; `format_deleted(&Translator, TrashKind, deleted_at, LocalNow)` → "apagado hoje"/"apagada ontem"/"apagado há 12 dias" (gênero pelo tipo); `format_purge_in(&Translator, purge_at, now)` → "some em 18 dias" ou "some amanhã". Os testes moram em `relative_time/tests.rs`.
- `UtcOffset::from_minutes(−840..=840)`; o calendário é o do fuso dado. Sem crate de data: o `civil_from_days` (Hinnant) mora no módulo.

## Fakes (`app/src/test_support.rs`, `#[cfg(test)]`, `pub(crate)`)

- `ScriptedLibraryRepository` (em `test_support/scripted_library.rs`, reexportado): uma fila por método, `with_<método>(Result<T, LibraryFailure>)` (`with_list_maps`, `with_create_map`, … `with_empty_trash`); fila vazia → `Unexpected`. `calls()` devolve um `LibraryCall` por chamada, na ordem, com o que ela levou (`ListMaps(MapListQuery)`, `RenameMap(MapId, RenameMapRequest)`, `SaveMapDocument(MapId, u64)` (só o `doc_version`), `Restore(TrashKind, String)`, `EmptyTrash`…).
- `FixedWallClock::at(UnixMillis)` (em UTC), `in_offset(UtcOffset)` e `advance(millis: i64)` (anda sem dormir; `&self`, cabe num `Arc`).
- `ScriptedLibraryOpener::opening(Arc<dyn LibraryRepository>)` abre sempre; `::failing()` devolve `Storage` na primeira vez (o "Tentar de novo" dos testes do `LibraryBoot`). O `LocalLibraryOpener` é testado com uma pasta temporária.
- Rotas por `dioxus-ssr` com o `Router::<Route>` de verdade: `routes::routed_test_app::RoutedApp::at(rota, Arc<ScriptedLibraryRepository>)` (só `#[cfg(test)]`) põe na raiz o que o `LibraryBoot` poria, com a rota inicial por `MemoryHistory::with_initial_path`. `mount()` pinta a primeira vez; `settle().await` roda tarefas e `use_effect`; `route()` lê a rota do histórico.

- Tela: `routes/library/fixtures.rs` (`#[cfg(test)]`) tem a vista `#biblioteca` (`ravenloft_view`) e `render_screen(view)`, que renderiza em UTC às 14:20 de 2026-12-02 e falha se o log tiver `WARN`/`ERROR` (chave do Fluent faltando).

## Armadilhas

- O `ScriptedLibraryRepository` tem uma fila **por método**, não uma fila global: a resposta da leitura de abertura (`with_list_tags`, …) entra antes da do roteiro do teste, senão a abertura consome a resposta pensada para a ação. Nos testes do driver, `opened_at_a(|script| …)` enche as filas depois da abertura.
- `Signal::new` e a escrita no `Signal` pedem um runtime do Dioxus: no teste, `VirtualDom::new(app_vazio)` + `RuntimeGuard::new(dom.runtime())` + `dom.in_scope(ScopeId::ROOT, || Signal::new(..))` (o `with_owner` sozinho não basta).
- A ordem dos `NewEventListener` nas mutações **não** é a ordem do DOM: para achar um botão, clique em todos e conte quem respondeu, ou ache o alvo por um atributo dinâmico.
