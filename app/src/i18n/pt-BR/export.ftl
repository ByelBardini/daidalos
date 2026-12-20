# Exportação do mapa em imagem (editor/frame/export_dialog/)
export-title = Exportar mapa
export-format = Formato
export-format-png = PNG
export-format-jpg = JPG
export-format-webp = WebP
export-format-lorkarium = Lorkarium
export-quality = Qualidade
export-lossless = Sem perdas
export-pixels = Pixels por célula
export-pixels-other = outro
export-pixels-other-label = Outro valor de pixels por célula
export-pixels-refused = Pixels por célula vai de 10 a 400.
export-area = Área
export-area-content = Todo o conteúdo
export-area-marked = Área marcada
export-area-mark = Marcar área
export-area-adjust = Ajustar área
export-area-remove = Remover área
export-layers = Camadas
export-in-image = Na imagem
export-grid = Grid
export-in-lorkarium = No Lorkarium
export-grid-show = Mostrar o grid
export-lighting = Escuridão e luzes
export-size = { $columns } × { $rows } células · { $width } × { $height } px
export-size-legend = { $columns } × { $rows } células · { $width } × { $height } px, com a legenda
export-master = Imagem do mestre
export-master-hint = { $count ->
    [1] Sai com o pino numerado e o texto da nota numa legenda. Não mande este arquivo para os jogadores.
   *[other] Sai com os pinos numerados e o texto das { $count } notas numa legenda. Não mande este arquivo para os jogadores.
}
# Nome sugerido no "Salvar como" da imagem do mestre.
export-master-file = { $map } (mestre)
export-large = A imagem terá { $side } px de lado e vai usar cerca de { $gigabytes } GB de memória. Reduza os pixels por célula ou exporte só a área marcada.
export-over-webp = O WebP vai até { $side } px de lado. Use PNG ou JPG, ou reduza os pixels por célula.
export-over-jpg = O JPG vai até { $side } px de lado. Use PNG, ou reduza os pixels por célula.
export-empty = Não há nada para exportar. Escolha uma camada com desenho.
export-no-marked-area = Marque uma área no mapa para exportar só ela.
export-too-large = O desenho ocupa { $columns } × { $rows } células, e a imagem vai até 1.000 de lado. Marque uma área no mapa.
export-out-of-range = Há desenho longe demais para virar imagem. Marque uma área no mapa.
export-busy = Já há uma exportação em andamento.
export-cancel = Cancelar
export-confirm = Exportar…

# Resumo, avisos e recusas do formato Lorkarium (export_dialog/lorkarium.rs).
export-lorkarium-size = { $columns } × { $rows } casas · { $width } × { $height } px
export-lorkarium-walls = { $count ->
    [1] 1 parede
   *[other] { $count } paredes
}
export-lorkarium-doors = { $count ->
    [1] 1 porta
   *[other] { $count } portas
}
export-lorkarium-windows = { $count ->
    [1] 1 janela
   *[other] { $count } janelas
}
export-lorkarium-lights = { $count ->
    [1] 1 luz
   *[other] { $count } luzes
}
export-lorkarium-tokens = { $count ->
    [1] 1 token
   *[other] { $count } tokens
}
export-tokens = { $layer }: cada objeto vira um token
export-tokens-chip = Token
export-tokens-hint = Com “Token” ligado, cada objeto da camada vira um token.
export-lorkarium-reduced = Reduzido para { $pixels } px por célula: o Lorkarium guarda no máximo 4096 px de lado.
export-lorkarium-areas = { $count ->
    [1] 1 área de luz não vira luz no Lorkarium.
   *[other] { $count } áreas de luz não viram luz no Lorkarium.
}
export-lorkarium-darkness = A escuridão mágica não vira efeito no Lorkarium.
export-lorkarium-areas-darkness = { $count ->
    [1] 1 área de luz e a escuridão mágica não viram efeito no Lorkarium.
   *[other] { $count } áreas de luz e a escuridão mágica não viram efeito no Lorkarium.
}
export-lorkarium-too-large = O mapa tem { $columns } × { $rows } casas; o Lorkarium aceita até 100 × 100. Marque uma área menor.
export-lorkarium-too-many-walls = O mapa tem { $count } paredes, portas e janelas; o Lorkarium aceita até 500. Marque uma área menor ou desmarque camadas.
export-lorkarium-too-many-segments = O mapa tem { $count } trechos de parede; o Lorkarium aceita até 4.000. Marque uma área menor ou desmarque camadas.
export-lorkarium-too-many-tokens = O mapa tem { $count } objetos para virar token; o Lorkarium aceita até 500. Desmarque camadas.
export-lorkarium-too-many-token-images = Os tokens têm { $count } imagens diferentes; o limite é 100. Desmarque camadas.
export-lorkarium-too-many-lights = O mapa tem { $count } luzes; o Lorkarium aceita até 100. Marque uma área menor ou desmarque camadas.

# Barra do modo de marcar a área (editor/frame/export_area_bar.rs)
export-bar-title = Área de exportação
export-bar-size = { $columns } × { $rows } células
export-bar-empty = arraste no mapa para marcar
export-bar-cancel = Cancelar
export-bar-confirm = Usar esta área

# Botão da barra de título (editor/frame/title_bar.rs)
export-button = Exportar
export-button-label = Exportar (Ctrl+E)

# Faixa da exportação (components/export_strip.rs)
export-strip-running = Exportando { $file }…
export-strip-percent = { $percent } %
export-strip-progress = Progresso da exportação
export-strip-done = { $file } exportado.
export-strip-missing = { $count ->
    [1] 1 objeto sem imagem ficou de fora.
   *[other] { $count } objetos sem imagem ficaram de fora.
}
export-strip-failed = Não deu para salvar { $file }: { $reason }.
export-strip-disk-full = não há espaço no disco
export-strip-denied = sem permissão para gravar nessa pasta
export-strip-out-of-memory = faltou memória; reduza os pixels por célula
export-strip-other = erro inesperado ao gerar a imagem
export-strip-cancel = Cancelar
export-strip-reveal = Mostrar na pasta
export-strip-retry = Tentar de novo
export-strip-close = Fechar
