## Kits de assets: textos das telas aprovadas
## (docs/plans/2026-12-15-kits-de-assets/telas/).

kits-objects = { $count ->
    [1] 1 objeto
   *[other] { $count } objetos
}
kits-textures = { $count ->
    [1] 1 textura
   *[other] { $count } texturas
}
kits-counts = { $objects } · { $textures }

## Painel Objetos (editor/frame/objects_panel/)

kits-import = Importar kit…
kits-theme-group = Kits
kits-remove-kit = Remover kit
kits-no-objects = Este kit só tem texturas. Elas aparecem na aba Textura.

## Tela Kits (routes/kits/) e o item dela no painel da biblioteca

kits-side-panel = Kits
kits-title = Kits
kits-meta = { $count ->
    [1] 1 kit
   *[other] { $count } kits
}
kits-list-label = Kits importados
kits-remove = Remover
kits-remove-label = Remover o kit “{ $name }”
kits-empty-title = Nenhum kit ainda
kits-empty-text = Escolha uma pasta com imagens e ela vira um kit: os objetos aparecem no painel Objetos, e o que estiver na subpasta “texturas” aparece na aba Textura.
kits-unreadable = Não deu para ler a lista de kits deste computador.
kits-retry = Tentar de novo

## Confirmação de remover (components/kit_remove_dialog.rs)

kits-remove-title = Remover o kit “{ $name }”?
kits-remove-text = Ele sai do painel Objetos e da aba Textura. Os mapas que já usam objetos ou texturas dele continuam iguais.
kits-remove-cancel = Cancelar
kits-remove-confirm = Remover kit
kits-remove-failed = Não deu para remover o kit neste computador. Tente de novo.

## Andamento, resumo e erro da importação (components/kit_job.rs)

kits-job-running = Importando “{ $name }”…
kits-job-reading = Lendo a pasta…
kits-job-images = { $total ->
    [1] { $done } de 1 imagem
   *[other] { $done } de { $total } imagens
}
kits-job-progress = Importação do kit
kits-job-cancel = Cancelar
kits-job-dismiss = Dispensar
kits-job-done-one = “{ $name }” importado: { $count }.
kits-job-done-both = “{ $name }” importado: { $objects } e { $textures }.
kits-job-reduced = { $count ->
    [1] 1 imagem era grande demais e foi reduzida.
   *[other] { $count } imagens eram grandes demais e foram reduzidas.
}
kits-job-skipped = { $count ->
    [1] 1 arquivo ficou de fora: { $files }.
   *[other] { $count } arquivos ficaram de fora: { $files }.
}
kits-job-skipped-file = { $file } ({ $reason })
kits-job-skipped-more = { $files } e mais { $count }

## Por que um arquivo ficou de fora

kits-skip-unreadable = não deu para ler o arquivo
kits-skip-source-too-large = { $width } × { $height } px, grande demais até para reduzir
kits-skip-unsupported = não é PNG, WebP nem JPG
kits-skip-corrupt = imagem corrompida
kits-skip-empty = imagem sem pixels
kits-skip-too-large = imagem grande demais
kits-skip-unplaceable = { $width } × { $height } px não cabe no mapa sem deformar

## Por que o kit.json foi ignorado

kits-manifest-json = O kit.json não pôde ser lido (linha { $line }) e foi ignorado. Os tamanhos vieram de 200 px por célula.
kits-manifest-unreadable = O kit.json não pôde ser lido e foi ignorado. Os tamanhos vieram de 200 px por célula.
kits-manifest-refused = O kit.json foi ignorado: { $reason }. Os tamanhos vieram de 200 px por célula.
kits-manifest-name = o nome em { $field } precisa ter de 1 a 80 caracteres visíveis
kits-manifest-pixels = px_por_celula precisa ir de 10 a 1000, e veio { $value }
kits-manifest-cells = o tamanho em { $field } precisa ir de 0,1 a 40 células por lado
kits-manifest-color = a cor em { $field } precisa estar no formato #rrggbb
kits-manifest-radius = o raio da luz em { $field } precisa ir de 0,5 a 40
kits-manifest-tag = cada tag em { $field } precisa ter de 1 a 40 caracteres
kits-manifest-tags = { $field } aceita no máximo 20 tags

## Importação que não gravou o kit

kits-failed-no-images = Nenhuma imagem em “{ $folder }”.
kits-failed-no-images-detail = Um kit é uma pasta com imagens PNG, WebP ou JPG, direto nela ou em subpastas.
kits-failed-too-many = Essa pasta tem { $count } imagens, e um kit vai até { $limit }.
kits-failed-too-many-detail = Divida a pasta em kits menores e importe um de cada vez.
kits-failed-folder = Não deu para ler essa pasta.
kits-failed-folder-detail = Confira se ela ainda existe e se você pode abri-la.
kits-failed-index-corrupt = Não deu para ler a lista de kits deste computador.
kits-failed-index-corrupt-detail = O kit não foi importado, e a lista ficou como estava.
kits-failed-index-storage = Não deu para gravar a lista de kits neste computador.
kits-failed-disk = Não deu para gravar as imagens do kit neste computador.
kits-failed-disk-detail = Confira o espaço em disco e tente de novo. O kit não foi importado.
kits-failed-interrupted = A importação parou por um erro inesperado.
kits-failed-interrupted-detail = O kit pode não ter entrado. Escolha a pasta de novo.
