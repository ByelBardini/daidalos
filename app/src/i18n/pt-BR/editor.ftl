## Moldura do editor: textos exatos das telas aprovadas
## (docs/plans/2026-12-01-base-do-repositorio/telas/index.html).
## Número passa pelo formatador pt-BR do bundle (app/src/i18n/number.rs).

app-name = Daidalos

## Barra de título

editor-breadcrumb-library = Biblioteca
editor-untitled-map = Mapa sem nome
editor-undo = Desfazer (Ctrl+Z)
editor-redo = Refazer (Ctrl+Y)
editor-crumb-opening = Abrindo…
editor-crumb-not-found = Mapa não encontrado
editor-crumb-unavailable = Mapa indisponível

## Salvamento (barra de título, aviso no topo do viewport e saída)

editor-save-saved = Salvo
editor-save-saving = Salvando…
editor-save-failed = Não salvo
editor-save-stopped = Salvamento parado
editor-save-storage = Erro ao salvar: não deu para gravar neste computador. Tentamos de novo em { $seconds } s; não feche o app até salvar.
editor-save-conflict = Este mapa mudou em outra janela do Daidalos. O salvamento parou para não apagar o que foi feito lá; recarregue para continuar (as mudanças daqui se perdem).
editor-save-gone = Este mapa não está mais aqui. Ele foi apagado ou movido para a lixeira em outro lugar.
editor-save-retry = Tentar agora
editor-save-reload = Recarregar o mapa
editor-save-stopped-hint = Edição parada: recarregue o mapa para continuar.
editor-leave-title = Sair sem salvar?
editor-leave-text = As últimas mudanças em “{ $name }” não foram salvas. Se sair agora, elas se perdem.
editor-leave-stay = Ficar no mapa
editor-leave-confirm = Sair sem salvar

## Abrir o mapa (/maps/:id)

editor-map-opening = Abrindo o mapa…
editor-map-not-found-title = Este mapa não está mais aqui
editor-map-not-found-text = Ele foi apagado ou movido para a lixeira.
editor-back-to-library = Voltar à biblioteca
editor-map-failed = Não deu para abrir este mapa neste computador.
editor-map-retry = Tentar de novo

## Barra de ferramentas: nome, dica do rodapé e o rótulo acessível com o atalho

