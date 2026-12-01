# Grill — entrevista pela árvore de decisões

O objetivo é o entendimento comum antes da primeira linha do plano: cada decisão que o pedido deixa em aberto é resolvida, na ordem em que uma depende da outra. O que o código, a spec ou a pesquisa respondem não vira pergunta.

## A árvore

Desça nesta ordem. Um galho só abre depois que o de cima está fechado, porque a resposta de cima muda as perguntas de baixo.

1. **Escopo**: o que entra e o que fica de fora; uma entrega ou várias; em qual fase da spec (§10) cai.
2. **Comportamento**: o que acontece em cada ação, inclusive o caso de fronteira (camada travada, objeto fora da área de exportação, parede apagada com porta, mapa enorme, desfazer no meio de um arraste).
3. **De quem é o dado**: do dono da conta (hoje, o único usuário), do pacote inicial (leitura para todos) ou de ninguém (só local). O que muda quando houver mais usuários (spec §1, fora do escopo).
4. **Dado e contrato**: o que vai para o `MapDocument` (e se pede `schema_version` nova), o que vai para tabela, o que é só estado local do app; a rota e o tipo da API; o que entra no pacote `.daidalos`.
5. **Onde mora a regra**: core (o editor e a exportação, ou o app e o servidor, precisam concordar), domínio do módulo no server (dono, versão, limites) ou só o app (estado de interação).
6. **Tela**: o que aparece, onde, e a forma dos estados (o galho do `telas.md`).
7. **Teste**: a camada de cada cenário (SKILL.md, "Camadas dos cenários") e o que falta de ferramenta.

## Como perguntar

- **Explore antes de perguntar.** Leu o `docs/context` da área e o código antes da pergunta: a recomendação nasce do que existe, e uma pergunta que a leitura responderia é tempo do usuário jogado fora.
- **Uma pergunta por chamada** de `AskUserQuestion` quando a resposta abre galho (escopo, comportamento, dado). Até 4 na mesma chamada só para folhas independentes, cuja resposta não muda nenhuma outra (o texto de um botão, o limite de um campo, o atalho de teclado).
- **Recomendação primeiro**: a opção recomendada é a primeira, com "(Recomendado)" no rótulo; a `description` de cada opção diz a consequência prática, e a da recomendada, o porquê.
- **Conteste a contradição.** Resposta que bate na `docs/spec.md`, num `docs/context/` ou numa resposta anterior volta como pergunta, citando os dois lados ("a spec §4 diz que anotação nunca é exportada; a resposta 2 manda exportar as notas — qual vale?"). Não escolha em silêncio.
- **Estado obrigatório não é pergunta.** Vazio, carregando, erro, salvando e sem conexão sempre existem onde há dado. Pergunte só a forma, e só se houver mais de uma defensável (esqueleto × texto; desfazer a ação × manter com aviso).
- **Dependência nova (crate), tabela nova, env var, rota sem autenticação, dado sem filtro por dono, `schema_version` nova**: sempre pergunta, com o custo na descrição.

## Fechar a árvore

Quando nenhum galho tem decisão em aberto, mostre o resumo, um item por decisão, na ordem da árvore:

```
1. Escopo — <decisão>. Porque <motivo>. Fechou: <o que ela tirou da mesa>.
2. Comportamento — <decisão>. Porque <motivo>. Fechou: <…>.
```

E pergunte se está certo antes de escrever (`AskUserQuestion`: "Ok, escrever o plano (Recomendado)" / "Corrigir um item"). Correção reabre o galho do item e os de baixo dele. Só com o "ok" a pasta é escrita; o resumo vira a tabela "Decisões tomadas" do README.
