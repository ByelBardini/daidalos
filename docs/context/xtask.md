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
| `installer-art` | Grava a marca do instalador NSIS em `app/installer/art/` (detalhe abaixo) | Pronta |
| `opening-art` | Grava os sete sprites de porta e janela em `app/assets/openings/` (detalhe abaixo) | Pronta |
| `release-version` | A próxima versão pelos commits desde a última tag; saída vazia quando não há o que publicar (detalhe abaixo) | Pronta |
| `release-notes` | As notas em Markdown dos commits desde a última tag | Pronta |
| `latest-json` | `cargo xtask latest-json <versão> <instalador> <sig>`: grava o `latest.json` do updater ao lado do instalador e imprime o caminho | Pronta |
| `stamp-version` | `cargo xtask stamp-version <versão>`: troca a versão de `[workspace.package]` no `Cargo.toml` da raiz | Pronta |

## dev

- Roda `dx serve -p daidalos-app` interativo no terminal, a partir da raiz do workspace, e nada mais: o app guarda os dados no computador, então não há banco, storage nem API para subir. Argumento extra é recusado; `dx` que falha vira erro citando o comando.
- Módulo `xtask/src/dev/mod.rs`; a raiz vem do `mockup::workspace_root`.

## release

- Módulo `xtask/src/release/`, usado pelo workflow de release. As tags são `vX.Y.Z`; tag fora do formato é ignorada, e só valem as alcançáveis do `HEAD`. A leitura do git passa pela porta `ReleaseHistory` (`history.rs`, fake `FakeHistory`) e precisa do histórico inteiro (`fetch-depth: 0` no CI, **nos dois jobs**: as notas do `latest.json` saem do git).
- **Versão:** só `feat`, `fix`, `perf` ou breaking (`tipo!:` ou rodapé `BREAKING CHANGE:`) pedem release; merges são ignorados. Sem tag → `0.1.0`. `feat` ou breaking sobe o minor (em 1.x em diante, breaking sobe o major); `fix`/`perf` o patch. Sem nada a publicar: stdout vazio e código `0`.
- **Notas:** seções "Novidades", "Correções" e "Desempenho", só com `feat`, `fix` e `perf` (um breaking de outro tipo publica versão sem linha nas notas).
- **`latest.json`:** `version`, `notes`, `pub_date` (RFC 3339, UTC) e `platforms."windows-x86_64"` com `url` (asset da tag `v<versão>` no repositório do `Cargo.toml`), `signature` (conteúdo do `.sig`, sem espaços nas pontas) e `format: "nsis"`. Recusa, citando o caminho, instalador ausente, `.sig` ausente ou vazio, e nome de instalador com caractere fora de `[A-Za-z0-9._-]` (o GitHub renomearia o asset e a URL quebraria).
- **`stamp-version`** só edita o arquivo (sem commit) e mantém o fim de linha.
- `<versão>` é `X.Y.Z`, sem o `v`.

## installer-art

- `cargo xtask installer-art` (sem argumento): compõe `app/assets/brand/png/` (a asa de `daidalos-icon-512.png` em cima, o nome recortado de `daidalos-lockup.png` em ouro embaixo, como na tela aprovada) sobre `--color-panel` e grava `hero-{100,125,150,200}.bmp` em `app/installer/art/`: BMP de 24 bits, 288×144 vezes a escala. Os BMPs são versionados; rode de novo só se a marca ou as cores mudarem.
- Módulo `xtask/src/installer_art/`; é o único lugar que liga a feature `bmp` do `image`. Os testes dele também conferem o contrato do NSIS (hooks e `staged_files` no template, `/P` e `/R`, o único `RMDir` dos dados atrás da caixa, BOM nos arquivos com acento).

## opening-art

- `cargo xtask opening-art` (sem argumento): desenha por código e grava em `app/assets/openings/` `porta-{madeira,reforcada,dupla,grade}.png` e `janela-{vidro,grades,venezianas}.png`: RGBA 280×160 (280 px = 1 célula de largura de folha), só a folha ou o vidro, **sem batentes**, dobradiça à esquerda e maçaneta embaixo. Os 70 px de cada ponta não esticam no mapa: ferragem redonda mora neles. `porta-dupla` é uma folha só (o desenho no mapa a repete espelhada). Os PNGs são versionados; o teste `versioned_sprites_match_the_generator` cobra rodar a tarefa depois de mexer no desenho.
- Módulo `xtask/src/opening_art/`: `canvas.rs` (desenha em 4x e reduz com média pesada pelo alfa; contas só em inteiros, sem sorteio, para os bytes serem os mesmos; sombra leve abaixo do que é opaco), `doors.rs` e `windows.rs`.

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
