# Telas — mockup com os componentes reais

Toda tela nova ou mudada aparece antes das fases, para a surpresa vir no plano e não na implementação. O mockup é **ideia**: monta a tela com os componentes e o tema de verdade e dados fixos, sem `services/`, sem estado vivo e sem lógica. Leia `docs/context/app/interface.md` (quando existir) antes da primeira tela.

## Onde e como

- `docs/plans/<data>-<slug>/telas/<nome>.mockup.rs`, **uma tela por arquivo**, nome em `[a-z0-9-]` e um componente `pub fn Tela() -> Element`. Outros `.rs` da pasta são apoio (uma lista de dados, um pedaço repetido) e não viram rota.
- Usa `app/src/components/` e as variáveis de tema de `app/assets/`. Nada de `services/`, `state/` nem do viewport vivo: o que a tela nova vai ter de próprio é desenhado ali, na pasta das telas.
- **Dados fixos verossímeis em pt-BR**: nomes de mapa, pasta e asset de verdade ("Cripta do Rei Afogado", "Campanha de Ravenloft", "Pedra musgosa"), números plausíveis (30×20 células, 70 px por célula), texto do tamanho real (o nome comprido que quebra a linha também). Nada de "Lorem ipsum" nem "Item 1".
- **Os estados obrigatórios como telas próprias**: `<nome>-vazio`, `<nome>-erro`, e `-carregando`, `-salvando`, `-sem-conexao` quando a região os tem. Cada um com o texto final, não "mensagem de erro aqui".
- **Variantes** (`<nome>-a`, `<nome>-b`, no máximo 3) só quando o layout está em aberto no grill; senão, uma tela. Escolhida a variante, apague as outras antes de publicar de novo.
- Viewport do editor: o painel em volta e um retângulo com a cor de fundo do canvas no lugar do mapa (ou uma imagem exportada de um mapa de exemplo, quando a tela é sobre o que aparece nele).

## Antes de publicar

Confira cada tela contra o `interface.md`: a direção (tema escuro, tokens, espaçamento), os anti-padrões (painel dentro de painel, ícone decorativo, texto de enchimento, tudo centralizado), o texto (`…`, aspas curvas, verbo com objeto, números com largura fixa) e os estados obrigatórios. O que a regra proíbe e a tela precisa é pergunta do grill, não exceção silenciosa.

## Publicar

1. `cargo xtask mockup docs/plans/<data>-<slug>/telas docs/plans/<data>-<slug>/.mockup` (da raiz). O xtask monta um crate temporário que inclui as telas e depende do `daidalos-app` como biblioteca, renderiza cada uma por `dioxus-ssr` e grava um `index.html` autocontido (CSS do tema e fontes inline) com uma rota `#<nome>` por tela. A última linha do stdout é o caminho do `index.html`. A saída vai **dentro da pasta do plano**: o `publish_files` recusa arquivo fora do que a sessão pode anexar.
2. **Um artifact por plano.** Primeira vez: `mcp__claude-artifacts__publish_files` com só esse arquivo (`as: "index.html"`, `path`: o caminho absoluto do `.mockup/index.html`) e `title` "Telas — <título do plano>". Na volta (tela mudada, variante escolhida): `get_artifact` com o `slug` anotado no README para ter a `base_version`, e `publish_files` com o mesmo `slug`. Nunca um artifact novo por rodada.
3. No README, a seção `## Telas`: a linha `Artifact: <link>` e o `slug`, uma linha por tela (``- `#<nome>` — <o que mostra>``) e a **reação** do usuário a cada uma (aprovada, mudou o quê). O brief das fases de app copia esta seção inteira.

**Enquanto o `cargo xtask mockup` não existir** (ele nasce na fase 0 da spec, junto com o primeiro componente): a tela é um `.html` por arquivo em `telas/`, escrito à mão com o CSS do tema copiado de `app/assets/` (ou, antes dele, com um tema escuro provisório em variáveis CSS, como pede a spec §9), juntado num `index.html` só com uma rota `#<nome>` por tela. Diga no README que o mockup não usa os componentes reais.

O pane do navegador não abre `file://`: confira pelo artifact publicado. Tela que falha no build do xtask é `use` de `services`/`state`, ou nome fora de `[a-z0-9-]`.