editor-tools = Ferramentas
editor-tool-with-shortcut = { $name } ({ $shortcut })
editor-tool-select = Selecionar
editor-tool-select-hint = Clique numa forma para selecionar · arraste para selecionar em caixa
editor-tool-hand = Mão
editor-tool-hand-hint = Arraste para mover a vista
editor-tool-brush = Pincel
editor-tool-brush-hint = Arraste para pintar · [ ] ou Shift+roda mudam a largura · Esc desiste do traço
editor-tool-cell = Célula
editor-tool-cell-hint = Arraste para pintar células · [ ] ou Shift+roda mudam o tamanho
editor-tool-eraser = Borracha
editor-tool-eraser-hint = Arraste para apagar · [ ] ou Shift+roda mudam a largura · Esc desiste
editor-tool-eraser-item-hint = Clique ou arraste para apagar o item de cima
editor-tool-eraser-wall-hint = Arraste para recortar a parede · sobre uma porta ou janela, sai só ela
editor-tool-eraser-wall-item-hint = Clique ou arraste para tirar a parede · sobre uma porta ou janela, sai só ela
editor-tool-eraser-marker-hint = Clique ou arraste para apagar o que estiver sob o cursor
editor-tool-rectangle = Retângulo
editor-tool-rectangle-hint = Arraste para traçar o retângulo · Shift faz um quadrado · Alt inverte o snap
editor-tool-ellipse = Elipse
editor-tool-ellipse-hint = Arraste para traçar a elipse · Shift faz um círculo · Alt inverte o snap
editor-tool-polygon = Polígono
editor-tool-polygon-hint = Clique ponto a ponto · clique no primeiro ponto, dê duplo clique ou Enter para fechar · Backspace tira o último ponto · Esc desiste
editor-tool-wall = Parede
editor-tool-wall-hint = Clique para pôr pontos · duplo clique ou Enter termina · clique no primeiro ponto fecha · Backspace tira o último ponto · Esc desiste
editor-tool-object = Objeto
editor-tool-object-hint = Clique coloca · Shift+roda gira · Alt+roda escala · X e Y espelham
editor-tool-scatter = Dispersão
editor-tool-scatter-hint = Arraste para espalhar · clique nos objetos do painel para somar ou tirar · Shift+roda muda o raio
editor-tool-light = Luz
editor-tool-light-hint = Clique para pôr a luz · Shift+roda muda o raio
editor-tool-area-light = Área de luz
editor-tool-area-light-hint = Arraste para desenhar a área
editor-tool-note = Nota
editor-tool-note-hint = Clique para pôr uma nota · arraste um pino para mover · Alt inverte o snap
editor-note-selection-hint = Arraste para mover · Del apaga · Ctrl+C copia
editor-panel-notes = Notas
editor-notes-list = Notas do mapa
editor-notes-untitled = Sem texto
editor-notes-empty = Nenhuma nota neste mapa.
editor-notes-empty-detail = Escolha a ferramenta Nota (N) e clique onde quer deixar o lembrete.
editor-note-card-title = Nota { $number }
editor-note-card-close = Fechar
editor-note-card-text = Texto da nota
editor-note-card-count = { $length } / { $max }
editor-note-card-too-long = A nota passou de { $max } caracteres. Corte { $excess } para guardar o texto.
editor-note-card-delete = Apagar nota
editor-note-icon-note = Nota
editor-note-icon-danger = Perigo
editor-note-icon-treasure = Tesouro
editor-note-icon-enemy = Inimigo
editor-note-icon-secret = Segredo
editor-note-icon-key = Chave
editor-note-color-gold = Dourado
editor-note-color-red = Vermelho
editor-note-color-green = Verde
editor-note-color-blue = Azul
editor-note-color-purple = Roxo
editor-note-color-bone = Osso
editor-note-color-other = Outra cor
editor-scatter-empty-hint = Escolha um ou mais objetos no painel para espalhar
editor-tool-opening = Porta/Janela
editor-tool-opening-hint = Passe o mouse sobre uma parede para encaixar · clique para colocar · arraste para escolher a largura

## Camada ativa que recusa desenho e seleção (dica do rodapé)

editor-layer-blocked-none = Crie uma camada para desenhar.
editor-layer-blocked-locked = A camada “{ $name }” está travada: destrave para desenhar ou selecionar.
editor-layer-blocked-hidden = A camada “{ $name }” está oculta: mostre para desenhar ou selecionar.
editor-layer-blocked-walls-only = Paredes só vão numa camada de paredes. Escolha a camada Paredes ou crie uma com o +.
editor-layer-blocked-floor-only = Pintura e formas só vão numa camada de chão. Escolha uma camada de chão ou crie uma com o +.
editor-layer-blocked-objects-only = Objetos só vão numa camada de objetos. Ative uma ou crie com o + em Camadas.
editor-layer-blocked-lighting-only = Luzes e áreas de luz só vão numa camada de iluminação. Escolha uma camada de iluminação ou crie uma com o +.
editor-layer-blocked-notes-only = Notas só vão numa camada de notas. Escolha uma camada de notas ou crie uma com o +.

## Barra do pincel, da célula e da borracha

editor-paint-color = Cor da tinta: { $hex }
editor-paint-texture = Textura da tinta: { $name }
editor-paint-picker = Tinta
editor-paint-width = Largura
editor-paint-softness = Desfoque
editor-paint-size = Tamanho
editor-paint-mode = O que apagar
editor-paint-mode-piece = Por onde passa
editor-paint-mode-item = Item inteiro

