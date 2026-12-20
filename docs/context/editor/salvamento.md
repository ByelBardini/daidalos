# Salvamento do mapa (autosave)

O mapa aberto pela rota `/maps/:id` se salva sozinho no banco local (`LibraryRepository::save_map_document` com `doc_version`). Hub: [`../editor.md`](../editor.md). O `save_map_document` e o fake: [`../app/biblioteca.md`](../app/biblioteca.md).

## Estado puro (`app/src/state/map_autosave.rs`, `daidalos_app::state`)

- `MapAutosave::new(doc_version, revision)` (a revisão já salva). O relógio entra por parâmetro (`tokio::time::Instant`); sem I/O nem `Signal`.
- `status() -> SaveStatus::{Saved, Pending, Saving, Failed { retry: RetryPlan { at, after } }, Stopped(StopReason::{Conflict, Gone})}`. Prioridade: parado > a caminho (`Saving`) > falha > mudança esperando (`Pending`) > `Saved`.
- `edited(revision, now)`: revisão nova → prazo `now + SAVE_DELAY` (2 s); cada edição empurra o prazo. Com uma nova tentativa marcada o prazo dela **fica** (o aviso não some a cada clique); parado ou revisão velha, nada.
- `due(now) -> Option<SaveJob { revision, doc_version }>`: prazo vencido, sem salvamento a caminho e com mudança → o job da revisão mais nova, marcado a caminho.
- `saved(job, doc_version, now)`: guarda a versão, zera as falhas; revisão mais nova que a do job segue `Pending` com o prazo dela.
- `failed(job, &LibraryFailure, now)`: `VersionConflict` → `Stopped(Conflict)`; `NotFound` → `Stopped(Gone)`; qualquer outra (`Storage`…) → `Failed` com nova tentativa em 5, 15 e 30 s (teto 30, zera ao salvar).
- `retry_now(now)` (prazo = agora), `is_clean()` (nada a salvar e nada a caminho; parado sem mudança nova conta como limpo), `doc_version()`, `latest_revision()`, `due_at()`.

## Driver (`app/src/state/map_save_driver.rs`)

- A gravação roda numa tarefa própria do tokio (`start`), com a resposta num `watch`: quem espera (o laço ou o `flush`) é quem anota, uma vez só. Ela anda mesmo com a thread da janela parada ou a moldura já desmontada.
- `MapSaveDriver::new(Arc<dyn LibraryRepository>, MapSaveTarget { map: Signal<MapId>, editing: Signal<Option<MapEditing>>, autosave: Signal<MapAutosave> })`. Clonar divide o estado (`Notify` em `Arc`); `PartialEq` = o mesmo driver.
- `run()`: laço sem fim — lê a `revision()` do `MapEditing`, salva o que venceu, senão dorme até o prazo (`timeout_at`) ou uma edição (`edited()` acorda). O documento é clonado **antes** do primeiro `await`: é o da revisão do job. Falha vai ao log (`map autosave failed`).
- `edited()`, `retry_now()`, `flush() -> bool`: salva já o que espera (ou aguarda o que está a caminho) e devolve se tudo foi gravado. `flush_blocking()`: o mesmo sem devolver a thread (`block_in_place` + `block_on`, pede o runtime de várias threads), para o fechamento da janela.

## Gravação de fora (outro processo, ex.: o MCP)

- `state/library_watch.rs`: `LibraryWatch` lê `LibraryRepository::change_stamp()` a cada 1 s (`WATCH_INTERVAL`); a primeira leitura só guarda o selo. `ExternalChanges(Signal<u64>)` (posto pelo `LibraryBoot`) sobe a cada mudança.
- Na moldura (`use_external_changes`, em `routes/editor/autosave.rs`, chamado pela `use_leave_guard`): marca o `ObjectImports` e relê o mapa aberto. Versão maior que a do autosave (ou mapa sumido) → grava o rascunho de nota e, com o autosave limpo, chama `on_reload`. Sujo → nada; o conflito aparece ao gravar.
- A recarga mantém câmera, ferramenta e a camada ativa (se existe); seleção e histórico zeram (`reopened`). O app nunca troca de tela sozinho.
- `use_opened_map` ignora documento novo quando há mudança por salvar e o autosave não parou (`holds_unsaved`): cobre a edição feita entre a checagem e a chegada da releitura.
- O id do mapa chega à moldura pelo contexto `OpenedMapId`, posto pelo driver.

## Na tela (`app/src/routes/editor/autosave.rs`, `save_notice.rs`)

