//! Descrição de um relatório em seções formatadas para leitura humana.

use rust_decimal::Decimal;

use super::{Relatorio, TipoRelatorio};
use crate::modelos::dinheiro::{formatar_brl, formatar_numero};
use crate::modelos::periodo::nome_mes;
use crate::modelos::{TipoTransacao, Transacao};
use crate::processamento::{Resumo, TotalCategoria, Variacao};

/// Alinhamento de uma coluna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alinhamento {
    Esquerda,
    Direita,
}

/// Coluna de tabela. `peso` define a largura relativa no PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coluna {
    pub nome: &'static str,
    pub alinhamento: Alinhamento,
    pub peso: u16,
}

const fn col(nome: &'static str, alinhamento: Alinhamento, peso: u16) -> Coluna {
    Coluna {
        nome,
        alinhamento,
        peso,
    }
}

/// Conteúdo de uma seção.
#[derive(Debug, Clone, PartialEq)]
pub enum Conteudo {
    /// Pares rótulo/valor ("Saldo: R$ 10,00").
    Pares(Vec<(String, String)>),
    Tabela {
        colunas: Vec<Coluna>,
        linhas: Vec<Vec<String>>,
    },
}

/// Parte de um relatório, com título.
#[derive(Debug, Clone, PartialEq)]
pub struct Secao {
    pub titulo: String,
    pub conteudo: Conteudo,
    /// Seção longa de detalhe (lista completa de transações). O terminal a
    /// omite por padrão; o PDF sempre a inclui.
    pub detalhe: bool,
}

use Alinhamento::{Direita, Esquerda};