## Painel Camadas

editor-panel-layers = Camadas
editor-layers-new = Nova camada
editor-layers-new-base = Camada
editor-layers-new-base-walls = Paredes
editor-layers-new-base-objects = Objetos
editor-layers-new-base-lighting = Iluminação
editor-layers-new-base-notes = Notas
editor-layers-new-menu = Tipo da nova camada
editor-layers-new-floor = Camada de chão
editor-layers-new-walls = Camada de paredes
editor-layers-new-objects = Camada de objetos
editor-layers-new-lighting = Camada de iluminação
editor-layers-new-notes = Camada de notas
editor-layers-kind-floor = Chão
editor-layers-kind-walls = Paredes
editor-layers-kind-objects = Objetos
editor-layers-kind-lighting = Iluminação
editor-layers-kind-notes = Só do mestre
editor-layers-delete = Apagar a camada “{ $name }”
editor-layers-delete-none = Apagar a camada
editor-layers-list = Camadas, de cima para baixo
editor-layers-grip = Arraste para reordenar
editor-layers-name = Nome da camada
editor-layers-hide = Ocultar “{ $name }”
editor-layers-show = Mostrar “{ $name }”
editor-layers-lock = Travar “{ $name }”
editor-layers-unlock = Destravar “{ $name }”
editor-layers-opacity = Opacidade
editor-layers-opacity-of = Opacidade da camada “{ $name }”
editor-layers-opacity-value = { $percent } %
editor-layers-empty = Nenhuma camada.
editor-layers-empty-detail = Crie uma camada para desenhar.

## Painel Iluminação do mapa

editor-panel-lighting = Iluminação do mapa
editor-lighting-enable = Iluminar o mapa
editor-lighting-off-note = Desligada: o mapa aparece sem luz nem sombra. As luzes e áreas ficam guardadas.
editor-lighting-presets = Ambiente do mapa
editor-lighting-day = Dia
editor-lighting-dusk = Entardecer
editor-lighting-night = Noite
editor-lighting-pitch = Breu
editor-lighting-darkness = Escuridão
editor-lighting-darkness-value = { $percent } %
editor-lighting-color = Cor do ambiente
editor-lighting-color-of = Cor do ambiente: { $hex }

## Barra da luz (próxima luz)

light-bar-next = Próxima luz
light-bar-radius = Raio
light-bar-softness = Suavidade
light-bar-intensity = Intensidade
bar-number-of = { $name }: valor
bar-number-percent = %
light-bar-color = Cor da luz
light-bar-color-of = Cor da luz: { $hex }

## Barra da área de luz (próxima área)

area-bar-next = Próxima área
area-bar-shape = Forma da área
area-bar-effect = Efeito da área
area-bar-ambient = Ambiente
area-bar-magic-darkness = Escuridão mágica
area-bar-light = Luz
area-bar-darkness = Escuridão
area-bar-color = Cor da área
area-bar-color-of = Cor da área: { $hex }

## Barra de estilo (próxima forma e seleção)

editor-style-bar = Estilo da forma
editor-shape-fill = Preenchimento
editor-shape-stroke = Contorno
editor-shape-fill-color = Cor do preenchimento: { $hex }
editor-shape-stroke-color = Cor do contorno: { $hex }
editor-shape-color-mixed = várias
editor-shape-fill-picker = Cor do preenchimento
editor-shape-stroke-picker = Cor do contorno
editor-shape-stroke-width = Espessura do contorno
editor-stroke-thin = Fina
editor-stroke-medium = Média
editor-stroke-thick = Grossa
editor-stroke-heavy = Muito grossa

## Barra da parede (próxima parede)

editor-wall-bar = Estilo da parede
editor-wall-next = Próxima parede
editor-wall-thickness = Espessura
editor-wall-thickness-group = Espessura da parede
editor-wall-color-label = Cor
editor-wall-color = Cor da parede: { $hex }
editor-wall-texture = Textura da parede: { $name }
editor-wall-picker = Cor da parede

