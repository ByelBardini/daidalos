# app — sessão: serviços, estado, telas e roteamento

Índice: [`../app.md`](../app.md). Os serviços do login ficam em `app/src/services/` (`daidalos_app::services`); o estado da sessão, em `app/src/state/` (`daidalos_app::state`). Server do outro lado: `POST /auth/login`, `GET /me`, `POST /auth/logout` (tipos em `daidalos_api::auth`, ver [`../api.md`](../api.md)).

## `ServerUrl` (`server_url.rs`)

- `ServerUrl::from_build()` lê `option_env!("DAIDALOS_SERVER_URL")` no build; sem a variável, `http://127.0.0.1:8790`.
- `ServerUrl::parse(&str)` aceita só `http://` ou `https://`, com host, sem espaço e sem barra no fim. Erro: `ServerUrlError { value }`, mensagem `server url must be http(s)://host[:port] without trailing slash or spaces, got "<valor>"`.
- `endpoint("/me")` junta o caminho. O valor (e o `Display`) é só para o `tracing`: **nunca** em texto de interface nem em mensagem ao usuário.

## `AuthApi` (`auth_api.rs`)

- `SessionToken`: newtype do token (`new`, `as_str`), `Clone + Eq`; o `Debug` é `SessionToken(***)`.
- `trait AuthApi: Send + Sync` com três métodos que devolvem `AuthFuture<'a, T>` (`Pin<Box<dyn Future<Output = Result<T, AuthFailure>> + Send + 'a>>`), para caber em `Arc<dyn AuthApi>`:
  - `login(&LoginRequest) -> LoginResponse`
  - `me(&SessionToken) -> SessionUser` (o `user` do `MeResponse`)
  - `logout(&SessionToken) -> ()`
- `AuthFailure` (`Copy`, `thiserror`), a tradução da resposta:

| Resposta | Falha |
| -------- | ----- |
| 401 do login | `InvalidCredentials` |
| 401 do `me` ou do logout | `Unauthenticated` |
| 429 | `RateLimited` |
| conexão recusada, DNS, tempo esgotado (envio ou corpo) | `Offline` |
| outro status, corpo fora do contrato, erro antes da resposta | `Unexpected` (com `tracing::warn!`) |

- `HttpAuthApi::new(ServerUrl) -> Result<_, HttpClientBuildError>`: `reqwest` 0.12 (`rustls-tls`, `json`, sem default features), tempo de 10 s por requisição, token em `Authorization: Bearer`. Qualquer 2xx é sucesso (o logout pode responder 204).

## `CredentialStore` (`credentials/`)

- `trait CredentialStore: Send + Sync { load -> Result<Option<SessionToken>, CredentialError>; save(&SessionToken); clear }`. Vazio no `load` é `Ok(None)`; `clear` com o cofre já vazio é `Ok(())`.
- `CredentialError { operation: CredentialOperation::{Open, Load, Save, Clear}, reason }`, mensagem `credential vault must <operação> the session token, failed: <motivo>`; nunca traz o token.
- `KeyringCredentialStore::open()`: `keyring` 3.6 (`windows-native`), serviço `"daidalos"`, conta `"session"`; guarda o `Entry` aberto. **Uma instância só, chamada de um lugar só**: o `keyring` não serializa chamadas concorrentes no mesmo item no Windows.

## Estado da sessão (`app/src/state/`)

`session.rs` é a máquina pura (sem async, I/O nem relógio); `session_driver.rs` a executa.

- `SessionPhase::{Checking, Reconnecting { attempt: u32 }, SignedOut { notice: Option<SignedOutNotice> }, SignedIn { user, token, remember }}`; `SignedOutNotice::SessionEnded` é o "Sua sessão terminou".
- Cada transição devolve `SessionTransition = (SessionPhase, Vec<SessionEffect>)`, com `SessionEffect::{StoreToken(token), ClearStoredToken}`:

| Transição | Fase seguinte | Efeito |
| --------- | ------------- | ------ |
| `at_launch(Some(token))` / `at_launch(None)` | `Checking` / `SignedOut { None }` | — |
| `on_me_result(token, Ok(user))` | `SignedIn { remember: true }` (só o token guardado chega à abertura) | — |
| `on_me_result(_, Err(Unauthenticated))` | `SignedOut { SessionEnded }` | `ClearStoredToken` |
| `on_me_result(_, Err(Offline \| Unexpected \| …))` | `Reconnecting { attempt + 1 }` (de `Checking`, 1) | — (o token fica) |
| `on_signed_in(response, remember)` | `SignedIn { remember }` | `StoreToken` só com `remember` |
| `on_signed_out()` | `SignedOut { None }` | `ClearStoredToken` |
| `on_unauthorized()` (401 depois do login, pelo `expire()`) | `SignedOut { SessionEnded }` | `ClearStoredToken` |

