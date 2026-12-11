---
name: refatorar
description: Diagnostica e refatora um alvo (pasta ou arquivo) de qualquer crate do workspace — crates/core, crates/api, server/ ou app/. Roda o Clippy com os limites do projeto e o cargo-machete, passa as lentes que o compilador não vê (duplicação inclusive entre crates, lógica que já existe no core, lib de terceiro fora do lugar, nomes, comentários, interface), confirma cada achado no código e entrega um plano em fases de até 5 arquivos que só executa após aprovação. Use quando o usuário pedir para refatorar, limpar, revisar a qualidade, procurar duplicação ou "melhorar" uma pasta.
argument-hint: [pasta ou arquivo, relativo à raiz do repo — ex.: server/src/modules/sessions]
allowed-tools: Read, Grep, Glob, Edit, Write, AskUserQuestion, Bash(cargo:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(ls:*), Bash(find:*), Bash(wc:*)
---

# /refatorar — Diagnóstico e refatoração em fases

O alvo chega em `$ARGUMENTS`. O diagnóstico tem duas fontes: o **Clippy** (com os limites do `clippy.toml` e o `[workspace.lints]` do `Cargo.toml`, abaixo) e as **lentes por leitura**, que cobram o que nenhum lint vê — duplicação entre crates, regra que o core já tem, lib de terceiro fora do adaptador, a lente de interface do app. O grafo de crates já impede a seta invertida em tempo de compilação: o que sobra para a lente é o lugar **dentro** do crate. O julgamento é seu: o achado é hipótese, o código é a prova. Todo caminho abaixo é relativo à **raiz do repositório**.

> Um driver próprio (`cargo xtask refatorar <alvo>`, sobre `syn`) pode substituir as lentes por leitura quando o código crescer. Até ele existir, as receitas de `Grep` abaixo são a lente; regra que se repete em várias conversas é candidata a virar driver (`/melhorar-skills`).

## Regras invioláveis

1. **Diagnóstico antes de qualquer edição.** Nenhum arquivo muda até o plano ser aprovado. Nada de refatorar "de passagem" o que não está no plano.
2. **Achado é hipótese.** Cada aviso do Clippy e cada achado de lente é aberto no código e classificado: confirmado, falso positivo (com o motivo) ou fora do escopo. Só o confirmado entra no plano.
3. **Fases de até 5 arquivos** (CLAUDE.md). Cada fase termina com testes verdes, Clippy limpo e aprovação explícita. Não execute a fase 1 sem o "pode".
4. **Comportamento não muda.** Refatoração preserva contrato e testes existentes. Bug encontrado no caminho vira teste de regressão e item separado do plano, nunca correção silenciosa.
5. **Função extraída ganha teste**, no `mod tests` do arquivo para onde ela foi. O teste é escrito pelo `/testar <arquivo>` (skill `testar`): cenários do contrato, vermelho primeiro e a prova de que o teste morde. O plano da fase cita essa chamada no item "Testes".
6. **Docs acompanham.** Estrutura, contrato ou env alterados → atualizar `docs/context/<área>.md`; padrão errado corrigido → seção "Armadilhas" da área.
7. **`#[allow]` não é refatoração.** Calar um lint exige `reason = "…"` (o `allow_attributes_without_reason` cobra) e só entra no plano quando o motivo é real e está escrito.

## Pré-requisitos

Toolchain estável do Rust com `clippy` e `rustfmt` (`rustup component add clippy rustfmt`). O `cargo-machete` é opcional (`cargo install cargo-machete`); instalar ferramenta é pergunta para o usuário.

## Configuração das lentes automáticas

O `clippy.toml` da raiz guarda os limites do CLAUDE.md. Um crate pode ter o seu (o Clippy procura a partir da pasta do crate): `app/clippy.toml` sobe `too-many-lines-threshold` para 60 (teto de componente) e `crates/core/clippy.toml` acrescenta `disallowed-methods` com o relógio e o sorteio (`std::time::SystemTime::now`, `std::time::Instant::now`, `rand::thread_rng`), porque o core é determinístico.

Os níveis moram no `Cargo.toml` da raiz (criado na fase 0) e cada crate herda com `[lints] workspace = true`:

```toml
[workspace.lints.rust]
unsafe_code = "forbid"
missing_docs = "warn"
unreachable_pub = "warn"

[workspace.lints.clippy]
pedantic = { level = "warn", priority = -1 }
too_many_lines = "warn"
cognitive_complexity = "warn"
excessive_nesting = "warn"
unwrap_used = "deny"
expect_used = "warn"
panic = "deny"
todo = "warn"
unimplemented = "warn"
dbg_macro = "deny"
print_stdout = "warn"
print_stderr = "warn"
allow_attributes_without_reason = "deny"
min_ident_chars = "warn"
as_conversions = "warn"
module_name_repetitions = "allow"
```

`missing_docs` vale para os crates de biblioteca (`core`, `api`); os binários (`app`, `server`, `xtask`) o sobrescrevem para `allow` no próprio `[lints]`. O `xtask` também libera `print_stdout`.

## Passo a passo

### 1. Fixar o alvo

Se `$ARGUMENTS` estiver vazio, pergunte qual pasta ou arquivo refatorar. O alvo precisa estar dentro de um crate (`crates/core`, `crates/api`, `server/`, `app/`); pode ser um arquivo só.

### 2. Rodar as lentes e ler o contexto da área

`leia antes:` é derivado do caminho: o hub do crate (`docs/context/server.md`) e o doc com o nome da pasta ou módulo do alvo (`docs/context/editor.md`) ou o do assunto (`docs/context/server/auth.md` cobre `users` e `sessions`). **Abra esses docs antes de qualquer fonte** (regra do CLAUDE.md): é lá que está a decisão que explica o que parece cheiro mas é intenção. Sem doc da área, leia a seção correspondente de `docs/spec.md`.

```bash
cargo clippy -p daidalos-server --all-targets --message-format=short 2>&1 | grep 'server/src/modules/sessions'
cargo machete
```

O Clippy roda no crate inteiro; filtre a saída pelo caminho do alvo. `--message-format=short` imprime `arquivo:linha:coluna: aviso`, clicável. Para guardar e filtrar, redirecione para um arquivo no scratchpad.

Depois passe as **lentes por leitura** da tabela abaixo nos arquivos do alvo (`Grep` com as receitas; o resto é leitura).

**Categorias e de onde vem cada regra**

| categoria      | automático (Clippy, rustc, machete)                                                                                                                                                                                  | por leitura (receita)                                                                                                                                                                                                                                                                                       |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `arquitetura`  | o grafo de crates (o compilador recusa a dependência proibida); `disallowed_methods` do core; `print_stdout`/`dbg_macro`                                                                                            | lib de terceiro fora do lugar (`Grep "use tiny_skia\|tiny_skia::"` fora de `crates/core/src/render/`; o mesmo para `image`, `webp`, `sqlx`, `argon2`, `cargo_packager_updater`, `fluent` — a lista está no CLAUDE.md); `std::env::var` fora de `server/src/config/`; camada errada no server (conferência do `/desenvolver-server`); regra do app no lugar errado (lente do `/refatorar-app`) |
| `duplicacao`   | —                                                                                                                                                                                                                    | função homônima (`Grep "fn <nome>"` no workspace); struct do app ou do server que repete os campos de um tipo do `crates/api` ou do `crates/core`; bloco de 6+ linhas iguais a menos de literais; validação repetida no app e no server (é um construtor que falta no `api` ou no `core`)                 |
| `utilitarios`  | —                                                                                                                                                                                                                    | conta que o core já encapsula feita à mão (célula ↔ unidade, snap, `hypot`, bounds, conversão de cor); o mesmo cálculo em 2+ arquivos do alvo sem função comum; função genérica sem domínio presa num módulo de feature                                                                                    |
| `monoliticos`  | `too_many_lines` (20; 60 no app), `cognitive_complexity` (10), `excessive_nesting`, `too_many_arguments` (4), `struct_excessive_bools`, `fn_params_excessive_bools`                                                  | arquivo acima de 500 linhas com os testes (`wc -l`); módulo com responsabilidades misturadas (desenho + estado + rede no mesmo arquivo); `impl` com métodos de assuntos diferentes                                                                                                                         |
| `codigo-morto` | `dead_code`, `unused_imports`, `unused_variables`, `unreachable_code`, `unreachable_pub`, `todo`, `unimplemented`; `cargo machete` (dependência sem uso)                                                            | `pub` do core ou do api que nenhum outro crate usa (`Grep` no workspace); item usado só nos testes; código comentado (`Grep "^\s*//\s*(let\|fn\|if\|for\|use) "`); marcador `TODO`/`FIXME`/`XXX`                                                                                                        |
| `nomes`        | `disallowed_names` (`data`, `handler`, `manager`…), `min_ident_chars`, `many_single_char_names`, `redundant_else`, `as_conversions`, `cast_possible_truncation`, `unwrap_used`, `allow_attributes_without_reason`   | nome vago (`item`, `value`, `result`, `info`, `*Data`, `*Info`); número mágico (literal numérico fora de `const`, menos 0, 1, 2 e os da geometria do grid); mensagem de erro sem o valor recebido (`Grep '#\[error\("[^{]*"\)\]'`); arquivo ou pasta fora do `snake_case`                                  |
| `comentarios`  | `missing_docs` (item público sem `///`), `missing_errors_doc`, `missing_panics_doc`                                                                                                                                  | comentário que narra o código ou repete os identificadores da linha seguinte; `///` público sem bloco `# Examples`; comentário de seção (`// ===== Helpers =====`)                                                                                                                                       |
| `interface`    | —                                                                                                                                                                                                                    | só no app: cor crua (`Grep "#[0-9a-fA-F]{3,8}\b\|rgb\("` em `app/src/`), `transition: all`, botão de ícone sem `aria-label`, texto de UI literal no RSX fora do Fluent, valor arbitrário de espaço ou raio fora das variáveis do tema. A lista e os níveis moram em `docs/context/app/interface.md` (quando existir) |

### 3. Triagem no código

Para cada achado (os `deny` e `warn` do Clippy e os das lentes; os de `duplicacao` e `utilitarios` são os mais rentáveis): abra o trecho com `Read` (offset/limit), confirme e anote a classificação. Critérios que o lint não tem:

- **Duplicação**: só extrair quando as cópias mudariam juntas. Duas validações iguais no app e no server são um construtor que falta no `crates/api`; dois `if` parecidos com motivos diferentes não são.
- **Util genérico**: regra do documento, geometria, snap, render → `crates/core`; genérico sem domínio → o `src/lib/` do crate. Se já existe função com o mesmo papel, o caminho é chamar ou estender ela, nunca criar a terceira.
- **Monólito de componente**: procure responsabilidades (estado, layout, ação, desenho), não linhas. Componente de 70 linhas com uma responsabilidade fica (com `#[allow(clippy::too_many_lines, reason = "…")]` se passar do teto do crate).
- **Nome**: só proponha troca quando tiver o nome melhor na mão.
- **Código morto**: `dead_code` em item usado só por `cfg` de plataforma ou por macro não é morto; `pub` sem consumidor no core é API pública que nasceu antes da hora.
- **Pedantic**: o grupo `pedantic` tem falso positivo por desenho. `must_use_candidate`, `missing_errors_doc` e `doc_markdown` em código interno se tratam em lote, numa fase só de docs, ou se calam no `[workspace.lints]` com o motivo — decisão do usuário.
- **Interface** (só no app): antes de confirmar, leia `docs/context/app/interface.md`; a lente acusa o valor, o doc diz o token que entra no lugar. Cor nova é pergunta.
- **Arquitetura**: módulo do server que usa o repositório de outro módulo é acoplamento que o compilador permite; vira item de plano só se a área tiver dono claro.

### 4. Diagnóstico para o usuário

Entregue, nesta ordem: uma tabela de resumo (categoria × quantidade de achados confirmados); os achados **confirmados** agrupados por categoria, cada um com a proposta concreta (extrair X para `crates/core/src/geometry/y.rs` com teste Z; apagar W; mover V para `app/src/editor/`); e a lista do que foi descartado com o motivo em uma linha. Priorize: `deny` > `warn` > leitura; dentro de cada nível, arquitetura (lib fora do lugar, camada errada, identidade do payload) e duplicação entre crates > util do core ignorado > monólito > código morto > nome e comentário.

### 5. Plano em fases

Escreva o plano em `docs/plans/refatorar-<alvo-em-kebab>-<AAAA-MM-DD>.md` (mesma pasta do `/planejamento`). Cada fase tem no máximo 5 arquivos tocados e traz:

- **Arquivos** e a mudança em cada um.
- **Testes**: os que nascem (função extraída, pelo `/testar`) e os que se ajustam (`use`, nome). Bug encontrado → teste de regressão primeiro.
- **Verificação** (da raiz):

  ```bash
  cargo test -p daidalos-<crate> <testes tocados>
  cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
  ```

- **Docs**: o `docs/context/<área>.md` a atualizar, se estrutura ou contrato mudarem.

Pare aqui e peça aprovação com `AskUserQuestion` ("Executo a fase 1?"). Sem "pode", o produto desta skill é o plano.

### 6. Executar fase a fase

Para cada fase aprovada: aplique as mudanças; rode os testes; re-rode o Clippy e as lentes no alvo e confirme que os achados tratados sumiram **e nenhum novo apareceu**; commit pelo `/commit`; só então peça a próxima fase. Se um ajuste falhar duas vezes, pare, releia a seção inteira e diga qual premissa estava errada (CLAUDE.md).

### 7. Fechamento

Atualize `docs/context/<área>.md` (ou rode `/atualizar-contexto`) se a refatoração mexeu em estrutura, contrato ou env; registre em "Armadilhas" o padrão que causou a refatoração; liste as pendências (os achados não tratados) no fim do plano.

## Gotchas

- **O Clippy roda por crate, o alvo é uma pasta.** Filtre a saída pelo caminho; achado fora do alvo é contexto, não plano.
- **`cargo clippy` só reclama do que compilou.** Código atrás de `#[cfg(feature = "…")]` ou de plataforma (`cfg(windows)`) só aparece com a feature ou o alvo ligados (`--all-features`).
- **`excessive_nesting` conta blocos, não indentação.** O limiar do `clippy.toml` foi calibrado para "2 níveis dentro da função" do CLAUDE.md; se divergir do que a leitura mostra, ajuste o número pelo `/melhorar-skills`, não cale o lint.
- **`unreachable_pub` em binário** (`app`, `server`) acusa `pub` que deveria ser `pub(crate)`. É código morto de visibilidade: trocar não muda comportamento.
- **RSX conta linha.** O `rsx!` grande de um componente infla o `too_many_lines`; por isso o teto do app é 60, e componente legítimo acima disso leva `allow` com motivo.
- **Grep em Rust**: o `use` pode vir agrupado (`use tiny_skia::{Pixmap, Paint}`) ou com caminho completo no meio do código (`tiny_skia::Pixmap::new`). A receita procura os dois.
- **Caminho no Windows**: passe o alvo relativo com barra normal; o Clippy imprime `arquivo:linha` com barra normal, clicável no editor.

## Troubleshooting

- **`error: no such command: machete`**: o `cargo-machete` não está instalado; pule a linha ou pergunte se pode instalar.
- **`error reading Clippy's configuration file … unknown field`**: um campo do `clippy.toml` não existe na versão instalada do Clippy. Confira a versão (`cargo clippy --version`) e a lista de opções dela antes de remover o campo.
- **`package ID specification … did not match any packages`**: o nome do crate é o do `Cargo.toml` (`daidalos-server`), não a pasta.