## Barra e prévia da porta e da janela

editor-opening-bar = Abertura
editor-opening-next = Próxima abertura
editor-opening-kind = Tipo da abertura
editor-opening-door = Porta
editor-opening-window = Janela
editor-opening-open = Aberta
editor-opening-flip-hinge = Trocar o lado da dobradiça (X)
editor-opening-flip-side = Trocar o lado de abrir (Y)
editor-opening-sprites = Desenho da abertura
editor-opening-sprite-door-wood = Porta de madeira
editor-opening-sprite-door-reinforced = Porta reforçada
editor-opening-sprite-door-double = Porta dupla
editor-opening-sprite-door-grate = Grade de ferro
editor-opening-sprite-window-glass = Janela de vidro
editor-opening-sprite-window-bars = Janela com grades
editor-opening-sprite-window-shutter = Janela com venezianas
editor-opening-width = { $cells ->
    [1] 1 célula
   *[other] { $cells } células
}
editor-opening-hint-none-door = Passe o mouse sobre uma parede para encaixar a porta.
editor-opening-hint-none-window = Passe o mouse sobre uma parede para encaixar a janela.
editor-opening-hint-door = Clique para colocar a porta · clique e arraste para escolher a largura
editor-opening-hint-window = Clique para colocar a janela · clique e arraste para escolher a largura
editor-opening-hint-dragging = Solte para colocar · de 0,5 a 4 células, de meia em meia · Esc desiste

## Seletor de cor

editor-color-square = Saturação e brilho
editor-color-hue = Matiz
editor-color-hex = Cor em hexadecimal
editor-shape-hex-invalid = Use #rrggbb, como #8a8273.
editor-color-stone = Pedra
editor-color-dark-stone = Pedra escura
editor-color-wood = Madeira
editor-color-earth = Terra
editor-color-grass = Grama
editor-color-water = Água
editor-color-sand = Areia
editor-color-brick = Tijolo

## Seleção (ferramenta Selecionar)

