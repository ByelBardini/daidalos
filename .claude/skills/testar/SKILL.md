---
name: testar
description: Escreve, completa ou audita os testes de um alvo (arquivo, pasta ou teste) de qualquer crate — crates/core, crates/api, server/ ou app/. Audita o lugar de cada teste, se cada fonte tem teste, se cada teste prova alguma coisa e se o nome descreve um cenário; levanta os cenários que a fonte promete antes de escrever qualquer teste e só dá o teste por pronto quando ele falha pela razão certa com o comportamento errado. Use quando o usuário pedir para testar, cobrir, escrever teste, revisar testes, corrigir um bug (regressão), investigar um teste quebrado ou falhando, ou quando uma fase do /planejamento ou do /refatorar pedir teste.
argument-hint: [arquivo, pasta ou teste, relativo à raiz do repo — ex.: crates/core/src/geometry] [comportamento a provar, opcional]
allowed-tools: Read, Grep, Glob, Edit, Write, AskUserQuestion, Bash(cargo:*), Bash(cp:*), Bash(sed:*), Bash(docker:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(ls:*), Bash(find:*)
---

# /testar — Testes que provam comportamento

O alvo chega em `$ARGUMENTS`: um arquivo ou pasta de `src/`, um arquivo de `tests/` ou o nome de um teste, mais (opcional) o comportamento que a fase quer provar. A auditoria é por leitura, com as receitas de `Grep` de cada categoria abaixo: onde o teste mora, se a fonte tem teste, se cada teste prova alguma coisa e se o nome descreve um cenário. O julgamento é seu: a auditoria é hipótese, o contrato da fonte é a régua. Todo caminho abaixo é relativo à **raiz do repositório**.

O objetivo não é "ter teste": é ter **um teste que quebra quando o comportamento quebra**. Teste que passa com a implementação apagada, que confere o que o fake devolveu ou que existe para subir número de cobertura não conta — sai ou vira teste de verdade.

> Um driver próprio (`cargo xtask testar <alvo>`, sobre `syn`) pode automatizar a auditoria quando houver testes em volume. Até lá, as receitas abaixo são a auditoria.

## Regras invioláveis

1. **Todo teste precisa poder falhar.** Antes de dar um teste por pronto, responda: _qual mudança no código de produção faz este teste ficar vermelho?_ Se a resposta é "nenhuma", "só apagar a função" ou "só se o fake mudar", o teste não prova nada e não entra.
2. **Vermelho primeiro.** Teste de comportamento novo roda e **falha pela razão certa** antes da implementação (é o TDD do `/planejamento`): falha no `assert`, não por erro de compilação. Para isso a função nasce com a assinatura e corpo `todo!()`, e o teste falha no `panic` do `todo!` ou no `assert` — o primeiro só vale enquanto a implementação não começou. Teste de bug **reproduz o bug** antes da correção e cita de onde veio (`// Regression: <o que quebrava> (#issue, SHA, data ou armadilha)`). Teste que já nasce verde precisa da prova de que falharia: quebre a regra de propósito, veja falhar, desfaça.
3. **Cenário vem do contrato, não da linha.** Os testes nascem da lista "o que esta fonte promete" (passo 3): entradas válidas, bordas, erros, o que ela recusa. Nunca de "esta linha ainda não está coberta".
4. **Lugar fixo** (CLAUDE.md): unit no `#[cfg(test)] mod tests` do próprio arquivo (ou no `tests.rs` irmão quando o arquivo passaria de 500 linhas); pela API pública em `<crate>/tests/`; integração do server (Router real, Postgres real) em `server/tests/`.
5. **A unidade roda de verdade; só as bordas são falsas.** I/O externo entra por **fake nomeado** que implementa a trait da porta (`struct InMemoryObjectStorage`), nunca uma closure solta nem um framework de mock gerando a trait inteira.
6. **Um cenário por teste, nome = situação + resultado**, em `snake_case`: `saving_with_a_stale_version_is_refused_with_stale_version`, não `test_save` nem `it_works`. Tabela de casos é um `const CASES` percorrido com a entrada na mensagem do `assert` (ou `rstest`, se o usuário aprovar a dependência).
7. **Nada muda em produção "de passagem".** Bug achado enquanto se testa vira teste de regressão vermelho e item separado; a correção é outra entrega (ou a fase seguinte do plano). `#[ignore]` só com o motivo no atributo (`#[ignore = "…"]`).

## Passo a passo

### 1. Fixar o alvo e o modo

Se `$ARGUMENTS` estiver vazio, pergunte o alvo. Ele define o modo:

| alvo                                                                   | modo          | produto                                                                               |
| ---------------------------------------------------------------------- | ------------- | ------------------------------------------------------------------------------------- |
| fonte sem teste, ou comportamento novo descrito no argumento           | **cobrir**    | testes novos com os cenários do contrato (vermelhos primeiro se a fonte ainda não existe) |
| fonte com `mod tests` ou teste em `tests/`                             | **completar** | os cenários que faltam + correção dos testes que não provam nada                      |
| arquivo de `tests/` ou nome de teste                                   | **auditar**   | diagnóstico dos testes + correção dos achados confirmados                             |

O comando `/testar` acrescenta a lente de cada crate (em qual camada cada cenário é provado); se esta skill foi invocada direto, leia a seção "Testes" do `AGENTS.md` antes de escrever.

### 2. Auditar e ler o contexto da área

`leia antes:` é derivado do caminho: o hub do crate e o doc da área. **Abra esses docs antes de qualquer fonte** — é onde estão as regras que os cenários precisam provar (de quem é o mapa, o que a versão protege, como a porta acompanha a parede). Sem doc da área, leia a seção correspondente de `docs/spec.md`.

Depois passe as categorias nos arquivos do alvo:

| categoria  | regra                                     | receita                                                                                                                                                       | severidade |
| ---------- | ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| `lugar`    | `teste-fora-do-lugar`                     | `#[test]` fora de `mod tests`, de `tests.rs` ou de `<crate>/tests/`                                                                                            | erro       |
| `lugar`    | `fake-da-unidade-sob-teste`               | o teste troca a própria unidade por um fake (o serviço testado recebe um "serviço falso")                                                                      | erro       |
| `espelho`  | `fonte-sem-teste`                         | arquivo de `src/` com `fn` pública ou regra (`if`, `match`, `?` com erro próprio) e sem `mod tests`, sem `tests.rs` e sem teste em `tests/` que o use          | aviso      |
| `prova`    | `teste-sem-assercao`                      | `#[test]` sem `assert`, `assert_eq!`, `assert_ne!`, `assert!(matches!(…))`, `#[should_panic]` nem `?` sobre um `Result` que é o próprio cenário                 | erro       |
| `prova`    | `assercao-tautologica`                    | `assert_eq!(x, x)`, `assert!(true)`, esperado calculado com a mesma função que está sendo testada                                                              | erro       |
| `prova`    | `eco-do-fake`                             | o teste confere exatamente o valor que ele mesmo pôs no fake, e a unidade não transforma nada                                                                  | aviso      |
| `prova`    | `so-verifica-chamada`                     | só confere que o fake foi chamado (`fake.calls == 1`), sem os argumentos nem o efeito                                                                          | aviso      |
| `prova`    | `assercao-fraca`                          | só `is_ok()`, `is_some()`, `!is_empty()` quando o valor é conhecido                                                                                             | aviso      |
| `prova`    | `should-panic-sem-mensagem`               | `#[should_panic]` sem `expected = "…"` (qualquer panic passa, inclusive o errado)                                                                               | aviso      |
| `prova`    | `teste-ignorado`                          | `#[ignore]` sem motivo                                                                                                                                          | aviso      |
| `cenarios` | `nome-sem-cenario`                        | nome que não diz situação + resultado (`test_1`, `works`, `basic`, `error`, `it_saves`)                                                                         | aviso      |
| `cenarios` | `cenario-longo`                           | teste acima de 40 linhas úteis                                                                                                                                  | info       |
| `cenarios` | `regressao-sem-referencia`                | teste de bug sem `#123`, SHA, data, `§` da spec ou "armadilha" no nome ou no comentário acima                                                                   | info       |

Receitas úteis:

```bash
grep -rn "#\[test\]" crates/core/src/geometry      # onde os testes estão
grep -rLn "mod tests" crates/core/src/geometry     # arquivos sem módulo de teste
grep -rn "#\[ignore\]$" crates server app           # ignore sem motivo
grep -rn "#\[should_panic\]$" crates server app     # should_panic sem expected
```

### 3. Levantar os cenários do contrato

Antes de escrever ou julgar qualquer teste, abra a fonte e liste **o que ela promete**, em tabela, no scratchpad ou na própria resposta:

| cenário                                   | entrada                                              | resultado observável                                   | tipo       |
| ----------------------------------------- | ---------------------------------------------------- | ------------------------------------------------------ | ---------- |
| porta encaixa no segmento sob o cursor    | parede `(0,0)→(4,0)`, cursor em `(2.1, 0.2)`         | abertura no segmento 0, posição `0.5`                  | feliz      |
| porta maior que o segmento                | segmento de 1 célula, porta de 2                     | `OpeningError::TooWide { width: 2.0, segment: 1.0 }`   | borda      |
| mover o ponto da parede leva a porta junto| abertura em `0.5`, ponto final vai para `(8,0)`      | abertura continua em `0.5` do novo segmento            | borda      |
| salvar com versão velha                   | `doc_version` 2, banco em 3                          | `MapsError::StaleVersion { expected: 3, got: 2 }`      | erro       |
| mapa de outro usuário                     | id existente, dono diferente da sessão               | `404`, nunca vaza que existe                           | isolamento |

Fontes dos cenários, nesta ordem: o doc da área e o `docs/spec.md` (regra de negócio), a assinatura e os tipos (o que entra, o que sai, as variantes do erro), os `return Err`, `?`, `if` e `match` da fonte (bordas e recusas), o teste existente (o que já está provado). Todo cenário de **erro** e de **borda** entra na lista; o feliz sozinho não é contrato. Cenário que a fonte promete e não cumpre é **bug**: regra 7.

Em modo **completar/auditar**, cruze a tabela com os testes existentes: cenário sem teste é o que falta; teste sem cenário na tabela é candidato a sair (ou a virar cenário nomeado).

### 4. Triagem dos achados

Para cada `erro` e `aviso`: abra o trecho com `Read` (offset/limit), confirme e classifique — confirmado, falso positivo (com o motivo) ou fora do escopo. Critérios que a receita não tem:

- **`eco-do-fake`** é aceitável quando a unidade só repassa e o nome diz isso (`list_returns_the_repository_maps_untouched`). Se ela filtra, ordena ou converte, o teste tem que conferir a transformação.
- **`so-verifica-chamada`** vira asserção dos argumentos gravados no fake (`assert_eq!(storage.put_keys, vec!["thumbs/maps/7.webp"])`) ou do efeito.
- **`assercao-fraca`**: `is_err()` não basta quando o erro tem variante; `assert!(matches!(err, X::Y { .. }))` com o campo que importa.
- **`assercao-tautologica`** com chamada dos dois lados (`assert_eq!(f(a), f(a))`) só prova determinismo; se é isso que o cenário quer (o render tem de dar a mesma imagem duas vezes), o nome diz.
- **`fonte-sem-teste`** em `routes.rs` e `repository.rs`: provados pela integração (`server/tests/`), com Router real e Postgres real; registre qual teste de integração cobre em vez de criar unit vazio. Dispensam teste: `mod.rs` de fiação, `main.rs`, arquivo só de tipos sem construtor que valida, tipo da API sem validação própria.

### 5. Escrever ou corrigir os testes

Anatomia de um teste que vale:

```rust
#[test]
fn saving_with_a_stale_version_is_refused_with_stale_version() {
    let stored = map_with_version(3);
    let result = check_version(&stored, DocVersion::new(2));
    assert!(matches!(
        result,
        Err(MapsError::StaleVersion { expected: 3, got: 2 })
    ));
}
```

- **Arrange** com fábrica (`test_support.rs` do crate, `tests/support/`) ou fake nomeado; literal inteiro de documento ou de linha do banco não entra no teste.
- **Act** uma vez; **assert** o resultado observável: retorno, variante do erro com o valor, texto renderizado, argumento gravado no fake, estado depois.
- O valor esperado é **escrito à mão** (`25`), nunca calculado com a mesma função ou copiado do fake.
- `f32` com tolerância declarada (`assert!((got - 0.5).abs() < EPSILON)`), nunca `assert_eq!` cru.
- Preparação repetida vai para fábrica; teste acima de 40 linhas úteis é dois cenários.

Anti-padrões que saem (o "testa por testar"):

| cheiro                                                                                    | por que não prova                     | o que fazer                                                         |
| ----------------------------------------------------------------------------------------- | ------------------------------------- | ------------------------------------------------------------------- |
| sem `assert`                                                                              | passa sempre                          | asserir o resultado ou apagar                                       |
| `assert_eq!(x, x)`                                                                        | compara a coisa com ela mesma         | esperado à mão                                                      |
| confere o que o fake devolveu                                                             | prova só que a chamada passou adiante | asserir a transformação                                             |
| só "foi chamado"                                                                          | qualquer argumento passa              | os argumentos gravados ou o efeito                                  |
| só `is_ok()`/`is_some()`                                                                  | qualquer valor passa                  | `assert_eq!` do valor                                               |
| `#[should_panic]` sem `expected`                                                          | o panic errado passa                  | `expected = "<trecho da mensagem>"`, ou trocar o panic por `Result` |
| testa a lib (`serde` lê JSON, SQLx devolve linha, Dioxus renderiza, tiny-skia desenha)   | prova a lib, não o projeto            | testar o que o projeto acrescenta                                   |
| testa detalhe interno (campo privado, ordem de chamadas internas)                         | quebra em refatoração sem bug         | testar pelo comportamento público do módulo                         |
| só o caminho feliz                                                                        | o bug mora na borda e no erro         | um teste por recusa e por limite                                    |
| teste criado para "cobrir a linha"                                                        | não corresponde a cenário nenhum      | achar o cenário; sem cenário, a linha é código morto (`/refatorar`) |

### 6. Verificar

Rode da raiz, nesta ordem:

1. **O teste novo/alterado sozinho** (comandos em "Verificação por crate"). Em modo cobrir de comportamento novo, ele **falha** aqui; confirme que a falha é a do `assert` (ou do `todo!` da regra 2), não erro de compilação de outro arquivo.
2. **A prova de que o teste morde** (regra 1): para cada regra nova provada, uma inversão proposital na fonte (`>` por `>=`, trocar a variante do erro) deixa o teste vermelho. Desfaça a inversão.
3. **Auditoria de novo no alvo**: os achados tratados sumiram e nenhum novo apareceu.
4. **`cargo clippy --workspace --all-targets -- -D warnings` + `cargo test --workspace`**: o `--all-targets` passa o Clippy nos testes também.

Se uma correção falhar duas vezes, pare, releia a fonte e o doc da área inteiros e diga qual premissa estava errada (CLAUDE.md).

### 7. Fechamento

Entregue: a tabela cenário → teste (o que ficou provado, o que ficou pendente e por quê); os achados descartados com o motivo em uma linha; bugs encontrados como itens separados com o teste de regressão vermelho que os prova. Padrão de teste ruim corrigido vai para a seção "Armadilhas" da área. Fábrica ou fake compartilhado que mudou entra no doc da área.

## Teste quebrou: entender antes de corrigir

Teste vermelho pode ser a regressão que ele existe para pegar. Antes de tocar no teste:

1. **Rode o teste isolado** (comandos abaixo). Falha só na suíte inteira é ordem, estado compartilhado ou carga, não regressão.
2. **Leia o `assert` que falhou e o `git diff`.** A linha do `assert` diz qual cenário quebrou; o diff diz se a mudança toca a regra.
3. **Classifique** e só então aja:

| o que aconteceu                 | sinal                                                                          | ação                                                                                                      |
| ------------------------------- | ------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------- |
| Regressão no código             | a mudança toca a regra e o cenário do teste continua desejado                  | corrigir o código; o teste fica como está                                                                 |
| Mudança de contrato intencional | o cenário antigo deixou de ser o comportamento pedido                          | atualizar a asserção **e** dizer na mensagem do commit qual comportamento mudou; `docs/context` acompanha |
| Teste frágil                    | quebra por rename, ordem de iteração de `HashMap`, texto de UI que não é o cenário | reescrever a asserção sobre o resultado observável; armadilha se for padrão                            |
| Ambiental                       | passa isolado; integração sem Postgres de pé; porta ocupada                    | ver Gotchas; reproduza num teste **não tocado** para provar                                               |

Teste que muda só por rename é ajuste; teste que muda de **asserção** é mudança de comportamento e precisa de justificativa explícita. Imagem de referência regravada é mudança de asserção. Nunca "arrume" o teste para passar sem saber qual linha da tabela é.

## Verificação por crate

```bash
cargo test -p daidalos-core geometry::                         # todos os testes de um módulo (filtro por caminho)
cargo test -p daidalos-core -- --exact geometry::opening::tests::opening_follows_the_moved_wall
cargo test -p daidalos-core --test golden                       # um arquivo de tests/
cargo test -p daidalos-core --doc                               # só os doctests
cargo test --workspace                                          # tudo
```

O nome do crate é o do `Cargo.toml` (`daidalos-core`), não a pasta. O filtro do `cargo test` casa por substring do caminho do teste; `--exact` pede o caminho inteiro.

Prova de que o teste morde (regra 1). O repo pode ter arquivo ainda não commitado, então a restauração é por cópia no scratchpad, nunca `git stash` nem `git checkout --`:

```bash
cp crates/core/src/geometry/opening.rs "$SCRATCHPAD/opening.rs.bak"
sed -i 's/position <= 1.0/position < 1.0/' crates/core/src/geometry/opening.rs
cargo test -p daidalos-core geometry::opening   # 1 failed: o cenário da borda
cp "$SCRATCHPAD/opening.rs.bak" crates/core/src/geometry/opening.rs
```

O `cargo-mutants` (`cargo mutants --file <arquivo>`) faz essa prova em lote, trocando operadores e retornos e dizendo quais mutações nenhum teste pegou. Instalar é pergunta para o usuário; até lá, a inversão à mão.

Integração do server: nunca contra o Postgres do compose de desenvolvimento. O `#[sqlx::test]` cria um banco novo por teste (e aplica as migrações) a partir do `DATABASE_URL`, então basta um servidor descartável numa porta própria, em memória:

```bash
MSYS_NO_PATHCONV=1 docker run -d --name daidalos-testar -e POSTGRES_USER=daidalos -e POSTGRES_PASSWORD=daidalos -e POSTGRES_DB=daidalos -p 5470:5432 --tmpfs /var/lib/postgresql/data postgres:17-alpine
export DATABASE_URL=postgres://daidalos:daidalos@localhost:5470/daidalos
# S3 descartável, só para os testes que falam com o storage
MSYS_NO_PATHCONV=1 docker run -d --name daidalos-testar-s3 -p 9470:9000 -e MINIO_ROOT_USER=daidalos -e MINIO_ROOT_PASSWORD=daidalos-dev-secret --tmpfs /data minio/minio server /data
export S3_ENDPOINT=http://localhost:9470 S3_BUCKET=daidalos-test S3_ACCESS_KEY_ID=daidalos S3_SECRET_ACCESS_KEY=daidalos-dev-secret
cargo test -p daidalos-server --test maps      # um arquivo de server/tests/
docker rm -f daidalos-testar daidalos-testar-s3
```

Golden da exportação: a imagem de referência mora em `crates/core/tests/golden/`; o teste compara com tolerância por pixel declarada no próprio teste e, quando falha, grava a imagem obtida ao lado (`*.actual.png`, fora do git) para comparar. Regravar a referência é passo consciente, dito no commit.

## Gotchas

- **Função asseguradora não é "sem asserção".** Função de teste cujo nome começa com `assert_`, `expect_` ou `check_` e que contém `assert` por dentro conta como asserção para quem a chama.
- **`?` num teste que devolve `Result` só prova que não deu erro.** Vale quando "não falha" é o cenário; quando o valor importa, o `assert_eq!` vem depois.
- **`#[sqlx::test]` precisa de `DATABASE_URL` no momento do teste** e das migrações em `server/migrations/`. Sem a variável, o teste falha antes do cenário: é ambiental, não regressão.
- **Teste em paralelo**: o `cargo test` roda os testes de um binário em threads. Estado global (variável de ambiente, arquivo fixo, porta fixa) quebra de forma intermitente; use pasta temporária por teste e nunca `std::env::set_var` em teste.
- **`HashMap` não tem ordem.** Asserção sobre a ordem de iteração é teste frágil; ordene antes ou use `BTreeMap` quando a ordem é contrato.
- **Componente do app é testado pelo HTML do `dioxus-ssr`**, conferindo o texto visível; interação (clique, arraste) se prova na ferramenta ou no estado, sem UI.
- **Caminho no Windows**: alvo relativo com barra normal. Saída longa do `cargo test`: redirecione para arquivo no scratchpad e leia depois.

## Troubleshooting

- **`error: no test target named …`**: o `--test` recebe o nome do arquivo de `tests/` sem `.rs`.
- **`running 0 tests`**: o filtro não casou; confira o caminho do módulo (`geometry::opening::tests::…`) com `cargo test -p <crate> -- --list`.
- **`error: package ID specification … did not match`**: o `-p` é o nome do crate do `Cargo.toml`, não a pasta.
- **`PoolTimedOut` / conexão recusada na integração**: o Postgres descartável não está de pé ou a porta é outra; `docker ps` e o `DATABASE_URL` exportado.