- `retry_delay(attempt)`: 1, 2, 4, 8 e depois 10 s para sempre (o 0 também dá 1 s).
- `SessionDriver::new(Arc<dyn AuthApi>, Arc<dyn CredentialStore>, Signal<SessionPhase>)`, `Clone` (os clones dividem o mesmo `Notify` e o mesmo `Signal`):
  - `launch()`: lê o cofre (erro de leitura → `tracing::warn!` e login), publica a fase e, com token, chama `GET /me` até ter resposta; entre tentativas espera `retry_delay(n)` por `tokio::time::timeout` sobre o `Notify`.
  - `retry_now()`: `notify_waiters` — encerra a espera em curso; apertado fora da espera não fica guardado.
  - `sign_in(&LoginRequest) -> Result<(), AuthFailure>`: a falha volta para o formulário e a fase não muda.
  - `sign_out()`: chama o logout com o token do `SignedIn` e vai a `SignedOut` mesmo com `Offline` (a falha vira `warn!`).
  - `expire()`: aplica `on_unauthorized()` (cofre limpo, `SignedOut { SessionEnded }`). É o 401 das rotas depois do login: o `LibraryDriver` chama em qualquer `Unauthenticated` (ver [`biblioteca.md`](biblioteca.md)), e a rota do editor no `get_map`.
  - `current_token()` (`pub(crate)`): o token do `SignedIn`, para os drivers das outras áreas; fora da sessão, `None`.
  - Os efeitos rodam antes de publicar a fase; o cofre que recusa gravar ou apagar vira `tracing::warn!` e a sessão segue só na memória.

## Telas antes do app (`app/src/routes/login/`, `app/src/routes/boot.rs`)

Componentes guiados por props, sem rota nem serviço: a fase da sessão decide qual aparece. Texto todo no `pt-BR/auth.ftl` (chaves `auth-*`); classes já no `theme.css`. Nenhuma tela mostra o endereço do server nem um tempo de espera ou contagem.

- `AuthFrame { children }` (`routes::login`): `div.auth-screen` em duas colunas — à esquerda `aside.auth-art` com o `MapArt` e a frase (sem a assinatura em cima: a marca fica na barra da janela, com a asa de `assets/brand/daidalos-icon.svg` por `include_str!`); à direita `main.auth-column` com os `children`. Tudo dentro de `div.auth-window`; com a janela sem moldura no contexto, a `header.window-bar` vem em cima com "Daidalos / `place`" (`AuthFrame { place: Option<String> }`: "Entrar" no login, nada na abertura).
- `MapArt`: `div.auth-art__window` `aria-hidden="true"` com `app/assets/login/painel-mapa.svg` por `include_str!` em `dangerous_inner_html`; as cores vêm das classes `map-*`.
- `LoginScreen { notice: Option<SignedOutNotice>, on_submit: EventHandler<LoginRequest>, failure: Option<AuthFailure>, busy: bool }` (`notice`, `failure` e `busy` têm padrão): "Entrar", o texto de apoio e o formulário (`login_form.rs`, privado):
  - Campos `login-username`, `login-password` (com "Mostrar senha"/"Ocultar senha") e "Manter conectado", que começa marcado.
  - O envio valida por `LoginRequest::new` (nenhuma regra repetida); recusado, mostra o erro de cada campo de uma vez (a senha é conferida com um usuário válido fixo no mesmo construtor) e foca o primeiro inválido. Válido, chama `on_submit` com o pedido.
  - `busy`: botão desabilitado em "Entrando…" e `aria-busy="true"` no form.
  - Depois de `busy` voltar a `false` com `failure: InvalidCredentials`, a senha é limpa e focada; o usuário fica. O foco vai por `document::eval` (`getElementById(..).focus()`): os campos de `components/` não expõem o `onmounted`.
- `BootScreen { phase: BootPhase::{Checking, Offline}, on_retry: EventHandler<()> }` (`routes::boot`), dentro do `AuthFrame`: `Checking` é um `section` `role="status"` `aria-live="polite"`; `Offline` é `role="alert"` com o botão "Tentar agora" (`PrimaryButton` `Button` `inline`) que chama `on_retry`.

