---
description: Refatora um alvo do server (Axum + SQLx + S3) pela skill refatorar, somando a lente da stack do server — a borda só extrai o tipo da API e o AuthUser e delega, regra no domain (sem I/O) ou no core, repositório só consulta, lib de terceiro atrás de porta, todo dado filtrado pelo dono da sessão. Diagnóstico → plano em fases de 5 arquivos → aprovação → execução.
argument-hint: [pasta ou arquivo dentro de server/ — ex.: server/src/modules/maps]
allowed-tools: Skill, Read, Grep, Glob, Edit, Write, AskUserQuestion, Bash(cargo:*), Bash(docker:*), Bash(cp:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(ls:*), Bash(find:*)
---

# /refatorar-server — Refatoração de um alvo do server

O fluxo é o da skill `refatorar`: Clippy no alvo → lentes por leitura → triagem no código → diagnóstico → plano em fases de até 5 arquivos → aprovação → execução fase a fase → docs. Este comando acrescenta o que o Clippy não enxerga: **as camadas do server e as regras de dado por dono**. Elas entram na triagem (passo 3 da skill) como achados próprios — pela conferência de camadas do `/desenvolver-server` — e no plano (passo 5) como critério de onde cada trecho vai parar.

## Regras invioláveis

1. **O alvo precisa estar dentro de `server/`.** Alvo em `app/` → `/refatorar-app`. Alvo em `crates/core` ou `crates/api` → a skill direto (`/refatorar <alvo>`). Alvo vazio → pergunte antes de qualquer coisa.
2. **Tudo que a skill proíbe continua proibido**: nada muda antes do plano aprovado; achado é hipótese; fases de 5 arquivos; comportamento não muda; bug vira teste de regressão e item separado.
3. **Mudança de contrato não é refatoração.** Tipo da API, rota, status de erro, tabela ou env var que "precisaria" mudar vira item separado do plano, marcado **mudança de contrato**, com as duas pontas (server e app) descritas, e fica para decisão do usuário. Refatorar o server nunca deixa o app quebrado — os dois consomem o mesmo `daidalos-api`.
4. **Migração não nasce de refatoração.** Coluna, índice ou tabela que "ajudaria" é entrega própria (`/desenvolver-server`).

## Passo a passo

1. Invoque a skill com o alvo: `Skill(refatorar, args: "<alvo>")` e siga os sete passos dela.
2. Antes de abrir fonte, leia `docs/context/server.md` **e** o doc da área (`leia antes:`). Sem doc da área, a seção correspondente de `docs/spec.md` (§8).
3. Passe também a **conferência de camadas** do `/desenvolver-server` (passo 4 dela) no mesmo alvo: camada pelo nome do arquivo, `use` que aponta para trás, módulo que não foi ligado.
4. Na triagem, passe cada arquivo do alvo pela **Lente do server** abaixo. Achado da lente entra no diagnóstico na mesma forma dos do Clippy: `arquivo:linha`, o que está errado, a proposta concreta (para qual camada vai, com que nome, com qual teste).
5. No plano, cada fase diz em **qual camada** cada trecho vai parar (tabela "Onde cada coisa mora").
6. A seção "Verificação" abaixo substitui a da skill para o server.

## Lente do server

### Onde cada coisa mora

O detalhe de cada camada está na skill `desenvolver-server`.

| O que                                                             | Onde                                                                 | Regra                                                                  |
| ----------------------------------------------------------------- | -------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Forma do que atravessa a rede (body, resposta, query)             | `crates/api/src/<área>.rs`                                           | `serde` + `deny_unknown_fields` + construtor que valida; sem regra     |
| Valor do domínio compartilhado (documento, geometria, newtypes)   | `crates/core`                                                        | imutável, construtor que recusa citando o valor                        |
| Regra do caso de uso (dono, versão, limites, permissão)           | `<m>/domain.rs`                                                      | funções puras: sem `async`, sem relógio, sem SQL                       |
| Consulta                                                          | `<m>/repository.rs`                                                  | trait + `Pg…`; recebe o pool/transação; filtra pelo dono               |
| Orquestração (repositório + domínio + porta)                      | `<m>/service.rs`                                                     | persiste antes de confirmar                                             |
| Borda HTTP                                                        | `<m>/routes.rs`                                                      | tipo da API, `AuthUser`, uma chamada, erro → status                    |
| Erro                                                              | `<m>/error.rs`                                                       | `thiserror`, valor citado, `IntoResponse`                               |
| Fiação                                                            | `<m>/mod.rs`, registrado em `server/src/app/`                        | monta o `Router` do módulo                                             |
| I/O que não é banco (storage, relógio, id, hash)                  | `server/src/ports/<x>.rs` + adaptador em `server/src/infrastructure/<x>/` | a lib só no adaptador                                             |
| Genérico sem domínio                                              | `server/src/lib/`                                                    | não conhece módulo nenhum                                              |
| Env                                                               | `server/src/config/`                                                 | `std::env` só lá                                                       |

### A borda só extrai e delega

- **Handler com `if` de negócio, cálculo ou mais de ~20 linhas**: item de plano. A decisão vai para o `domain.rs` (ou para o core, se o app também calcula); a orquestração, para o `service.rs`. A borda fica com extrator, `AuthUser`, uma chamada e o `?`.
- **Identidade nunca vem do payload**: quem pede é o `AuthUser` do extrator; o corpo só diz o que se pede. `owner_id`, `user_id` ou `role` num tipo de request é achado de segurança (`erro`), e a correção é mudança de contrato.
- **Persistir antes de confirmar**: resposta montada antes do `await` do repositório, ou upload confirmado antes do objeto existir no S3, é bug — teste de regressão e item separado.
- **Concorrência otimista**: salvar mapa sem conferir `doc_version` (ou conferindo fora da mesma consulta, com janela de corrida) é bug.

### Dado, transação e dono

- **Toda consulta de dado de usuário filtra pelo dono da sessão.** Repositório que busca mapa, pasta, tag ou asset só pelo id é achado de isolamento; o cenário "o usuário B não vê o mapa do A (404)" entra na integração.
- **SQL fora do repositório** (`sqlx::query` em service ou routes): o trecho vai para o repositório do módulo e o chamador recebe o tipo do domínio.
- **Repositório de outro módulo usado direto**: vira item de plano quando o módulo dono tem serviço — passa a expor por ele.
- **Transação**: quem abre é o serviço, pelo `server/src/database/`; transação aberta na borda é achado.
- **Asset do pacote inicial** (`owner_id` nulo) é leitura para todos e escrita para ninguém: consulta que deixa alterar é bug.

### Entrada, saída e erro

- Body, path e query só por tipo do `crates/api`. Struct `Deserialize` declarada no módulo do server vai para o `crates/api` — é mudança de contrato se o app ainda não a tem.
- Erro do módulo cita **o valor recebido e a forma esperada**; `NotFound` seco, sem o id, é achado. `unwrap()`/`expect()` em caminho de request é achado (`erro`).
- Log só por `tracing` (`#[instrument]`, `info!`, `error!`); `println!` sai. Senha, token e hash nunca entram em campo de log.

### Testes

- Unit no `mod tests` do arquivo (domínio, serviço com fakes nomeados); integração em `server/tests/` (Router + repositório + Postgres descartável por `#[sqlx::test]`).
- I/O externo por **fake nomeado** que implementa a trait inteira e guarda o que recebeu; nada de closure solta no lugar da porta.
- Teste que muda só por rename é ajuste; teste que muda de **asserção** é sinal de que o comportamento mudou. Pare e reveja a regra 4 da skill.

## Verificação (da raiz)

```bash
cargo test -p daidalos-server <testes tocados>
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

Integração só quando a fase tocou borda, repositório, migração ou fiação, e sempre no Postgres descartável da receita da skill `testar` — nunca no banco do compose de desenvolvimento. Ao fim de cada fase, re-rode o Clippy e a conferência de camadas no alvo: os achados tratados sumiram e nenhum novo apareceu.

## Docs

- Estrutura ou módulo mudou → `docs/context/server.md` e o doc da área.
- Padrão errado corrigido → a seção "Armadilhas" do doc da área (ou `docs/context/server/armadilhas.md`, quando o hub tiver subpasta).

## Alvo

$ARGUMENTS