editor-selection-count = { $count ->
    [one] 1 forma selecionada
   *[other] { $count } formas selecionadas
}
editor-selection-hint = Arraste uma alça para redimensionar · Shift soma à seleção · Del apaga · Ctrl+C copia · X e Y espelham · ] e [ mudam a ordem

editor-wall-selection-count = { $count ->
    [one] 1 parede selecionada
   *[other] { $count } paredes selecionadas
}
editor-wall-selection-hint = Arraste um ponto para mover · duplo clique no segmento divide · Del apaga o ponto ou a parede · Ctrl+C copia
editor-wall-arrange-hint = Arraste um ponto para mover · duplo clique no segmento divide · Del apaga o ponto ou a parede · Ctrl+C copia · X e Y espelham as paredes com as portas · ] e [ mudam a ordem
editor-opening-selection-count = { $count ->
    [one] 1 abertura selecionada
   *[other] { $count } aberturas selecionadas
}
editor-opening-selection-hint = Arraste uma ponta para mudar a largura · arraste o meio para deslizar · X e Y viram · Del apaga · Ctrl+C copia
editor-light-selection-count = { $count ->
    [one] 1 luz selecionada
   *[other] { $count } luzes selecionadas
}
editor-area-selection-count = { $count ->
    [one] 1 área selecionada
   *[other] { $count } áreas selecionadas
}
editor-lighting-selection-count = { $count } itens selecionados
editor-light-selection-hint = Arraste para mover · Ctrl+D duplica · Del apaga · Ctrl+C copia
editor-area-selection-hint = Arraste para mover · alças redimensionam · Ctrl+D duplica · Del apaga · Ctrl+C copia
editor-vertex-does-not-fit = Esse ponto não vai até lá: { $kind ->
    [window] a janela
   *[door] a porta
} precisa de { $needed } { $needed ->
    [1] célula
   *[other] células
} no segmento e ficaria com { $length }.
editor-vertex-crosses = Não dá para dividir aí: { $kind ->
    [window] a janela
   *[door] a porta
} atravessa esse ponto.
editor-vertex-holds = Esse ponto não sai: { $kind ->
    [window] a janela
   *[door] a porta
} ficaria sem segmento.
editor-vertex-too-few = A parede precisa de { $needed } pontos; para apagá-la, use Del na parede.
editor-vertex-invalid = Esse ponto não vai até lá: a parede ficaria inválida.

## Viewport e rodapé

editor-viewport = Viewport do mapa
editor-cursor-cell = x { $x } · y { $y }
editor-snap = snap
editor-snap-on = Snap ligado
editor-snap-off = Snap desligado
editor-minimap = minimapa
editor-minimap-tip = Minimapa (M)
editor-minimap-label = Minimapa: clique ou arraste para mover a vista
editor-zoom-out = Afastar (Ctrl+−)
editor-zoom-in = Aproximar (Ctrl+=)
editor-fit-all = Enquadrar tudo (Shift+1)
editor-go-to-origin = Ir para a origem (Shift+0)
editor-zoom-percent = { $value } %
editor-frame-rate = { $fps } fps · { NUMBER($frame-ms, minimumFractionDigits: 1, maximumFractionDigits: 1) } ms
editor-frame-rate-waiting = — fps
editor-stress-scene-hint = Cena de carga: arraste com o botão do meio e use a roda para medir
editor-grid = grid
editor-grid-hidden = grid oculto
editor-grid-title = Grid do mapa
editor-grid-show = Mostrar grid
editor-grid-color = Cor
editor-grid-color-label = Cor do grid
editor-grid-color-of = Cor do grid: { $hex }
editor-grid-opacity = Opacidade
editor-grid-opacity-label = Opacidade do grid
editor-grid-thickness = Espessura
editor-grid-thickness-label = Espessura do grid
editor-grid-percent = { NUMBER($percent, maximumFractionDigits: 1) } %
editor-grid-style = Traço
editor-grid-style-label = Traço do grid
editor-grid-line = Linha
editor-grid-dotted = Pontilhado
editor-grid-reset = Restaurar padrão

texture-pedra-lisa = Pedra lisa
texture-pedra-musgosa = Pedra musgosa
texture-laje-escura = Laje escura
texture-tabua-de-carvalho = Tábua de carvalho
texture-terra-batida = Terra batida
texture-grama-curta = Grama curta
texture-areia-fina = Areia fina
texture-agua-rasa = Água rasa
texture-tijolo-velho = Tijolo velho
texture-cascalho = Cascalho

## Aba Textura do seletor de pintura

editor-paint-tabs = Tipo de pintura
editor-paint-tab-color = Cor
editor-paint-tab-texture = Textura
editor-shape-fill-texture = Textura do preenchimento: { $name }
editor-shape-stroke-texture = Textura do contorno: { $name }
texture-pack-title = Pacote inicial
texture-pack-grid = Texturas do pacote
texture-uploads-title = Suas texturas
texture-uploads-grid = Texturas importadas
texture-uploads-empty = Nenhuma textura importada. Aceita PNG, WebP e JPG até 4 MB.
texture-upload-unnamed = Textura importada
texture-import = Importar textura…
texture-importing = Importando…
texture-scale-label = Escala
texture-scale-one = 1 célula
texture-scale-many = { $cells } células
texture-rotation-label = Rotação
texture-rotation-value = { $degrees }°
texture-offset-x-label = Deslocar X
texture-offset-y-label = Deslocar Y
texture-missing = A textura “{ $name }” não está neste computador. A forma usa a cor média até você importar o arquivo de novo.
texture-error-too-large = A imagem tem { $width } × { $height } px; use até { $max } × { $max } px.
texture-error-too-heavy = O arquivo tem { $size } MB; use até 4 MB.
texture-error-format = Use um arquivo PNG, WebP ou JPG.
texture-error-decode = Não foi possível ler a imagem. Tente outro arquivo.
texture-error-read = Não foi possível ler o arquivo escolhido.
texture-error-store = Não foi possível guardar a textura neste computador.

## Painel Objetos e importação (ferramentas Objeto e Dispersão)

object-bar-next = Próximo objeto
object-bar-rotation = Giro
object-bar-scale = Escala
object-bar-mirror-horizontal = Espelhar na horizontal (X)
object-bar-mirror-vertical = Espelhar na vertical (Y)
object-bar-to-front = Trazer para frente (])
object-bar-to-back = Enviar para trás ([)
object-bar-duplicate = Duplicar (Ctrl+D)
object-bar-delete = Apagar (Del)
object-tint = Tinta
object-tint-color = Cor da tinta
object-tint-strength = Intensidade
object-tint-strength-slider = Intensidade da tinta
object-tint-clear = Tirar tinta
object-light-emits = Emite luz
object-light-blocks = Bloqueia luz
scatter-bar-title = Dispersão
scatter-bar-radius = Raio
scatter-bar-density = Densidade
scatter-bar-scale-min = Escala mínima
scatter-bar-scale-max = Escala máxima
scatter-bar-random-rotation = Girar ao acaso
editor-object-selection-count = { $count ->
    [one] 1 objeto selecionado
   *[other] { $count } objetos selecionados
}
editor-object-group-count = Grupo de { $count } objetos
editor-group = Agrupar
editor-group-title = Agrupar (Ctrl+G)
editor-ungroup = Desagrupar
editor-ungroup-title = Desagrupar (Ctrl+Shift+G)
editor-group-selection-hint = Duplo clique pega um item · Ctrl+Shift+G desagrupa
editor-object-selection-hint = Arraste para mover · cantos escalam · alça redonda gira · Ctrl+D duplica · Del apaga · Ctrl+C copia
object-panel-title = Objetos
object-search = Buscar objeto
object-search-placeholder = Buscar objeto…
object-search-clear = Limpar busca
object-search-tags-placeholder = Buscar por nome ou tag…
object-tags-group = Tags
object-tags-menu = Tags…
object-tags-actions = Ações de { $name }
object-tags-title = Tags de “{ $name }”
object-tags-count = { $count } de { $max } tags
object-tags-unreadable = Não deu para ler suas tags. A busca segue pelo nome e nada foi apagado.
object-tags-not-saved = Não deu para salvar as tags.
object-search-empty = Nenhum objeto com esse nome.
object-theme = Tema
object-theme-empty = Nenhum tema ou kit com esse nome.
object-theme-dungeon = Masmorra
object-theme-tavern = Taverna e casa
object-theme-nature = Natureza
object-theme-camp = Acampamento
object-theme-city = Cidade e porto
object-uploads-title = Seus objetos
object-uploads-empty = Nenhum objeto importado. Aceita PNG, WebP e JPG até 4 MB e 2048 × 2048 px.
object-import = Importar imagem…
object-importing = Importando…
object-import-title = Importar objeto
object-import-name = Nome
object-import-width = Largura em células
object-import-on-map = No mapa: { $width } × { $height } células
object-import-cancel = Cancelar
object-error-name = Dê um nome ao objeto.
object-error-width = Use uma largura de 0,25 a 20 células.
object-error-size = Com essa largura, a altura sai da faixa de 0,1 a 40 células. Mude a largura.
object-error-store = Não foi possível guardar o objeto neste computador.
object-missing = { $count ->
    [one] 1 objeto deste mapa não está neste computador. Importe o arquivo de novo para vê-lo.
   *[other] { $count } objetos deste mapa não estão neste computador. Importe os arquivos de novo para vê-los.
}

## Conjuntos da Dispersão

scatter-set-label = Conjunto
scatter-set-none = Sem conjunto
scatter-set-empty = Nenhum conjunto salvo. Marque objetos e salve para reusar em outros mapas.
scatter-set-save = Salvar conjunto…
scatter-set-save-new = Salvar como novo…
scatter-set-save-changes = Salvar alterações
scatter-set-rename = Renomear…
scatter-set-remove = Apagar
scatter-set-cancel = Cancelar
scatter-set-name = Nome do conjunto
scatter-set-save-title = Salvar conjunto
scatter-set-save-text = { $count ->
    [one] 1 objeto e os valores da barra de dispersão.
   *[other] { $count } objetos e os valores da barra de dispersão.
}
scatter-set-rename-title = Renomear conjunto
scatter-set-rename-confirm = Renomear
scatter-set-remove-title = Apagar o conjunto “{ $name }”?
scatter-set-remove-text = Os objetos continuam marcados e os mapas não mudam.
scatter-set-error-name = Use um nome de 1 a { $max } caracteres.
scatter-set-error-taken = Já existe um conjunto chamado “{ $name }”.
scatter-set-error-count = Um conjunto leva até { $max } objetos.
scatter-set-unreadable = Não deu para ler seus conjuntos. Nada foi apagado.
scatter-set-not-saved = Não deu para guardar o conjunto neste computador.

## Nomes dos objetos do set

object-barril = Barril
object-bau = Baú
object-caixote = Caixote
object-mesa-de-pedra = Mesa de pedra
object-sarcofago = Sarcófago
object-altar = Altar
object-estatua = Estátua
object-pilar = Pilar
object-braseiro = Braseiro
object-ossos = Ossos
object-caveira = Caveira
object-entulho = Entulho
object-tocha = Tocha
object-mesa-redonda = Mesa redonda
object-mesa-comprida = Mesa comprida
object-cadeira = Cadeira
object-banco = Banco
object-cama = Cama
object-estante = Estante
object-balcao = Balcão
object-lareira = Lareira
object-tapete = Tapete
object-caneca = Caneca
object-vela = Vela
object-tonel-deitado = Tonel deitado
object-prato-de-comida = Prato de comida
object-mesa-larga = Mesa larga
object-arvore = Árvore
object-pinheiro = Pinheiro
object-arbusto = Arbusto
object-pedregulho = Pedregulho
object-pedra-pequena = Pedra pequena
object-tronco-caido = Tronco caído
object-toco = Toco
object-cogumelos = Cogumelos
object-flores = Flores
object-moita = Moita
object-vitoria-regia = Vitória-régia
object-galhos = Galhos
object-fogueira = Fogueira
object-barraca = Barraca
object-saco-de-dormir = Saco de dormir
object-mochila = Mochila
object-lenha = Lenha
object-caldeirao = Caldeirão
object-carroca = Carroça
object-suporte-de-armas = Suporte de armas
object-lanterna = Lanterna
object-saco = Saco
object-corda = Corda
object-alvo-de-treino = Alvo de treino
object-poco = Poço
object-barraca-de-feira = Barraca de feira
object-banca-de-peixe = Banca de peixe
object-fonte = Fonte
object-poste = Poste
object-placa = Placa
object-barco-a-remo = Barco a remo
object-ancora = Âncora
object-rede = Rede
object-caixas-empilhadas = Caixas empilhadas
object-bebedouro = Bebedouro
object-canteiro = Canteiro

## Recusas de copiar e colar (rodapé)

editor-paste-no-layer = Nada colado: não há camada de { $kind ->
    [walls] paredes
    [objects] objetos
    [lighting] iluminação
    [notes] notas
   *[floor] chão
} visível e destravada.
editor-paste-no-wall = Passe o cursor sobre uma parede para colar a porta ou janela.
editor-paste-no-room = A porta ou janela não cabe nesse trecho.
editor-copy-many-openings = Copie uma porta ou janela por vez.
editor-paste-out-of-world = Nada colado: ficaria fora do mapa.
