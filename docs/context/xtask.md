# xtask

Ferramentas do repositório, escritas em Rust e rodadas pelo Cargo: `cargo xtask <tarefa>`. Ficam fora dos crates do produto (o `xtask` não é dependência de ninguém) e podem imprimir no terminal, porque a saída é a interface delas.

## Como roda

- O alias mora em `.cargo/config.toml`: `xtask = "run --package xtask --"`. `cargo xtask` sem argumento (ou `help`, `--help`, `-h`) lista as tarefas e sai com `0`; tarefa desconhecida cita o nome digitado e sai com `1`.
- O crate é `xtask/` (bin só: `xtask/src/main.rs` despacha, um módulo por tarefa), membro do workspace e com os lints do `[workspace.lints]`. A saída usa `print!`/`eprintln!` com `#[expect(clippy::print_stdout | print_stderr, reason = …)]` na função que imprime, nunca liberado no crate inteiro.
- A lista de tarefas é a constante `TASKS` (nome, resumo) em `xtask/src/main.rs`; a ajuda sai dela, e o teste `usage_text_lists_every_task` cobra que toda tarefa apareça.

## Tarefas

| Tarefa | O que faz | Estado |
| ------ | --------- | ------ |
| `dev` | `cargo xtask dev`: o ambiente de desenvolvimento num comando (detalhe abaixo) | Pronta |
| `mockup` | `cargo xtask mockup <pasta das telas> [saída]`: renderiza cada `*.mockup.rs` com os componentes reais do `daidalos-app` num `index.html` autocontido (detalhe abaixo) | Pronta; usada pela skill `planejar` (`.claude/skills/planejar/telas.md`) |

## dev

- Ordem: cria o `.env` a partir do `.env.example` se não existe (avisa para trocar `DAIDALOS_ADMIN_PASSWORD`) → `docker compose -f infra/compose/compose.yaml up -d --wait` (Postgres na 5433, Garage) → `cargo build -p daidalos-server` → liga `target/debug/daidalos-server` com stdout e stderr em `target/dev/server.log` → `dx serve -p daidalos-app` interativo no terminal.
- Ao fim do `dx` (ou Ctrl+C) a API é derrubada; os containers ficam de pé (`docker compose -f infra/compose/compose.yaml down` para parar). API que caiu antes do app vira erro citando o log.
- A API roda pelo executável, não por `cargo run`: matar o `cargo` no Windows deixaria o server órfão segurando a 8790. Com `CARGO_TARGET_DIR` fora de `target/` o caminho do executável não bate.
- Módulo `xtask/src/dev/mod.rs`; a raiz vem do `mockup::workspace_root`.

## mockup

- **Entrada:** a pasta das telas de um plano. `<nome>.mockup.rs` é uma tela (nome em `[a-z0-9-]`, começando por letra ou dígito; outro nome é erro citando o arquivo) com `pub fn Tela() -> Element`; outro `.rs` da pasta é apoio (vira `mod`, não vira rota) e é visto como `crate::<nome>`. Pasta sem `*.mockup.rs` ou inexistente é erro citando o caminho.
- **Saída:** `[saída]/index.html` (padrão `target/mockup`), com o `theme.css` inline, cada `url('fonts/…')` em `data:` base64 e cada `src` que aponta para `app/assets/` (o `asset!` da marca no `TitleBar`, que fora do `dx` sai como caminho absoluto do arquivo) também em `data:`. Uma `<section id="<nome>" class="mockup-screen">` por tela em ordem de nome, uma navegação flutuante e um script que mostra a seção do `#hash` (a primeira, sem hash). `<script` vindo de tela sai escapado. **A última linha do stdout é o caminho do `index.html`**; o resto (compilação) vai ao stderr.
- **O crate temporário** (`xtask/src/mockup/scaffold.rs`): `target/xtask-mockup/crate/` com `[workspace]` próprio, `daidalos-app` e `daidalos-core` pelo caminho absoluto do workspace e `dioxus`/`dioxus-ssr` na versão do `[workspace.dependencies]` da raiz; o `Cargo.lock` do workspace é copiado para compilar as mesmas versões. O `main.rs` gerado tem um `#[path = "…"] mod` por arquivo da pasta e, por tela, um `VirtualDom` com o `Translator::pt_br()` no contexto, gravando `target/xtask-mockup/screens/<nome>.html`. O target dele é `target/xtask-mockup/target` (separado do workspace: o `cargo test` segura o lock do `target/`); a primeira vez compila o Dioxus inteiro (~1 min), depois é incremental.
- **Módulos:** `mockup/mod.rs` (argumentos, descoberta e `ScreenName`), `scaffold.rs` (manifesto, `main.rs` gerado, `cargo run`), `page.rs` (inline do tema e dos assets, base64 próprio, montagem do HTML). Exemplo de telas: `xtask/tests/fixtures/telas/` (`moldura.mockup.rs` + `apoio.rs`), usado pelo teste `xtask/tests/mockup.rs`.
- **Tela que não compila** aparece como erro do compilador no stderr, com o caminho do arquivo da pasta das telas; o xtask sai `1` citando o crate temporário. Como o crate compila o `daidalos-app` do checkout, um erro no app (outra edição em curso) também derruba o mockup.

## Acrescentar uma tarefa

1. Um módulo por tarefa em `xtask/src/<tarefa>/`, com a lógica testável separada do que toca disco ou processo.
2. Uma linha em `TASKS` e um braço no `match` do `main`.
3. Dependência nova: versão em `[workspace.dependencies]` da raiz, `<crate>.workspace = true` no `xtask/Cargo.toml`.
4. Uma linha na tabela acima.
