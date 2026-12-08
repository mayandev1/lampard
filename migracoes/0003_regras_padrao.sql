-- Migração 0003: regras iniciais de categorização por palavra-chave.
--
-- As palavras são comparadas sem acentos e sem diferenciar maiúsculas, e só
-- valem como palavra inteira ("gas" não casa com "gastos"). Em empate,
-- vence a maior prioridade e, depois, a palavra mais longa
-- ("mercado livre" vence "mercado"). Nomes de empresas recebem prioridade 1,
-- por serem mais específicos que palavras genéricas
-- ("Netflix Assinatura" é Lazer, não Serviços).

CREATE TEMP TABLE regras_iniciais (categoria TEXT, tipo TEXT, palavra TEXT);

INSERT INTO regras_iniciais (categoria, tipo, palavra) VALUES
    ('Alimentação', 'despesa', 'supermercado'),
    ('Alimentação', 'despesa', 'mercado'),
    ('Alimentação', 'despesa', 'padaria'),
    ('Alimentação', 'despesa', 'restaurante'),
    ('Alimentação', 'despesa', 'lanchonete'),
    ('Alimentação', 'despesa', 'pizzaria'),
    ('Alimentação', 'despesa', 'cafeteria'),
    ('Alimentação', 'despesa', 'açougue'),
    ('Alimentação', 'despesa', 'hortifruti'),
    ('Alimentação', 'despesa', 'ifood'),
    ('Transporte',  'despesa', 'uber'),
    ('Transporte',  'despesa', '99'),
    ('Transporte',  'despesa', 'posto'),
    ('Transporte',  'despesa', 'combustível'),
    ('Transporte',  'despesa', 'gasolina'),
    ('Transporte',  'despesa', 'estacionamento'),
    ('Transporte',  'despesa', 'pedágio'),
    ('Transporte',  'despesa', 'metrô'),
    ('Transporte',  'despesa', 'ônibus'),
    ('Moradia',     'despesa', 'aluguel'),
    ('Moradia',     'despesa', 'condomínio'),
    ('Moradia',     'despesa', 'energia'),
    ('Moradia',     'despesa', 'conta de luz'),
    ('Moradia',     'despesa', 'saneamento'),
    ('Moradia',     'despesa', 'gás'),
    ('Saúde',       'despesa', 'farmácia'),
    ('Saúde',       'despesa', 'drogaria'),
    ('Saúde',       'despesa', 'hospital'),
    ('Saúde',       'despesa', 'clínica'),
    ('Saúde',       'despesa', 'laboratório'),
    ('Saúde',       'despesa', 'plano de saúde'),
    ('Saúde',       'despesa', 'dentista'),
    ('Educação',    'despesa', 'escola'),
    ('Educação',    'despesa', 'faculdade'),
    ('Educação',    'despesa', 'universidade'),
    ('Educação',    'despesa', 'curso'),
    ('Educação',    'despesa', 'livraria'),
    ('Lazer',       'despesa', 'cinema'),
    ('Lazer',       'despesa', 'teatro'),
    ('Lazer',       'despesa', 'show'),
    ('Lazer',       'despesa', 'ingresso'),
    ('Lazer',       'despesa', 'netflix'),
    ('Lazer',       'despesa', 'spotify'),
    ('Lazer',       'despesa', 'hotel'),
    ('Lazer',       'despesa', 'viagem'),
    ('Compras',     'despesa', 'loja'),
    ('Compras',     'despesa', 'shopping'),
    ('Compras',     'despesa', 'mercado livre'),
    ('Compras',     'despesa', 'amazon'),
    ('Compras',     'despesa', 'magazine'),
    ('Serviços',    'despesa', 'internet'),
    ('Serviços',    'despesa', 'telefone'),
    ('Serviços',    'despesa', 'celular'),
    ('Serviços',    'despesa', 'assinatura'),
    ('Serviços',    'despesa', 'academia'),
    ('Serviços',    'despesa', 'lavanderia'),
    ('Impostos',    'despesa', 'iptu'),
    ('Impostos',    'despesa', 'ipva'),
    ('Impostos',    'despesa', 'darf'),
    ('Impostos',    'despesa', 'imposto'),
    ('Impostos',    'despesa', 'tributo'),
    ('Salário',       'receita', 'salário'),
    ('Salário',       'receita', 'folha de pagamento'),
    ('Salário',       'receita', 'pró-labore'),
    ('Freelance',     'receita', 'freelance'),
    ('Freelance',     'receita', 'freela'),
    ('Freelance',     'receita', 'honorários'),
    ('Investimentos', 'receita', 'rendimento'),
    ('Investimentos', 'receita', 'rendimentos'),
    ('Investimentos', 'receita', 'dividendos'),
    ('Investimentos', 'receita', 'juros'),
    ('Investimentos', 'receita', 'resgate'),
    ('Investimentos', 'receita', 'cdb'),
    ('Investimentos', 'receita', 'tesouro direto'),
    ('Vendas',        'receita', 'venda'),
    ('Vendas',        'receita', 'vendas');

INSERT INTO regras_categorizacao (categoria_id, palavra_chave)
SELECT c.id, r.palavra
  FROM regras_iniciais r
  JOIN categorias c ON c.nome = r.categoria AND c.tipo = r.tipo;

UPDATE regras_categorizacao
   SET prioridade = 1
 WHERE palavra_chave IN ('ifood', 'uber', '99', 'netflix', 'spotify', 'amazon', 'mercado livre');

DROP TABLE regras_iniciais;
