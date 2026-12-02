# Tipografia

Hub: [`../design-system.md`](../design-system.md).

As mesmas famílias do Lorkarium, todas com licença OFL e **embutidas no app** em `app/assets/fonts/` (o app é desktop e não depende de rede para desenhar texto). Arquivos WOFF2 variáveis (eixo `wght`) e `@font-face` em `app/assets/theme.css`; origem e licenças em `app/assets/CREDITS.md`.

## Famílias

| Token | Família | Onde entra | Onde não entra |
| ----- | ------- | ---------- | -------------- |
| `--font-brand` | **Cinzel** 600 | só a assinatura `DAIDALOS` (caixa alta, `letter-spacing: 0.32em`) | qualquer outro texto |
| `--font-display` | **Cormorant Garamond** 600 (itálico disponível) | título de tela (Biblioteca, Exportar), nome do mapa no topo da biblioteca, vazio de lista | botão, rótulo, painel do editor |
| `--font-sans` | **Hanken Grotesk** 400–700 | interface inteira: botões, campos, painéis, menus, textos | — |
| `--font-mono` | **JetBrains Mono** 400–500, sem ligaduras | coordenadas, dimensões, pixels por célula, atalhos de teclado, tamanho de arquivo | texto corrido |

```css
:root {
  --font-brand: 'Cinzel', Georgia, serif;
  --font-display: 'Cormorant Garamond', Georgia, serif;
  --font-sans: 'Hanken Grotesk', system-ui, sans-serif;
  --font-mono: 'JetBrains Mono', Consolas, monospace;
}
code, kbd, .mono { font-variant-ligatures: none; }
```

Por que mono nas medidas: `l` e `1` distintos e dígitos de largura fixa, para a coordenada no rodapé não "dançar" enquanto o cursor anda. O mono do Lorkarium é o mesmo pelo mesmo motivo.

## Escala

| Uso | Família | Tamanho / peso | Detalhe |
| --- | ------- | -------------- | ------- |
| Título de tela | display | 32 / 600 | |
| Título de diálogo | display | 24 / 600 | |
| Título de painel (Camadas, Biblioteca de assets) | sans | 12 / 600 | caixa alta, `letter-spacing: 0.12em`, `muted-foreground` |
| Texto, campo, botão grande | sans | 15 / 400 (botão 600) | `line-height: 1.5` |
| Item de lista, controle do editor | sans | 13 / 500 | |
| Rótulo de campo | sans | 13 / 500 | `label` |
| Dica, texto auxiliar | sans | 12 / 400 | `muted-foreground` |
| Coordenada, cota, atalho | mono | 12 / 400 | `muted-foreground`; ativo em `foreground` |

## Regras

- Serifa só em título e na marca; corpo sempre na grotesca.
- Papel e estado são texto em caixa alta espaçada (`letter-spacing: 0.12em`), nunca etiqueta em pílula.
- Número que o usuário compara (pixels, células, porcentagem) usa `font-variant-numeric: tabular-nums` quando não está em mono.
- Atalho de teclado: `<kbd>` em mono 12, borda `input` de 1 px, raio 4 px.
- Separador de milhar e decimal em pt-BR (`1.680 × 1.120 px`, `12,5`): quem formata é o Fluent (`app/src/i18n/`), nunca a interface.