| Estado | Aviso / texto |
| ------ | ------------- |
| `failure: InvalidCredentials` | erro: "Usuário ou senha incorretos." |
| `failure: Offline` | erro: "Sem conexão com o servidor. Confira sua internet e tente de novo." |
| `failure: RateLimited` | erro: "Muitas tentativas seguidas. Espere um pouco e tente de novo." |
| `failure: Unauthenticated \| Unexpected` | erro: "Algo deu errado do nosso lado. Tente de novo em instantes." |
| `notice: SessionEnded` (sem `failure`) | neutro: "Sua sessão terminou. Entre de novo para continuar." |
| usuário / senha vazios | sob o campo: "Informe seu usuário." / "Informe sua senha." (`aria-invalid`) |
| usuário > 64 / senha > 256 | sob o campo: "Esse usuário é longo demais." / "Essa senha é longa demais." |
| `BootPhase::Checking` | "Abrindo sua sessão" / "Conectando ao servidor…" / "Conferindo a sessão guardada neste computador." |
| `BootPhase::Offline` | "Sem conexão com o servidor" / "O servidor não respondeu. Sua sessão continua guardada neste computador, e o Daidalos tenta de novo sozinho." + "Tentar agora" |

Com `failure`, o aviso de `notice` some: só um aviso por vez.

## Roteamento e guarda (`app/src/routes/mod.rs`, `session_gate.rs`)

- `Route` (`dioxus` com a feature `router`): sob o layout `SessionGate`, `Library {}` em `/` (componente `LibraryRoute`, ver [`biblioteca.md`](biblioteca.md)) e `Editor { id: String }` em `/maps/:id` (componente `EditorRoute`, ver [`../editor.md`](../editor.md)); `Login {}` em `/login` (componente `LoginRoute`) fora dele. Tela nova (configurações) entra no mesmo enum, sob a guarda.
- `SessionPorts { api: Arc<dyn AuthApi>, store: Arc<dyn CredentialStore>, stored: Option<SessionToken>, library: Arc<dyn LibraryRepository>, clock: Arc<dyn WallClock> }`: o que o `main.rs` monta antes da janela. `use_session_root(ports)` (no `App` da raiz) põe no contexto o `Signal<SessionPhase>` (nasce em `SessionPhase::at_launch(stored)`, então a primeira tela já sai certa) e o `SessionDriver`; e, para a biblioteca e o editor, o `Signal<LibraryView>` (nasce no `LibraryView::default()`), o `LibraryDriver`, o `Arc<dyn LibraryRepository>` e o `Arc<dyn WallClock>`. Dispara `driver.launch()` uma vez pelo `spawn` do Dioxus.
- `SessionGate` lê a fase: `Checking` → `BootScreen { Checking }`; `Reconnecting` → `BootScreen { Offline }` com `on_retry` → `driver.retry_now()`; `SignedOut` → não pinta nada e um `use_effect` faz `navigator().replace(Route::Login {})`; `SignedIn` → `Outlet::<Route>`. A biblioteca e o editor nunca aparecem antes do `GET /me` responder.
- `LoginRoute` liga o `LoginScreen` ao `driver.sign_in`: `busy` vira `true` no envio; no fim, o `failure` (a `AuthFailure` ou `None`) e só depois `busy = false` (assim um segundo "credenciais erradas" seguido limpa a senha de novo). O `notice` vem de `SignedOut { notice }`. Com `SignedIn`, um `use_effect` troca a rota pela biblioteca (`Route::Library {}`). Cada chegada ao login monta a rota de novo: o `failure` começa vazio e o "Sua sessão terminou" aparece.
- Sair: a `EditorScreen` lê a fase e o driver do contexto (`try_use_context`, então sem a guarda nada muda) e, com `SignedIn`, passa à `TitleBar` a conta (`TitleBarAccount { username, on_sign_out }`); o clique roda `driver.sign_out()` (logout no server, apaga o cofre, `SignedOut`) e a guarda leva ao login, mesmo se o server não responder.
- `--stress-scene`: o `main.rs` abre o `StressApp` (o editor direto, sem `Router`, sem as portas da sessão): a cena de carga não fala com o server.

## Fluxo completo

1. `main` lê o cofre antes da janela; com token → `Checking` ("Abrindo sua sessão"), sem token → `SignedOut` (login).
2. `launch()` confere o token no `GET /me`: resposta → editor com o usuário na barra; 401 → apaga o token e abre o login com "Sua sessão terminou"; sem resposta → "Sem conexão com o servidor" e nova tentativa (1, 2, 4, 8, 10… s) ou "Tentar agora".
3. Login com "Manter conectado" grava o token no cofre; sem ele, só na memória (a próxima abertura pede login).
4. Sair → `POST /auth/logout`, apaga o cofre, login.

