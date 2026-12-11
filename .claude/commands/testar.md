---
description: Escreve, completa ou audita os testes de um alvo de qualquer crate (crates/core, crates/api, server/, app/) pela skill testar, somando a lente de cada um — no core, regra pura e determinística, mais as imagens de referência da exportação; no api, só o tipo com validação própria; no server, o que é unit (domínio, serviço com fake de porta) e o que é integração (borda, repositório, autenticação, isolamento por dono); no app, estado e editor sem UI, e componente por SSR. É o passo "escrever o teste primeiro" de cada fase do /planejamento e o "função extraída ganha teste" do /refatorar. Cenários do contrato → vermelho → verde → prova de que o teste morde.
argument-hint: [arquivo, pasta ou teste, relativo à raiz — ex.: crates/core/src/geometry] [comportamento a provar, opcional — ex.: "a porta acompanha a parede quando o ponto se move"]
allowed-tools: Skill, Read, Grep, Glob, Edit, Write, AskUserQuestion, Bash(cargo:*), Bash(cp:*), Bash(sed:*), Bash(docker:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(ls:*), Bash(find:*)
---

# /testar — Testes de um alvo de qualquer crate

O fluxo é o da skill `testar`: auditoria → contexto da área → cenários do contrato → triagem → escrever/corrigir → vermelho → verde → prova de que o teste morde → auditoria de novo → docs. Este comando acrescenta o que a skill não sabe sozinha: **em qual camada de teste cada coisa é provada** em cada crate. A lente entra no passo 3 (qual cenário vira unit e qual vira integração) e no passo 6 (quando cada nível roda).

## Regras invioláveis

1. **O alvo precisa estar dentro de um crate.** Alvo vazio → pergunte antes de qualquer coisa. Alvo que atravessa crates (uma ação do editor que vira comando do core e é salva pela API) → uma rodada por crate, na ordem core → api → server → app, porque o core é a regra que os outros usam.
2. **Tudo que a skill exige continua valendo**: todo teste pode falhar; vermelho primeiro; cenário vem do contrato; fake nomeado; um cenário por teste; nada muda em produção de passagem.
3. **Teste não corrige bug.** Cenário prometido e não cumprido vira teste vermelho de regressão (com referência) e item separado. A correção é outra entrega; se veio de uma fase do `/planejamento`, é o passo 3 dela.
4. **Não há cobertura para perseguir.** A régua é a tabela de cenários. Nenhum teste nasce para "pintar linha".

## Passo a passo

1. Invoque a skill com o alvo e o comportamento (se houver): `Skill(testar, args: "<alvo> <comportamento>")` e siga os sete passos dela.
2. Antes de abrir fonte, leia o doc da área (`leia antes:`) **e** a seção "Testes" do `AGENTS.md`.
3. No passo 3 da skill (cenários do contrato), acrescente a coluna **camada** a cada cenário usando a lente abaixo.
4. Os comandos (teste isolado, crate, prova de que morde por cópia no scratchpad, Postgres descartável) estão em "Verificação por crate" da skill; a seção "Verificação" abaixo diz **quando** cada nível roda.

## Lente do core

| o que                                                         | camada | onde                                                  | fake                                                          |
| ------------------------------------------------------------- | ------ | ----------------------------------------------------- | ------------------------------------------------------------- |
| Newtype e valor (célula, cor, pixels por célula, id)          | unit   | `mod tests` do arquivo                                | nenhum; o construtor recusa citando o valor                   |
| Geometria e snap (ponto na parede, polígono, bounds, snap)    | unit   | `mod tests` do arquivo                                | nenhum; entrada → saída, com tolerância explícita de `f32`    |
| Comando e undo/redo (aplicar, desfazer, refazer, agrupar)     | unit   | `mod tests` do arquivo ou `crates/core/tests/`        | nenhum; documento de fábrica                                  |
| Migração do esquema (`schema_version` velha abre igual)        | unit   | `crates/core/tests/` com o JSON da versão antiga em `tests/fixtures/` | nenhum                                         |
| Pacote `.daidalos` (ida e volta, hash sem duplicar)           | unit   | `crates/core/tests/`                                  | nenhum; zip em memória                                        |
| Render e exportação                                           | golden | `crates/core/tests/golden/`                           | nenhum; PNG de referência com tolerância por pixel declarada |

- **Determinismo é cenário**: a mesma entrada dá o mesmo resultado (é o que faz o viewport e a exportação concordarem). Semente do pincel de dispersão entra por parâmetro; o nome do teste fixa o valor (`scatter_with_seed_7_places_the_same_three_objects`).
- **`f32` nunca com `==` cru**: compare com tolerância declarada no teste e nomeada (`const EPSILON`), ou em coordenadas já encaixadas no grid.
- **Imagem de referência muda só com motivo**: regravar o PNG é mudança de comportamento visível e vai dito no commit. A tolerância não sobe para "fazer passar".

## Lente do api

| o que                                                                 | camada | onde                     | fake                                                        |
| --------------------------------------------------------------------- | ------ | ------------------------ | ----------------------------------------------------------- |
| Tipo com validação própria (`TryFrom`, construtor, `serde(try_from)`) | unit   | `mod tests` do arquivo   | nenhum; o JSON que passa e o que é recusado, com a mensagem |

- `String` que o `serde` aceita é testar o `serde` — não ganha teste. O que vale provar é a regra acrescentada e que `deny_unknown_fields` recusa campo extra quando isso é segurança (um `owner_id` forjado no request).

## Lente do server

| o que                                                       | camada     | onde                                   | fake                                                                                           |
| ----------------------------------------------------------- | ---------- | -------------------------------------- | ---------------------------------------------------------------------------------------------- |
| **Domínio** (regra do caso de uso, dono, versão, limites)   | unit       | `mod tests` do `domain.rs`             | nenhum; valores de fábrica → decisão                                                           |
| **Serviço** (orquestração, ordem persistir → responder)     | unit       | `mod tests` do `service.rs`            | `InMemorySessionRepository`, `InMemoryUserRepository`, `FakeClock` que guardam o que receberam|
| Porta e adaptador (`server/src/infrastructure/`)            | unit       | `mod tests` do adaptador               | o contrato da porta; o adaptador real também na integração                                                  |
| **Borda HTTP**: tipo da API, status, erro → 4xx             | integração | `server/tests/<m>.rs`                  | nenhum: o `Router` real chamado por `tower::ServiceExt::oneshot`                               |
| **Repositório**, migração e **isolamento por dono**         | integração | `server/tests/<m>.rs`                  | Postgres descartável por `#[sqlx::test]`: **"o usuário B não vê o dado do A (404)"** é obrigatório para todo dado de usuário |
| Autenticação e sessão                                       | integração | `server/tests/auth.rs`                 | sessão real; o cenário negativo (sem token, token vencido) é o que prova a proteção           |

- **Unit não sobe Axum.** `UsersService::new(fakes)` direto. O fake guarda o que recebeu em campo próprio (o `verified` do `RecordingPasswordHasher`), para o teste asserir com `assert_eq!` do argumento, não só "foi chamado".
- **Ordem é cenário**: "a sessão é gravada antes de o token sair" se prova pela ordem gravada no fake.
- **Erro é asserido pela variante e pelo valor** (`assert!(matches!(err, SessionsError::InvalidCredentials { username } if username == "mestre"))`), porque é isso que a borda traduz em status.
- **Integração é cara**: um cenário por regra de contrato (status, forma, isolamento, autenticação, versão); a combinatória de valores fica no unit do domínio e do core.

## Lente do app

| o que                                                                    | camada     | onde                                   | fake                                                     |
| ------------------------------------------------------------------------ | ---------- | -------------------------------------- | -------------------------------------------------------- |
| Câmera (mundo ↔ tela, zoom no cursor, enquadrar)                         | sem UI     | `mod tests` do arquivo                 | nenhum                                                   |
| Ferramenta do editor (prévia, comando gerado ao soltar, cancelar)        | sem UI     | `mod tests` do arquivo                 | nenhum; documento de fábrica                             |
| Estado (autosave com debounce, indicador salvo/salvando/erro)            | sem UI     | `mod tests` do arquivo                 | `ScriptedLibraryRepository`, relógio falso               |
| Serviço (`LocalLibraryRepository` e stores: erro traduzido, versão)      | sem UI     | `mod tests` do arquivo ou `tests.rs`   | SQLite em memória ou pasta temporária; ids e relógio falsos |
| Componente (tela, painel)                                                | componente | `mod tests` do arquivo                 | renderizado por `dioxus-ssr`; serviço falso nomeado      |

- **Asserção pelo que o usuário vê**: o texto visível no HTML renderizado (título, rótulo, mensagem de estado), não classe CSS nem estrutura de `div`.
- **Os estados obrigatórios** (vazio, carregando, erro, salvando) são cenário de toda tela com dado.

## Verificação

Os comandos exatos estão em "Verificação por crate" da skill `testar`. Este comando decide **quando** cada nível roda:

1. **Sempre**: o teste isolado (vermelho, depois verde), a prova de que o teste morde, a auditoria no alvo sem achado novo e `cargo clippy --workspace --all-targets -- -D warnings`.
2. **Antes de fechar a rodada**: `cargo fmt --all --check` e `cargo test --workspace`.
3. **Integração do server só quando a fase tocou borda, repositório, migração, fiação ou autenticação**, e sempre no Postgres descartável da receita — nunca no banco do compose de desenvolvimento.
4. **Golden do core sempre que a fase tocou `render/`, `export/` ou o desenho de qualquer tipo de camada.**

Teste vermelho que não é o que você acabou de escrever é a seção "Teste quebrou: entender antes de corrigir" da skill: classifique (regressão, mudança de contrato, frágil, ambiental) antes de tocar no teste.

## Docs

- Fábrica ou fake compartilhado que mudou (`test_support.rs`, `tests/support/`) → seção "Testes" do doc da área.
- Padrão de teste ruim corrigido → a seção "Armadilhas" do doc da área (`docs/context/<área>/armadilhas*.md` ou a seção no `<área>.md`).

## Alvo

$ARGUMENTS
