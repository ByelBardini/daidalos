-- "Manter conectado": o prazo deslizante é 30 dias quando verdadeiro e 12 h quando falso.
-- Migração nova porque a 20261201000000 já foi aplicada e não se edita.
ALTER TABLE sessions ADD COLUMN persistent boolean NOT NULL DEFAULT false;
