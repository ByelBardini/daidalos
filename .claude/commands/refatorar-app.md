---
description: Refatora um alvo do app (Dioxus desktop + editor em SVG) pela skill refatorar, somando a lente da stack do app — o documento do mapa é a única fonte do desenho; edição só por comando do core, com undo/redo; conta mundo ↔ tela só na câmera; dado só pelos services (a biblioteca, pelo LibraryRepository sobre o SQLite local); regra que o servidor também usa no core, nunca reescrita; lib de terceiro no seu lugar. Diagnóstico → plano em fases de 5 arquivos → aprovação → execução.
argument-hint: [pasta ou arquivo dentro de app/ — ex.: app/src/editor]
allowed-tools: Skill, Read, Grep, Glob, Edit, Write, AskUserQuestion, Bash(cargo:*), Bash(cp:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(ls:*), Bash(find:*)
---

# /refatorar-app — Refatoração de um alvo do app

O fluxo é o da skill `refatorar`: Clippy no alvo → lentes por leitura → triagem no código → diagnóstico → plano em fases de até 5 arquivos → aprovação → execução fase a fase → docs. Este comando acrescenta o que o Clippy não enxerga: **as regras da stack do app**. Elas entram na triagem (passo 3 da skill) como achados próprios e no plano (passo 5) como critério de em qual pasta (e em qual camada: tela, editor, estado, serviço, core) cada trecho vai parar.

## Regras invioláveis

1. **O alvo precisa estar dentro de `app/`.** Alvo em `server/` → `/refatorar-server`. Alvo em `crates/` → a skill direto (`/refatorar <alvo>`). Alvo vazio → pergunte antes de qualquer coisa.
2. **Tudo que a skill proíbe continua proibido**: nada muda antes do plano aprovado; achado é hipótese; fases de 5 arquivos; comportamento não muda; bug vira teste de regressão e item separado.
3. **Mudança de contrato não é refatoração.** Tipo da API, rota, campo do `MapDocument` ou do pacote `.daidalos`: qualquer um que "precisaria" mudar vira item separado do plano, marcado **mudança de contrato**, com as duas pontas descritas (e a `schema_version`, quando é o documento), e fica para decisão do usuário.
4. **Estas libs não são as que você conhece.** Dioxus muda de API entre versões (signals, `use_resource`, roteador, `dx`). Antes de mexer em hook, rota ou evento, confira a versão do `Cargo.lock` e a doc dela (docs.rs, context7).

## Passo a passo

1. Invoque a skill com o alvo: `Skill(refatorar, args: "<alvo>")` e siga os sete passos dela.
2. Antes de abrir fonte, leia `docs/context/app.md` e o doc da área que a skill apontar (`leia antes:`). Sem doc da área, `docs/spec.md` §3 (arquitetura), §4 (modelo) e §5 (editor).
3. Na triagem, passe cada arquivo do alvo pela **Lente do app** abaixo. Achado da lente entra no diagnóstico na mesma forma dos do Clippy: `arquivo:linha`, o que está errado, a proposta concreta (para onde vai, com que nome, com qual teste).
4. No plano, cada fase diz em **qual pasta** cada trecho vai parar (tabela "Onde cada coisa mora").
5. A seção "Verificação" abaixo substitui a da skill para o app.

## Lente do app

### Onde cada coisa mora

| O que                                                                          | Onde                                            | Regra                                                                    |
| ------------------------------------------------------------------------------ | ----------------------------------------------- | ------------------------------------------------------------------------ |
| Raiz de composição: monta serviços, contexto, janela                           | `app/src/main.rs`                               | o único lugar que escolhe o adaptador de cada porta                      |
| Tela (biblioteca, editor; configurações depois)                                | `app/src/routes/`                               | compõe componentes; a lógica vai para `editor/`, `state/` ou o core      |
| Editor: viewport SVG, câmera, ferramentas, seleção, painéis                    | `app/src/editor/`                               | desenha o documento; edita só por comando do core                        |
| Componente compartilhado por 2+ telas                                          | `app/src/components/`                           | primitivas de layout e de painel                                         |
| Estado da aplicação (signals, contexto)                                        | `app/src/state/`                                | o documento salvo e a interação local separados                          |
| Dado: `LibraryRepository` (SQLite), texturas, objetos, atualização             | `app/src/services/`                             | a tela nunca fala com o banco nem lê arquivo direto                      |
| Texto da interface                                                             | `app/src/i18n/` (`.ftl`)                        | string de UI literal no RSX é achado                                     |
| Tokens do tema (cor, espaço, raio, fonte)                                      | `app/assets/` (variáveis CSS)                   | cor crua no componente é achado                                          |
| Regra do documento, geometria, snap, comando, render, exportação               | `crates/core`                                   | nunca reescrita no app                                                    |
| Forma do que passa pela porta da biblioteca                                    | `crates/api`                                    | struct local com os mesmos campos é duplicação                           |

### O documento é a fonte; o comando é o único caminho de edição

- **Toda edição é um comando do core** (spec §5, undo/redo). Componente ou ferramenta que muda o `MapDocument` direto (`doc.layers.push(…)` no app) é achado: o caminho é o comando, que entra na pilha de undo e marca o autosave.
- **O viewport desenha a partir do documento.** Estado visual guardado à parte (lista de paredes "já desenhadas", cópia do objeto para mostrar) que pode divergir do documento é achado. A exceção é a **prévia da interação** (a parede sendo desenhada, o objeto sendo arrastado), que vive separada e vira comando ao soltar ou é descartada.
- **Mundo ↔ tela só na câmera** (spec §4, unidade = 1 célula). Coordenada de tela guardada no documento ou no estado, ou conta de zoom/pan fora de `editor/camera`, é achado.
- **Regra no app que o core já tem** (snap, ponto na parede, bounds, conversão de unidade) é cópia: o caminho é chamar o core, nunca reescrever — senão o viewport e a exportação divergem.
- **Só o visível é renderizado** (spec §3): iterar todas as células ou todos os objetos a cada frame, sem recorte pelo viewport, é achado de desempenho.

### Dioxus

- Componente acima de 60 linhas úteis: procurar responsabilidades (estado, layout, ação, desenho), não picar por tamanho. Hook próprio acima de 30, o mesmo teste.
- Signal lido no corpo do componente que não precisa re-renderizar com ele (lido só num handler) é achado de re-render; a leitura vai para dentro do handler.
- `use_effect` que copia um signal para outro é estado duplicado: o caminho é `use_memo` ou derivar na hora.
- Recurso assíncrono (`use_resource`, `spawn`) que fala com o banco ou o disco direto em vez de passar pelo `services/` é achado.
- Estado vazio de **uma coleção** troca só o bloco dela; early return que descarta a coleção irmã é bug.
- Componente que só uma tela usa mora junto dela; compartilhado de verdade vai para `components/`.
- Função pura dentro de um arquivo de componente vai para um módulo irmão sem RSX, ou para o core, com teste sem UI.

### Interface

- Antes da triagem de qualquer componente com RSX, leia `docs/context/app/interface.md` (quando existir): direção, tema escuro, tokens, estados obrigatórios (vazio, carregando, erro, salvando) e o que só a leitura confere.
- Cor, espaçamento ou raio literal no `style`/`class` em vez da variável do tema; ícone de ação sem nome acessível (`aria-label`); texto de UI fora do Fluent; transição em tudo (`transition: all`). Cada um entra no diagnóstico com o token ou a propriedade que fica no lugar.

### Testes

- Unit no `mod tests` do arquivo (ou `tests.rs` irmão). Estado, câmera, ferramentas e seleção são testáveis sem UI: é lá que mora a lógica.
- Componente: renderizado por `dioxus-ssr` e conferido pelo texto visível, nunca por classe CSS. Spec de interação (clique, arraste) que exija runtime de desktop é pergunta: dependência nova.
- Repositório falso nomeado (`ScriptedLibraryRepository`) para tela que carrega dado; nada de banco real no teste de tela.

## Verificação (da raiz)

```bash
cargo test -p daidalos-app <testes tocados>
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

Ao fim de cada fase, re-rode o Clippy no crate e repasse a lente nos arquivos tocados: os achados tratados sumiram e nenhum novo apareceu.

## Docs

- Tela, editor, estado ou serviço mudou → `docs/context/app.md` e o doc da área (`editor.md`, `app/biblioteca.md`…), com a linha no índice do hub.
- Padrão errado corrigido → a seção "Armadilhas" do doc da área (ou `docs/context/app/armadilhas*.md`, quando o hub tiver subpasta).

## Alvo

$ARGUMENTS