pub(super) fn montar(r: &Relatorio) -> Vec<Secao> {
    let mut secoes = Vec::new();
    match r.tipo {
        TipoRelatorio::Resumo => {
            if let Some(resumo) = &r.resumo {
                secoes.push(pares_resumo(resumo));
            }
            secoes.extend(tabela_categorias(&r.categorias, TipoTransacao::Despesa));
            secoes.extend(tabela_categorias(&r.categorias, TipoTransacao::Receita));
            if let Some(resumo) = &r.resumo {
                if !resumo.maiores_despesas.is_empty() {
                    secoes.push(tabela_transacoes(
                        "Maiores despesas",
                        &resumo.maiores_despesas,
                        false,
                    ));
                }
                if !resumo.maiores_receitas.is_empty() {
                    secoes.push(tabela_transacoes(
                        "Maiores receitas",
                        &resumo.maiores_receitas,
                        false,
                    ));
                }
            }
            if r.mensal.len() > 1 {
                secoes.push(tabela_mensal(r));
            }
            secoes.push(tabela_transacoes("Transações", &r.transacoes, true));
        }
        TipoRelatorio::Receitas | TipoRelatorio::Despesas => {
            let tipo = if r.tipo == TipoRelatorio::Receitas {
                TipoTransacao::Receita
            } else {
                TipoTransacao::Despesa
            };
            if let Some(resumo) = &r.resumo {
                let (total, qtd, media, mensal) = match tipo {
                    TipoTransacao::Receita => (
                        resumo.total_receitas,
                        resumo.quantidade_receitas,
                        resumo.media_receitas,
                        resumo.media_mensal_receitas,
                    ),
                    TipoTransacao::Despesa => (
                        resumo.total_despesas,
                        resumo.quantidade_despesas,
                        resumo.media_despesas,
                        resumo.media_mensal_despesas,
                    ),
                };
                secoes.push(Secao {
                    titulo: "Totais".into(),
                    conteudo: Conteudo::Pares(vec![
                        ("Total".into(), formatar_brl(total)),
                        ("Lançamentos".into(), qtd.to_string()),
                        ("Média por lançamento".into(), formatar_brl(media)),
                        (
                            format!("Média mensal ({})", meses(resumo.meses)),
                            formatar_brl(mensal),
                        ),
                    ]),
                    detalhe: false,
                });
            }
            secoes.extend(tabela_categorias(&r.categorias, tipo));
            secoes.push(tabela_transacoes("Lançamentos", &r.transacoes, false));
        }
        TipoRelatorio::Categorias => {
            secoes.extend(tabela_categorias(&r.categorias, TipoTransacao::Despesa));
            secoes.extend(tabela_categorias(&r.categorias, TipoTransacao::Receita));
            if secoes.is_empty() {
                secoes.push(vazio());
            }
        }
        TipoRelatorio::Mensal => {
            if let Some(resumo) = &r.resumo {
                secoes.push(Secao {
                    titulo: "Totais do período".into(),
                    conteudo: Conteudo::Pares(vec![
                        ("Receitas".into(), formatar_brl(resumo.total_receitas)),
                        ("Despesas".into(), formatar_brl(resumo.total_despesas)),
                        ("Saldo".into(), formatar_brl(resumo.saldo)),
                    ]),
                    detalhe: false,
                });
            }
            secoes.push(tabela_mensal(r));
        }
        TipoRelatorio::Comparacao => {
            if let Some(c) = &r.comparacao {
                let linha = |nome: &str, v: &Variacao| {
                    vec![
                        nome.to_string(),
                        formatar_brl(v.anterior),
                        formatar_brl(v.atual),
                        com_sinal(v.absoluta),
                        percentual_variacao(v),
                    ]
                };
                let colunas = |primeira: &'static str| {
                    vec![
                        col(primeira, Esquerda, 30),
                        col("Anterior", Direita, 18),
                        col("Atual", Direita, 18),
                        col("Variação", Direita, 18),
                        col("%", Direita, 12),
                    ]
                };
                secoes.push(Secao {
                    titulo: format!("{} × {}", c.periodo_anterior, c.periodo_atual),
                    conteudo: Conteudo::Tabela {
                        colunas: colunas("Item"),
                        linhas: vec![
                            linha("Receitas", &c.receitas),
                            linha("Despesas", &c.despesas),
                            linha("Saldo", &c.saldo),
                        ],
                    },
                    detalhe: false,
                });
                for tipo in [TipoTransacao::Despesa, TipoTransacao::Receita] {
                    let linhas: Vec<Vec<String>> = c
                        .categorias
                        .iter()
                        .filter(|v| v.tipo == tipo)
                        .map(|v| linha(&v.categoria, &v.variacao))
                        .collect();
                    if !linhas.is_empty() {
                        secoes.push(Secao {
                            titulo: format!("{} por categoria", plural(tipo)),
                            conteudo: Conteudo::Tabela {
                                colunas: colunas("Categoria"),
                                linhas,
                            },
                            detalhe: false,
                        });
                    }
                }
            }
        }
        TipoRelatorio::Historico => {
            if let Some(resumo) = &r.resumo {
                secoes.push(Secao {
                    titulo: "Totais".into(),
                    conteudo: Conteudo::Pares(vec![
                        ("Receitas".into(), formatar_brl(resumo.total_receitas)),
                        ("Despesas".into(), formatar_brl(resumo.total_despesas)),
                        ("Saldo".into(), formatar_brl(resumo.saldo)),
                        (
                            "Lançamentos".into(),
                            (resumo.quantidade_receitas + resumo.quantidade_despesas).to_string(),
                        ),
                    ]),
                    detalhe: false,
                });
            }
            secoes.push(tabela_transacoes("Transações", &r.transacoes, false));
        }
    }
    secoes
}

fn pares_resumo(r: &Resumo) -> Secao {
    Secao {
        titulo: "Resumo".into(),
        conteudo: Conteudo::Pares(vec![
            ("Receitas".into(), formatar_brl(r.total_receitas)),
            ("Despesas".into(), formatar_brl(r.total_despesas)),
            ("Saldo".into(), formatar_brl(r.saldo)),
            (
                "Lançamentos".into(),
                format!(
                    "{} receitas, {} despesas",
                    r.quantidade_receitas, r.quantidade_despesas
                ),
            ),
            ("Média por receita".into(), formatar_brl(r.media_receitas)),
            ("Média por despesa".into(), formatar_brl(r.media_despesas)),
            (
                format!("Média mensal de receitas ({})", meses(r.meses)),
                formatar_brl(r.media_mensal_receitas),
            ),
            (
                format!("Média mensal de despesas ({})", meses(r.meses)),
                formatar_brl(r.media_mensal_despesas),
            ),
        ]),
        detalhe: false,
    }
}

