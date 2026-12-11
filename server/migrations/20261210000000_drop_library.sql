-- A biblioteca (pastas, mapas e tags) saiu do servidor: mora no banco local do app.
-- A 20261203000000 já foi aplicada em bancos de dev, por isso fica e esta desfaz.
DROP TABLE map_tags;
DROP TABLE tags;
DROP TABLE maps;
DROP TABLE folders;
