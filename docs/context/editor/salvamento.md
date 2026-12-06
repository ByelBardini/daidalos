# Salvamento do mapa (autosave)

O mapa aberto pela rota `/maps/:id` se salva sozinho no server (`PUT /maps/{id}/document` com `doc_version`). Hub: [`../editor.md`](../editor.md). O `save_map_document` e o fake: [`../app/biblioteca.md`](../app/biblioteca.md). Rota no server: [`../server/biblioteca.md`](../server/biblioteca.md).

## Estado puro (`app/src/state/map_autosave.rs`, `daidalos_app::state`)

- `MapAutosave::new(doc_version, revision)` (a revisão já salva). O relógio entra por parâmetro (`tokio::time::Instant`); sem rede nem `Signal`.
- `status() -> SaveStatus::{Saved, Pending, Saving, Failed { retry: Option<RetryPlan { at, after }>, reason: FailReason::{Offline, Server, TooLarge} }, Stopped(StopReason::{Conflict, Gone})}`. Prioridade: parado > a caminho (`Saving`) > falha > mudança esperando (`Pending`) > `Saved`.
- `edited(revision, now)`: revisão nova → prazo `now + SAVE_DELAY` (2 s); cada edição empurra o prazo. Com uma nova tentativa marcada (Offline/Server) o prazo dela **fica** (o aviso não some a cada clique); `TooLarge` volta a `Pending` com 2 s; parado ou revisão velha, nada.
- `due(now) -> Option<SaveJob { revision, doc_version }>`: prazo vencido, sem salvamento a caminho e com mudança → o job da revisão mais nova, marcado a caminho.
- `saved(job, doc_version, now)`: guarda a versão, zera as falhas; revisão mais nova que a do job segue `Pending` com o prazo dela.
- `failed(job, &LibraryFailure, now) -> AfterFailure::{Continue, SessionExpired}`: `Offline` → `Failed { Offline }`, qualquer outra resposta (`Unexpected`…) → `Failed { Server }`, ambas com nova tentativa em 5, 15 e 30 s (teto 30, zera ao salvar); `DocumentTooLarge` → `Failed { TooLarge }` sem tentativa (só uma edição destrava); `VersionConflict` → `Stopped(Conflict)`; `NotFound` → `Stopped(Gone)`; `Unauthenticated` → `SessionExpired`.
- `retry_now(now)` (prazo = agora), `is_clean()` (nada a salvar e nada a caminho; parado sem mudança nova conta como limpo), `doc_version()`, `latest_revision()`, `due_at()`.

## Driver (`app/src/state/map_save_driver.rs`)

- `MapSaveDriver::new(MapSavePorts { repository, session }, MapSaveTarget { map: Signal<MapId>, editing: Signal<Option<MapEditing>>, autosave: Signal<MapAutosave> })`. Clonar divide o estado (`Notify` em `Arc`); `PartialEq` = o mesmo driver.
- `run()`: laço sem fim — lê a `revision()` do `MapEditing`, salva o que venceu, senão dorme até o prazo (`timeout_at`) ou uma edição (`edited()` acorda). O documento é clonado **antes** do primeiro `await`: é o da revisão do job. Token pelo `SessionDriver::current_token()`; `Unauthenticated` → `SessionDriver::expire()`. Falha vai ao log (`map autosave failed`).
- `edited()`, `retry_now()`, `flush() -> bool`: salva já o que espera (ou aguarda o que está a caminho) e devolve se tudo chegou ao server.

## Na tela (`app/src/routes/editor/autosave.rs`, `save_notice.rs`)

- A `EditorRoute` passa `EditorScreen { save: Some(MapSaveLink { map, doc_version, on_reload, on_back }) }` quando o mapa abriu (reexportado em `daidalos_app::routes`). `on_reload` = `restart` do recurso da leitura; `on_back` = a raiz da biblioteca.
- `use_opened_map(document, doc_version)`: o `MapEditing` e o `MapAutosave` nascem juntos e renascem juntos quando o documento ou a versão recebidos mudam (o "Recarregar o mapa").
- `use_map_saving`: o driver nasce uma vez (só com `Arc<dyn LibraryRepository>` e `SessionDriver` no contexto; a cena de carga e os testes da moldura não têm), `run()` num `use_future`, e um `use_effect` chama `edited()` a cada mudança do `MapEditing`. Parado, a seleção é limpa.
- A `EditorFrame` recebe `saving: Option<MapSaving>`: `TitleBar { save }` ("Salvo", "Salvando…" também em `Pending`, "Não salvo", "Salvamento parado"; `--error` nos dois últimos), `ViewportPane { notice }` com o `SaveNotice` (`div.editor-notice` no topo do `main`, `FormMessage` de erro + `SecondaryButton` pequeno; o `mousedown` não sobe ao viewport).
- Avisos: `Server` → "…Tentamos de novo em <n> s…" (`n` = `RetryPlan.after`) + "Tentar agora"; `Offline` → o texto de sem conexão + "Tentar agora"; `TooLarge` → "passou do limite de 8 MB", sem botão; `Conflict` → "Recarregar o mapa"; `Gone` → "Voltar à biblioteca". Textos `editor-save-*` no `editor.ftl`.
- **Parado = só leitura**: formas desabilitadas, sem seleção (`selects` falso, painel "Seleção" some), sem comandos de camada (`on_layer_event` `None`), sem desfazer/refazer, dica `editor-save-stopped-hint`.
- **Saída** (níveis do caminho e o Sair da conta passam pela `LeaveGuard`): limpo → sai; `Pending`/`Saving` com driver → `flush()` e sai se salvou; senão → `LeaveDialog` (`Dialog` `alert`, "Sair sem salvar?", "Ficar no mapa" · `PrimaryButton` destrutivo "Sair sem salvar"). Fechar a janela não passa pela guarda: o pendente se perde.

## Testes

- `cargo test -p daidalos-app state::map_autosave`: prazos, revisão certa, edição durante o salvamento, recuo 5/15/30, conflito, sumiço, 413, 401 (sem UI).
- `cargo test -p daidalos-app state::map_save_driver`: `tokio::time::pause` + `ScriptedLibraryRepository` (a chamada leva só o `doc_version`; a revisão salva se confere pelo `latest_revision` limpo), 401 → `SignedOut { SessionEnded }`, `flush`.
- `routes::editor::save_notice`, `routes::editor::tests::autosave` (barra, aviso, só leitura, diálogo) e `routes::editor::open_map` ("Salvo" ao abrir) por `dioxus-ssr`.

## Armadilhas

- O `use_reactive` do mapa aberto não pode pular "o primeiro efeito": na rota, o documento chega antes de os efeitos rodarem e o primeiro efeito já vê o mapa aberto. Compare o documento e a versão recebidos.
- O link do caminho não tem atributo dinâmico: o teste o acha clicando cada `click` numa moldura igual até um tentar sair.
