---
name: desenvolver-server
description: Implementa uma fatia nova do server (Axum + SQLx) nas camadas fixas do projeto — tipos da API em crates/api, valores compartilhados em crates/core, e no módulo do server domain, repository, service, routes, error e a fiação no mod.rs — na ordem certa, com a conferência de camadas provando que cada arquivo ficou na camada certa, que nenhum use aponta para trás e que a fatia terminou de ser ligada. Pergunta antes de qualquer coisa que saia do padrão (tabela nova, env var, lib de terceiro, mudança de contrato, rota sem autenticação, dado sem filtro por dono). Use quando o usuário pedir para implementar, criar ou adicionar endpoint, módulo, campo, regra, consulta ou feature no backend/server.
argument-hint: [o que implementar + o módulo alvo — ex.: 'trocar a senha em server/src/modules/users']
allowed-tools: Read, Grep, Glob, Edit, Write, AskUserQuestion, Bash(cargo:*), Bash(docker:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(ls:*), Bash(find:*)
---

# /desenvolver-server — Uma fatia do server, camada por camada

O pedido chega em `$ARGUMENTS`. Esta skill constrói **código novo** no `server/` (e nos crates que a fatia toca: o tipo da API em `crates/api`, o valor compartilhado em `crates/core`) dentro de uma arquitetura fixa: o papel de cada arquivo está no **nome**, a direção dos `use` é fixa e nada disso é negociável no meio de uma entrega. Entre crates, quem garante a direção é o compilador (o grafo do `AGENTS.md`); dentro do server, é a conferência de camadas do passo 4. Todo caminho abaixo é relativo à **raiz do repositório**.

Para refatorar o que já existe é `/refatorar-server`; para escrever os testes é `/testar`. Esta aqui é a de **construir**.

## Regras invioláveis

1. **Contexto antes de código.** Leia `docs/context/server.md` e o `docs/context/<área>.md` do módulo **antes** de abrir qualquer fonte. Sem doc da área, a seção correspondente de `docs/spec.md` (§8 servidor, usuários e dados).
2. **A camada está no nome do arquivo.** `domain.rs`, `repository.rs`, `service.rs`, `routes.rs`, `error.rs` e `mod.rs` no módulo; tipo da API só em `crates/api`; porta só em `server/src/ports/`. Arquivo que não couber em nenhuma dessas é **pergunta para o usuário**, não camada nova.
3. **Identidade e dono vêm da sessão.** Quem pede é o `AuthUser` do extrator, **nunca o payload**; toda consulta de dado de usuário filtra pelo dono; mapa de outro usuário é `404`. O serviço **persiste antes de confirmar**, e salvar mapa confere `doc_version`.
4. **Pergunte antes de sair do padrão.** A lista está em [Quando parar e perguntar](#quando-parar-e-perguntar). Nessas horas o produto é uma pergunta com `AskUserQuestion`, não uma decisão sua.
5. **Regra nasce com teste, vermelho primeiro.** Todo `domain.rs`, todo valor novo do core e todo tipo da API com validação própria ganham teste no `mod tests` do arquivo, escrito pelo `/testar <arquivo>`. É o teste mais barato do repo e é onde o comportamento é provado — sem banco e sem Axum.
6. **Nada de lib de terceiro solta.** Dependência nova entra por porta (`trait` em `server/src/ports/`) com **um** adaptador em `server/src/infrastructure/`. E a lib nova em si é pergunta (regra 4).
7. **Docs acompanham.** Rota, tipo da API, tabela, env var ou estrutura que mudou → atualize `docs/context/<área>.md` (ou rode `/atualizar-contexto`). Padrão errado que você corrigiu → seção "Armadilhas" da área.

## As camadas

| camada              | o que é aqui                                                                                                                                                             | onde mora                                                  | não contém                          |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------- | ----------------------------------- |
| **tipo da API**     | o que atravessa app ↔ server (body, resposta, query): `serde` com `#[serde(deny_unknown_fields)]`; o que tem regra de forma nasce por `TryFrom`/construtor que recusa citando o valor | `crates/api/src/<área>.rs`                         | regra de negócio, SQL               |
| **valor do core**   | tipo compartilhado com o app (`MapDocument`, newtypes, geometria): imutável por padrão, construtor que valida                                                            | `crates/core/src/…`                                        | I/O, relógio, `async`               |
| **domínio**         | tipos do módulo e a regra do caso de uso (dono, versão, limites, permissão): funções puras que recebem valores e devolvem decisão ou novo estado                          | `server/src/modules/<m>/domain.rs`                         | `async`, SQL, relógio, HTTP         |
| **repositório**     | `trait <M>Repository` (o contrato que o serviço usa e o fake implementa) + `Pg<M>Repository` com as consultas SQLx; as structs `FromRow` e a conversão linha → domínio | `<m>/repository.rs`                                        | regra de negócio, tipo da API       |
| **serviço**         | orquestra: lê pelo repositório, decide pelo domínio, grava, chama portas, devolve tipo da API                                                                           | `<m>/service.rs`                                           | SQL, extrator do Axum               |
| **rotas**           | borda HTTP: extrai `Json<…>`/`Path`/`Query` do `crates/api` e o `AuthUser`, uma chamada ao serviço, `?` traduz o erro                                                   | `<m>/routes.rs`                                            | regra, SQL                          |
| **erro**            | `enum <M>Error` com `thiserror`, cada variante citando o valor recebido e a forma esperada; `impl IntoResponse` diz o status                                            | `<m>/error.rs`                                             | —                                   |
| **fiação**          | `pub fn router() -> Router<AppState>` com as rotas do módulo; registrado em `server/src/app/`                                                                           | `<m>/mod.rs`                                               | lógica                              |
| **porta**           | contrato de I/O que não é banco (relógio, gerador de id, hash de senha, token da sessão): só `trait`                                                                         | `server/src/ports/<x>.rs` (adaptador em `server/src/infrastructure/<x>/`) | implementação           |

Pastas transversais do server (o "encanamento", fora da matriz de camadas): `server/src/app/` (monta o `Router` e o `AppState`, registra os módulos), `server/src/config/` (env), `server/src/database/` (pool e transação), `server/src/auth/` (extrator `AuthUser`, rate limit), `server/src/infrastructure/` (adaptadores), `server/src/lib/` (genérico sem domínio).

### O caminho de um pedido

```
cliente ──tipo da API──► routes ──► service ──► repository ──► Postgres
                         (extrai,      │            │
                          AuthUser)    │◄── domínio ┘ (linha → domínio no repositório)
                                       ├─► domain decide (usa valores do core)
                                       ├─► repository grava (persiste ANTES de responder)
                                       └─► domínio → tipo da API ──► resposta
```

O molde vivo é `server/src/modules/sessions/`: todas as camadas, unit com fakes nomeados e integração em `server/tests/auth.rs` (contexto em `docs/context/server/auth.md`).

## Passo a passo

### 1. Fixar o pedido e ler o contexto

Se `$ARGUMENTS` estiver vazio, pergunte o que implementar e em qual módulo. Leia o doc da área e liste o que o módulo já tem (`ls server/src/modules/<m>/`) **antes de escrever qualquer coisa**. Módulo que ainda não existe: leia `docs/context/server.md` e a linha da área na tabela do `AGENTS.md`.

### 2. Desenhar a fatia antes de escrever

Monte a tabela da fatia — uma linha por arquivo, dizendo **camada, nome e o que ele decide** — e o caminho do pedido (quem chama quem). Reaproveite o que já existe: valor e regra do core, tipo do `crates/api`, regra do domínio, consulta do repositório. Duplicar regra é o erro mais caro aqui, porque as duas cópias divergem na primeira mudança — e regra duplicada entre app e server faz o editor e o servidor discordarem do mesmo mapa.

Passe a fatia inteira pela lista de [Quando parar e perguntar](#quando-parar-e-perguntar). **Pergunte tudo de uma vez, agora** — não no meio da implementação.

### 3. Escrever na ordem das camadas

De dentro para fora, porque cada passo só depende do anterior:

1. **Valor do core** e **tipo da API** — o valor do domínio e a forma do que atravessa a rede. Os que têm validação própria ganham teste pelo `/testar`.
2. **Migração** — `server/migrations/<timestamp>_<nome>.sql` (`sqlx migrate add <nome>`). Tabela ou coluna nova é pergunta.
3. **Domínio + teste** — a regra. O teste vem pelo `/testar server/src/modules/<m>/domain.rs`: cenários do contrato (feliz, borda, erro, **dono** e **versão**), **vermelho primeiro**, e a prova de que o teste morde.
4. **Repositório** — a trait e o `Pg…`, com o pool recebido pelo construtor. Toda consulta de dado de usuário tem `owner_id = $n` no `WHERE`.
5. **Erro** — as variantes que o domínio e o repositório devolvem, com o status no `IntoResponse`.
6. **Serviço + teste** — a orquestração e a ordem (persistir, depois responder), com o repositório e as portas por fake nomeado.
7. **Rotas** — extrator do tipo da API, `AuthUser`, uma chamada ao serviço.
8. **Fiação** — `router()` no `mod.rs` e o registro em `server/src/app/`. Depois, a integração em `server/tests/<m>.rs` (borda + repositório + isolamento por dono), pelo `/testar`.

### 4. Conferir a fatia

Clippy primeiro (`cargo clippy -p daidalos-server --all-targets -- -D warnings`), depois a conferência de camadas, por leitura com as receitas:

| categoria      | regra                              | receita                                                                                                                     |
| -------------- | ---------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `camadas`      | `sql-fora-do-repositorio`          | `grep -rn "sqlx::" server/src/modules` fora de `repository.rs`                                                              |
| `camadas`      | `dominio-com-io`                   | `async fn`, `sqlx`, `reqwest`, `tokio`, `std::fs` em `domain.rs`                                                            |
| `camadas`      | `dominio-com-relogio`              | `SystemTime::now`, `Utc::now`, `Instant::now` em `domain.rs` (o instante entra por parâmetro)                                |
| `camadas`      | `rota-com-logica`                  | `routes.rs` com `if`/`match` de negócio, cálculo ou mais de ~20 linhas por handler                                          |
| `camadas`      | `tipo-da-api-fora-do-api`          | `#[derive(Deserialize)]` ou `Serialize` de request/response declarado em `server/src/`                                      |
| `camadas`      | `porta-com-implementacao`          | `server/src/ports/` com `impl` concreto ou `use` de lib de terceiro                                                          |
| `camadas`      | `adaptador-fora-da-infraestrutura` | `impl <Porta> for` fora de `server/src/infrastructure/` (menos os fakes de teste)                                           |
| `dependencias` | `seta-invertida`                   | `domain.rs` que usa `service`, `routes` ou `repository`; `repository.rs` que usa `service`; módulo que usa `routes` de outro |
| `contrato`     | `identidade-do-payload`            | `owner_id`, `user_id`, `role` em struct do `crates/api` de request                                                          |
| `contrato`     | `consulta-sem-dono`                | consulta de dado de usuário sem `owner_id` no `WHERE`                                                                       |
| `contrato`     | `env-direto`                       | `std::env` fora de `server/src/config/`                                                                                     |
| `contrato`     | `panico-no-pedido`                 | `unwrap()`/`expect()` em caminho de request (o Clippy cobra `unwrap_used`)                                                  |
| `fatia`        | `modulo-sem-fiacao`                | `<m>::router()` não chamado em `server/src/app/` (`grep -rn "<m>::router" server/src/app`)                                  |
| `fatia`        | `dominio-sem-teste`                | `domain.rs` sem `mod tests` (nem `tests.rs` irmão)                                                                          |
| `fatia`        | `borda-sem-integracao`             | rota nova sem cenário em `server/tests/<m>.rs`                                                                              |

O achado é **hipótese**: abra o trecho, confirme e classifique. Falso positivo entra na conversa com o motivo, não some em silêncio.

### 5. Verificação (da raiz)

```bash
cargo test -p daidalos-server <testes da fatia>
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

Integração (borda + repositório + Postgres real) só quando a fatia tocou rotas, repositório, migração ou fiação, e sempre num Postgres descartável — a receita está em "Verificação por crate" da skill `testar`. Nunca contra o banco do compose de desenvolvimento.

### 6. Fechar

Repasse a conferência do passo 4: os achados da sua fatia sumiram e **nenhum novo apareceu**. Depois atualize `docs/context/<área>.md` (estrutura, rotas, tipos da API, tabelas, env) e a tabela de áreas do `AGENTS.md` se a área é nova. Commit pelo `/commit`.

## Quando parar e perguntar

Cada item abaixo é uma decisão que **não é sua**. Junte as que aparecerem e pergunte com `AskUserQuestion` no passo 2, com a recomendação do projeto na frente:

| Gatilho                                                                                       | Por que é pergunta                                                                                       |
| --------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| **Tabela, coluna, índice ou enum novo**                                                       | é migração (`server/migrations/`), entrega própria e irreversível em produção sem outra migração          |
| **Encanamento novo ou mudado** (`app/`, `database/`, `auth/`, `config/` do server)            | a forma do app, do pool e da sessão vale para todos os módulos (o que existe está em `docs/context/server.md`) |
| **Env var nova**                                                                              | entra no `server/src/config/`, no `.env.example`, no compose e em quem a recebe                           |
| **Mudança de contrato** (tipo da API, rota, status de erro)                                   | o contrato é o `daidalos-api`; quem consome muda junto ou quebra                     |
| **Mudança no `MapDocument`**                                                                  | é `schema_version` nova e migração no core; arquivos `.daidalos` antigos precisam continuar abrindo       |
| **Lib de terceiro nova**                                                                      | exige porta + adaptador, e a escolha da lib é do usuário                                                 |
| **Rota sem autenticação**                                                                     | é furo consciente na sessão, não detalhe de implementação                                                |
| **Dado que não filtra pelo dono da sessão**                                                   | isolamento por dono é a regra do servidor (CLAUDE.md); exceção (asset do pacote inicial) é decisão        |
| **Transação própria ou estado em memória** (cache, fila)                                      | o banco é a fonte; como os dois não divergem é decisão de arquitetura                                     |
| **Resposta antes de persistir, ou salvar sem `doc_version`**                                  | quebra a garantia de "salvo" do autosave e abre sobrescrita silenciosa                                    |
| **Regra nova: core ou domínio?**                                                              | regra que o app também calcula vai para o core; decisão de dono e de caso de uso fica no domínio do módulo |
| **Arquivo que não cabe em nenhuma camada**                                                    | camada nova é mudança de arquitetura, não decisão de tarefa                                               |

## Gotchas

- **A trait do repositório mora no módulo, não em `ports/`.** Porta é I/O que não é banco; o repositório é a fronteira do banco e tem o seu próprio lugar. O fake (`InMemory<M>Repository`) mora no `mod tests` do serviço ou no `test_support.rs` do server.
- **`async fn` em trait** precisa de `Send` para atravessar o `tokio::spawn` do Axum; se o compilador reclamar de `Send`, confira a versão da doc antes de adicionar `async-trait` (dependência nova é pergunta).
- **A conversão linha → domínio fica no repositório** (`impl TryFrom<UserRow> for User`), e a domínio → tipo da API num `impl From` no `domain.rs` ou no `service.rs` (o tipo do domínio é local, então a regra de órfão deixa). O tipo da API nunca chega ao repositório.
- **`404` e não `403` para dado de outro dono**: `403` confirma que o id existe. O teste de isolamento confere o status e que o corpo não cita o dono.
- **`deny_unknown_fields` não combina com `#[serde(flatten)]`.** Se o tipo precisar dos dois, é pergunta.
- **`sqlx::query!` confere o SQL contra o banco em tempo de compilação** e precisa do `DATABASE_URL` ou do cache `.sqlx/` (`cargo sqlx prepare`). Sem nenhum dos dois, o build quebra antes do teste. Hoje o server só usa `sqlx::query` (conferido em execução): adotar `query!` pede cache versionado e CI ajustado.
- **Erro de domínio que vira `500`** é variante sem status no `IntoResponse`. Toda variante nova entra no `match` do `into_response` — o compilador cobra o `match` exaustivo.

## Troubleshooting

- **Rota responde 404 sem chegar no handler**: `modulo-sem-fiacao` (o `router()` não foi registrado em `server/src/app/`) ou o caminho tem `/` a mais. `grep -rn "<m>::router" server/src/app`.
- **`error: set DATABASE_URL to use query macros online`**: falta o `DATABASE_URL` ou o `cargo sqlx prepare` depois da consulta nova.
- **`the trait bound … Handler<_, _> is not satisfied`**: um extrator do handler não implementa `FromRequestParts`/`FromRequest`, ou o `Json` não é o último argumento. O `#[axum::debug_handler]` mostra qual (só no desenvolvimento).