- A `EditorRoute` passa `EditorScreen { save: Some(MapSaveLink { map, doc_version, on_reload, on_back }) }` quando o mapa abriu (reexportado em `daidalos_app::routes`). `on_reload` = `restart` do recurso da leitura; `on_back` = a raiz da biblioteca.
- `use_opened_map(document, doc_version)`: o `MapEditing` e o `MapAutosave` nascem juntos e renascem juntos quando o documento ou a versão recebidos mudam (o "Recarregar o mapa").
- `use_map_saving`: o driver nasce uma vez (só com `Arc<dyn LibraryRepository>` no contexto; a cena de carga e os testes da moldura não têm), `run()` num `use_future`, e um `use_effect` chama `edited()` a cada mudança do `MapEditing`. Parado, a seleção é limpa.
- A `EditorFrame` recebe `saving: Option<MapSaving>`: `TitleBar { save }` ("Salvo", "Salvando…" também em `Pending`, "Não salvo", "Salvamento parado"; `--error` nos dois últimos), `ViewportPane { notice }` com o `SaveNotice` (`div.editor-notice` no topo do `main`, `FormMessage` de erro + `SecondaryButton` pequeno; o `mousedown` não sobe ao viewport).
- Avisos: `Failed` → "Erro ao salvar: não deu para gravar neste computador. Tentamos de novo em <n> s; não feche o app até salvar." (`n` = `RetryPlan.after`) + "Tentar agora"; `Conflict` (outra janela gravou) → "Recarregar o mapa"; `Gone` → "Voltar à biblioteca". Textos `editor-save-*` no `editor.ftl`. A leitura que falha ao abrir mostra "Não deu para abrir este mapa neste computador." (`editor-map-failed`).
- **Parado = só leitura**: formas desabilitadas, sem seleção (`selects` falso, painel "Seleção" some), sem comandos de camada (`on_layer_event` `None`), sem desfazer/refazer, dica `editor-save-stopped-hint`.
- **Saída** (os níveis do caminho passam pela `LeaveGuard`): limpo → sai; `Pending`/`Saving` com driver → `flush()` e sai se salvou; senão → `LeaveDialog` (`Dialog` `alert`, "Sair sem salvar?", "Ficar no mapa" · `PrimaryButton` destrutivo "Sair sem salvar").
- **Rascunho do cartão de nota**: nas duas saídas a `LeaveGuard` primeiro grava o texto digitado (`NoteLink::commit`) e chama `edited()`, só então pergunta ao autosave se há o que salvar. Texto acima de 2.000 caracteres não entra no documento: a saída abre o "Sair sem salvar?" ([`notas.md`](notas.md)).
- **Fechar a janela** (botão Fechar, Alt+F4, barra de tarefas): a `use_leave_guard` registra no `WindowChromeHandle` (`hold_close`) quem é perguntado antes; sai do contexto quando a moldura desmonta (`release_close`). A resposta é **síncrona**: `flush_blocking()` grava ali mesmo; gravou → a janela fecha; não gravou (falha, conflito, mapa sumido com mudança) → a janela fica e o mesmo `LeaveDialog` aparece, e "Sair sem salvar" chama `close_now()`.
- A atualização encerra o processo (`install`), mas só é pedida na rota da biblioteca, depois de a saída do editor já ter gravado.
- **Não coberto**: processo morto sem pedido de fechar (Gerenciador de Tarefas, desligar ou sair da conta do Windows: o `tao` não trata `WM_QUERYENDSESSION`) perde o que esperava o autosave.

## Testes

- `cargo test -p daidalos-app state::map_autosave`: prazos, revisão certa, edição durante o salvamento, recuo 5/15/30, conflito, sumiço, disco que recusa (sem UI).
- `cargo test -p daidalos-app state::map_save_driver`: `tokio::time::pause` + `ScriptedLibraryRepository` (a chamada leva só o `doc_version`; a revisão salva se confere pelo `latest_revision` limpo), `flush`, `flush_blocking` (inclusive com uma gravação a caminho e o laço parado).
- `routes::editor::tests::closing`: o fechamento segurado ou não, e o "Sair sem salvar" que fecha.
- `routes::editor::save_notice`, `routes::editor::tests::autosave` (barra, aviso, só leitura, diálogo) e `routes::editor::open_map` ("Salvo" ao abrir) por `dioxus-ssr`.

## Armadilhas

- Nada do fechamento pode esperar o `VirtualDom`: o `dioxus-desktop` aplica as edições num `requestAnimationFrame`, que não roda com a webview minimizada ou escondida, e o laço do autosave deixa de ser consultado. Por isso a gravação é uma tarefa do tokio e o fechamento a espera na própria thread.
- O `dioxus-desktop` 0.7 não recusa um fechamento: só dá para trocar "fechar" por "esconder" (`set_close_behavior`) dentro do `CloseRequested`, e mostrar a janela de novo no evento seguinte.
- O `use_reactive` do mapa aberto não pode pular "o primeiro efeito": na rota, o documento chega antes de os efeitos rodarem e o primeiro efeito já vê o mapa aberto. Compare o documento e a versão recebidos.
- O link do caminho não tem atributo dinâmico: o teste o acha clicando cada `click` numa moldura igual até um tentar sair.