fn tabela_categorias(categorias: &[TotalCategoria], tipo: TipoTransacao) -> Option<Secao> {
    let linhas: Vec<Vec<String>> = categorias
        .iter()
        .filter(|c| c.tipo == tipo)
        .map(|c| {
            vec![
                c.categoria.clone(),
                c.quantidade.to_string(),
                formatar_brl(c.total),
                formatar_percentual(c.percentual),
            ]
        })
        .collect();
    (!linhas.is_empty()).then(|| Secao {
        titulo: format!("{} por categoria", plural(tipo)),
        conteudo: Conteudo::Tabela {
            colunas: vec![
                col("Categoria", Esquerda, 45),
                col("Qtd.", Direita, 10),
                col("Total", Direita, 25),
                col("%", Direita, 15),
            ],
            linhas,
        },
        detalhe: false,
    })
}

fn tabela_transacoes(titulo: &str, transacoes: &[Transacao], detalhe: bool) -> Secao {
    let linhas = transacoes
        .iter()
        .map(|t| {
            vec![
                t.data.format("%d/%m/%Y").to_string(),
                t.descricao.clone(),
                t.categoria.clone().unwrap_or_else(|| "—".into()),
                t.conta.clone().unwrap_or_default(),
                formatar_brl(t.valor_com_sinal()),
            ]
        })
        .collect();
    Secao {
        titulo: titulo.into(),
        conteudo: Conteudo::Tabela {
            colunas: vec![
                col("Data", Esquerda, 12),
                col("Descrição", Esquerda, 38),
                col("Categoria", Esquerda, 17),
                col("Conta", Esquerda, 15),
                col("Valor", Direita, 18),
            ],
            linhas,
        },
        detalhe,
    }
}

fn tabela_mensal(r: &Relatorio) -> Secao {
    let linhas = r
        .mensal
        .iter()
        .map(|m| {
            vec![
                format!("{}/{}", nome_mes(m.mes), m.ano),
                formatar_brl(m.receitas),
                formatar_brl(m.despesas),
                formatar_brl(m.saldo),
                formatar_brl(m.saldo_acumulado),
            ]
        })
        .collect();
    Secao {
        titulo: "Evolução mensal".into(),
        conteudo: Conteudo::Tabela {
            colunas: vec![
                col("Mês", Esquerda, 20),
                col("Receitas", Direita, 20),
                col("Despesas", Direita, 20),
                col("Saldo", Direita, 20),
                col("Acumulado", Direita, 20),
            ],
            linhas,
        },
        detalhe: false,
    }
}

fn vazio() -> Secao {
    Secao {
        titulo: "Sem dados".into(),
        conteudo: Conteudo::Pares(vec![(
            "Aviso".into(),
            "nenhuma transação no período".into(),
        )]),
        detalhe: false,
    }
}

fn meses(n: u32) -> String {
    if n == 1 {
        "1 mês".into()
    } else {
        format!("{n} meses")
    }
}

fn plural(tipo: TipoTransacao) -> &'static str {
    match tipo {
        TipoTransacao::Receita => "Receitas",
        TipoTransacao::Despesa => "Despesas",
    }
}

/// `84,75%`.
pub fn formatar_percentual(valor: Decimal) -> String {
    let sinal = if valor.is_sign_negative() && !valor.is_zero() {
        "-"
    } else {
        ""
    };
    format!("{sinal}{}%", formatar_numero(valor.abs()))
}

fn com_sinal(valor: Decimal) -> String {
    if valor.is_sign_positive() && !valor.is_zero() {
        format!("+{}", formatar_brl(valor))
    } else {
        formatar_brl(valor)
    }
}

fn percentual_variacao(v: &Variacao) -> String {
    match v.percentual {
        Some(p) if p.is_sign_positive() && !p.is_zero() => format!("+{}", formatar_percentual(p)),
        Some(p) => formatar_percentual(p),
        None => "—".into(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn formata_percentuais() {
        assert_eq!(formatar_percentual(Decimal::new(8475, 2)), "84,75%");
        assert_eq!(formatar_percentual(Decimal::new(-9311, 2)), "-93,11%");
        assert_eq!(com_sinal(Decimal::new(180_000, 2)), "+R$ 1.800,00");
        assert_eq!(com_sinal(Decimal::new(-5, 0)), "-R$ 5,00");
    }
}
