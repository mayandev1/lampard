-- Migração 0001: configurações da aplicação (pares chave/valor).
--
-- Todas as tabelas do Lampard usam STRICT: o SQLite passa a rejeitar valores
-- de tipo errado (por exemplo, texto numa coluna INTEGER), em vez de aceitá-los
-- silenciosamente.

CREATE TABLE configuracoes (
    chave TEXT PRIMARY KEY NOT NULL,
    valor TEXT NOT NULL
) STRICT;
