-- Migração 0002: esquema principal (categorias, regras, importações e transações).
--
-- Convenções:
--   * Valores monetários em CENTAVOS (INTEGER). Nunca REAL: ponto flutuante não
--     representa 0,10 com exatidão, e SUM() sobre inteiros é exato.
--   * O valor é sempre positivo; o sentido (entrada/saída) fica em `tipo`.
--   * Datas em texto ISO 8601 ('AAAA-MM-DD'), que ordena corretamente como texto.

CREATE TABLE categorias (
    id        INTEGER PRIMARY KEY,
    nome      TEXT    NOT NULL CHECK (length(trim(nome)) > 0),
    tipo      TEXT    NOT NULL CHECK (tipo IN ('receita', 'despesa')),
    criada_em TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime')),
    UNIQUE (nome, tipo)
) STRICT;

CREATE TABLE regras_categorizacao (
    id            INTEGER PRIMARY KEY,
    -- Sem a categoria, a regra perde o sentido: é removida junto.
    categoria_id  INTEGER NOT NULL REFERENCES categorias (id) ON DELETE CASCADE,
    palavra_chave TEXT    NOT NULL CHECK (length(trim(palavra_chave)) > 0),
    prioridade    INTEGER NOT NULL DEFAULT 0,
    ativa         INTEGER NOT NULL DEFAULT 1 CHECK (ativa IN (0, 1)),
    criada_em     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'))
) STRICT;

CREATE INDEX idx_regras_categoria ON regras_categorizacao (categoria_id);

CREATE TABLE importacoes (
    id            INTEGER PRIMARY KEY,
    arquivo       TEXT    NOT NULL,
    formato       TEXT    NOT NULL CHECK (formato IN ('csv', 'xlsx', 'xls')),
    importada_em  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime')),
    total_linhas  INTEGER NOT NULL CHECK (total_linhas >= 0),
    importadas    INTEGER NOT NULL CHECK (importadas >= 0),
    duplicadas    INTEGER NOT NULL CHECK (duplicadas >= 0),
    com_erro      INTEGER NOT NULL CHECK (com_erro >= 0)
) STRICT;

CREATE TABLE transacoes (
    id                   INTEGER PRIMARY KEY,
    data                 TEXT    NOT NULL
        CHECK (data GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]'),
    descricao            TEXT    NOT NULL,
    valor_centavos       INTEGER NOT NULL CHECK (valor_centavos > 0),
    tipo                 TEXT    NOT NULL CHECK (tipo IN ('receita', 'despesa')),
    -- RESTRICT: uma categoria com transações não pode ser apagada sem antes
    -- mover as transações para outra categoria.
    categoria_id         INTEGER REFERENCES categorias (id) ON DELETE RESTRICT,
    conta                TEXT,
    importacao_id        INTEGER REFERENCES importacoes (id) ON DELETE SET NULL,
    -- 1 = categoria escolhida pelo usuário; a recategorização automática não mexe.
    categorizacao_manual INTEGER NOT NULL DEFAULT 0 CHECK (categorizacao_manual IN (0, 1)),
    -- Data, tipo, valor, descrição e conta normalizados: identifica duplicidades.
    chave_duplicidade    TEXT    NOT NULL,
    criada_em            TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'))
) STRICT;

CREATE INDEX idx_transacoes_data ON transacoes (data);
CREATE INDEX idx_transacoes_categoria ON transacoes (categoria_id);
CREATE INDEX idx_transacoes_chave ON transacoes (chave_duplicidade);

-- Categorias iniciais. O usuário pode renomear, criar e excluir.
INSERT INTO categorias (nome, tipo) VALUES
    ('Alimentação', 'despesa'),
    ('Transporte',  'despesa'),
    ('Moradia',     'despesa'),
    ('Saúde',       'despesa'),
    ('Educação',    'despesa'),
    ('Lazer',       'despesa'),
    ('Compras',     'despesa'),
    ('Serviços',    'despesa'),
    ('Impostos',    'despesa'),
    ('Outros',      'despesa'),
    ('Salário',       'receita'),
    ('Freelance',     'receita'),
    ('Investimentos', 'receita'),
    ('Vendas',        'receita'),
    ('Outros',        'receita');