## Testes

- As telas por `dioxus-ssr` com o `Translator` pt-BR: `routes::login::tests::render_auth_screen` (`pub(crate)`, usado também pela `boot.rs`) confere em toda renderização que nenhuma chave faltou (WARN/ERROR no `i18n::recording::RecordingSubscriber`), que não há `127.0.0.1`, `http(s)://` nem o `ServerUrl` do build (fora o `xmlns` do SVG) e que o mapa está sob `aria-hidden`. `EventHandler` só nasce dentro do runtime: os testes montam um componente raiz (`LoginRoot`, `BootRoot`) que passa um closure vazio.
- `app/src/test_support.rs` (`#[cfg(test)]`, `pub(crate)`):
  - `InMemoryCredentialStore::default()` e `::failing()` (toda operação devolve `CredentialError` com a operação certa).
  - `ScriptedAuthApi::default().with_login(..).with_me(..).with_logout(..)`: respostas em fila por método (fila vazia → `Unexpected`); `calls()` devolve os `AuthCall::{Login { username, remember }, Me(token), Logout(token)}` na ordem.
  - `CannedHttpServer::answering("401 Unauthorized", body)`: server TCP em `127.0.0.1:0` que atende uma conexão com a resposta fixa; `url()` e `received_request()` (o texto da requisição). `closed_server_url()` dá uma porta recusada (`Offline`).
- O `HttpAuthApi` é testado contra o `CannedHttpServer` (`#[tokio::test]`); a porta recusada leva cerca de 2 s no Windows.
- O cofre real só em teste `#[ignore]`, na conta `session-test` (não apaga a sessão de verdade): `cargo test -p daidalos-app keyring -- --ignored`.
- A guarda e as rotas por `dioxus-ssr` com o `Router::<Route>` de verdade: `routes::routed_test_app::RoutedApp::at(rota, fase, Arc<ScriptedLibraryRepository>)` (só `#[cfg(test)]`) põe na raiz o que o `use_session_root` poria, pelos fakes (`ScriptedAuthApi`, `InMemoryCredentialStore`, `FixedWallClock`) e sem disparar a abertura, com a rota inicial por `MemoryHistory::with_initial_path` (`Rc<dyn History>`). `mount()` pinta a primeira vez; `settle().await` roda tarefas e `use_effect` (`wait_for_work` + `render_immediate(&mut NoOpMutations)`); `route()` lê a rota do histórico; `hold_view`, `place` e `session_phase` mexem e leem os sinais dentro do runtime. Usado por `session_gate`, `library_route` e `open_map`.
- O clique no Sair é despachado no `VirtualDom` (`rebuild_to_vec` → os `NewEventListener` de `click`; `set_event_converter(SerializedHtmlEventConverter)`; `runtime().handle_event("click", …)` com `SerializedMouseData`) e conta as chamadas num `on_sign_out` gravador.
- O estado é testado sem UI: a máquina em unit puro; o driver com `ScriptedAuthApi` + `InMemoryCredentialStore` em `#[tokio::test(start_paused = true)]`, conferindo o tempo da espera por `tokio::time::Instant`.

## Armadilhas

- O `SessionDriver` não é `Send` (o `Signal` não é): rode-o com o `spawn` do Dioxus, nunca com `tokio::spawn`.
- `Signal::new` e a escrita no `Signal` pedem um runtime do Dioxus: no teste, `VirtualDom::new(app_vazio)` + `RuntimeGuard::new(dom.runtime())` + `dom.in_scope(ScopeId::ROOT, || Signal::new(..))`. O `with_owner` sozinho não basta (pânico "Must be called from inside a Dioxus runtime" e aborto ao fechar a thread).
- A ordem dos `NewEventListener` nas mutações **não** é a ordem do DOM: para achar um botão, clique em todos e conte quem respondeu.
- Sem `MemoryHistory` no contexto, o `Router` nasce em `/`; para começar no login, `provide_root_context::<Rc<dyn History>>(Rc::new(MemoryHistory::with_initial_path(Route::Login {})))` antes do `rebuild`.
- Um `ScriptedAuthApi` com fila de `/me` que termina em falha sem resposta deixa o `launch()` reconectando para sempre: feche a fila com `Ok` ou `Unauthenticated`.
