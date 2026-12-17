//! Geração de relatórios financeiros.
//!
//! Um [`Relatorio`] reúne os dados calculados pelo módulo
//! [`processamento`](crate::processamento) e sabe se descrever como uma
//! lista de [`Secao`]s já formatadas. O terminal e o PDF desenham essas
//! mesmas seções; o JSON serializa os dados brutos; o CSV exporta a
//! tabela principal com valores numéricos.

mod secoes;

use std::fmt;
use std::str::FromStr;

use chrono::{Local, NaiveDateTime};
use rusqlite::Connection;
use serde::Serialize;

pub use secoes::{Alinhamento, Coluna, Conteudo, Secao, formatar_percentual};

use crate::banco::transacoes::{self, Filtro};
use crate::erro::{Erro, Resultado};
use crate::modelos::{Periodo, TipoTransacao, Transacao};
use crate::processamento::{self, Comparacao, Mes, Resumo, TotalCategoria};

/// Tipos de relatório disponíveis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoRelatorio {
    /// Visão geral: totais, médias, categorias, destaques e transações.
    Resumo,
    /// Receitas do período, por categoria e lançamento a lançamento.
    Receitas,
    /// Despesas do período, por categoria e lançamento a lançamento.
    Despesas,
    /// Totais por categoria.
    Categorias,
    /// Evolução mês a mês, com saldo acumulado.
    Mensal,
    /// Comparação entre dois períodos.
    Comparacao,
    /// Lista completa de transações.
    Historico,
}

impl TipoRelatorio {
    pub const TODOS: [TipoRelatorio; 7] = [
        Self::Resumo,
        Self::Receitas,
        Self::Despesas,
        Self::Categorias,
        Self::Mensal,
        Self::Comparacao,
        Self::Historico,
    ];

    /// Identificador usado na linha de comando e em nomes de arquivo.
    pub fn identificador(self) -> &'static str {
        match self {
            Self::Resumo => "resumo",
            Self::Receitas => "receitas",
            Self::Despesas => "despesas",
            Self::Categorias => "categorias",
            Self::Mensal => "mensal",
            Self::Comparacao => "comparacao",
            Self::Historico => "historico",
        }
    }

    /// Nome legível do relatório ("Resumo financeiro").
    pub fn titulo(self) -> &'static str {
        match self {
            Self::Resumo => "Resumo financeiro",
            Self::Receitas => "Receitas",
            Self::Despesas => "Despesas",
            Self::Categorias => "Totais por categoria",
            Self::Mensal => "Evolução mensal",
            Self::Comparacao => "Comparação entre períodos",
            Self::Historico => "Histórico de transações",
        }
    }
}

impl fmt::Display for TipoRelatorio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.identificador())
    }
}

impl FromStr for TipoRelatorio {
    type Err = Erro;

    fn from_str(texto: &str) -> Resultado<Self> {
        let texto = crate::texto::normalizar(texto);
        if texto == "evolucao" {
            return Ok(Self::Mensal);
        }
        Self::TODOS
            .into_iter()
            .find(|t| t.identificador() == texto)
            .ok_or_else(|| {
                let opcoes: Vec<&str> = Self::TODOS.iter().map(|t| t.identificador()).collect();
                Erro::Validacao(format!(
                    "relatório desconhecido: \"{texto}\" (opções: {})",
                    opcoes.join(", ")
                ))
            })
    }
}

/// Parâmetros de geração.
#[derive(Debug, Clone, Default)]
pub struct Parametros {
    /// Período analisado; `None` = todas as transações. Na comparação, é o
    /// período "atual" (padrão: mês da transação mais recente).
    pub periodo: Option<Periodo>,
    /// Na comparação, o período "anterior" (padrão: o imediatamente anterior).
    pub comparar_com: Option<Periodo>,
    /// Quantas maiores receitas/despesas destacar.
    pub destaques: usize,
}

/// Relatório pronto para exibir ou exportar.
#[derive(Debug, Clone, Serialize)]
pub struct Relatorio {
    pub tipo: TipoRelatorio,
    pub titulo: String,
    pub gerado_em: NaiveDateTime,
    pub periodo: Option<Periodo>,
    pub resumo: Option<Resumo>,
    pub categorias: Vec<TotalCategoria>,
    pub mensal: Vec<Mes>,
    pub comparacao: Option<Comparacao>,
    pub transacoes: Vec<Transacao>,
}

impl Relatorio {
    /// Descrição do período para títulos e cabeçalhos.
    pub fn descricao_periodo(&self) -> String {
        match (&self.comparacao, self.periodo) {
            (Some(c), _) => format!("{} × {}", c.periodo_anterior, c.periodo_atual),
            (None, Some(p)) => p.descricao(),
            (None, None) => "todo o período".into(),
        }
    }

    /// Seções formatadas, na ordem em que devem ser apresentadas.
    pub fn secoes(&self) -> Vec<Secao> {
        secoes::montar(self)
    }
}

/// Gera um relatório a partir do banco.
pub fn gerar(
    conn: &Connection,
    tipo: TipoRelatorio,
    parametros: &Parametros,
) -> Resultado<Relatorio> {
    let destaques = if parametros.destaques == 0 {
        5
    } else {
        parametros.destaques
    };
    let listar = |periodo: Option<Periodo>, tipo: Option<TipoTransacao>| {
        let mut lista = transacoes::listar(
            conn,
            &Filtro {
                periodo,
                tipo,
                ..Default::default()
            },
        )?;
        // Relatórios leem em ordem cronológica.
        lista.reverse();
        Ok::<_, Erro>(lista)
    };

    let mut periodo = parametros.periodo;
    let mut relatorio = Relatorio {
        tipo,
        titulo: tipo.titulo().into(),
        gerado_em: Local::now().naive_local(),
        periodo,
        resumo: None,
        categorias: Vec::new(),
        mensal: Vec::new(),
        comparacao: None,
        transacoes: Vec::new(),
    };

    match tipo {
        TipoRelatorio::Resumo | TipoRelatorio::Historico => {
            let lista = listar(periodo, None)?;
            relatorio.resumo = Some(processamento::resumir(&lista, periodo, destaques));
            if tipo == TipoRelatorio::Resumo {
                relatorio.categorias = processamento::por_categoria(&lista);
                relatorio.mensal = processamento::evolucao_mensal(&lista, periodo);
            }
            relatorio.transacoes = lista;
        }
        TipoRelatorio::Receitas | TipoRelatorio::Despesas => {
            let filtro = if tipo == TipoRelatorio::Receitas {
                TipoTransacao::Receita
            } else {
                TipoTransacao::Despesa
            };
            let lista = listar(periodo, Some(filtro))?;
            relatorio.resumo = Some(processamento::resumir(&lista, periodo, destaques));
            relatorio.categorias = processamento::por_categoria(&lista);
            relatorio.transacoes = lista;
        }
        TipoRelatorio::Categorias => {
            let lista = listar(periodo, None)?;
            relatorio.categorias = processamento::por_categoria(&lista);
        }
        TipoRelatorio::Mensal => {
            let lista = listar(periodo, None)?;
            relatorio.resumo = Some(processamento::resumir(&lista, periodo, 0));
            relatorio.mensal = processamento::evolucao_mensal(&lista, periodo);
        }
        TipoRelatorio::Comparacao => {
            let atual = match periodo {
                Some(p) => p,
                None => {
                    let ultima = transacoes::listar(
                        conn,
                        &Filtro {
                            limite: Some(1),
                            ..Default::default()
                        },
                    )?;
                    let data = ultima.first().map(|t| t.data).ok_or_else(|| {
                        Erro::Validacao(
                            "não há transações para comparar; importe um extrato antes".into(),
                        )
                    })?;
                    use chrono::Datelike;
                    Periodo::mes(data.year(), data.month())?
                }
            };
            let anterior = match parametros.comparar_com {
                Some(p) => p,
                None => atual.anterior()?,
            };
            periodo = Some(atual);
            relatorio.periodo = periodo;
            relatorio.comparacao = Some(processamento::comparar(
                &listar(Some(anterior), None)?,
                anterior,
                &listar(Some(atual), None)?,
                atual,
            ));
        }
    }

    relatorio.titulo = format!("{} — {}", relatorio.titulo, relatorio.descricao_periodo());
    Ok(relatorio)
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;
    use crate::banco::abrir_em_memoria;
    use crate::importadores::{self, Opcoes};

    pub(crate) const EXTRATO: &str = "\
Data;Descrição;Valor
01/11/2026;Salário Empresa Fictícia;5.000,00
03/11/2026;Supermercado Bom Preço;-400,00
01/12/2026;Salário Empresa Fictícia;5.000,00
02/12/2026;Aluguel Apartamento;-1.500,00
05/12/2026;Uber *Viagem;-30,00
15/12/2026;Freelance Site;1.200,00
";

    pub(crate) fn banco_com_dados() -> Connection {
        let mut conn = abrir_em_memoria().unwrap();
        let previa =
            importadores::interpretar_csv_em_memoria(&conn, EXTRATO, &Opcoes::default()).unwrap();
        importadores::confirmar(&mut conn, &previa, false).unwrap();
        conn
    }

    #[test]
    fn resumo_do_mes() {
        let conn = banco_com_dados();
        let p = Parametros {
            periodo: Some(Periodo::mes(2026, 12).unwrap()),
            ..Default::default()
        };
        let r = gerar(&conn, TipoRelatorio::Resumo, &p).unwrap();
        assert_eq!(r.titulo, "Resumo financeiro — dezembro/2026");
        let resumo = r.resumo.as_ref().unwrap();
        assert_eq!(resumo.saldo.to_string(), "4670.00");
        assert_eq!(r.transacoes.len(), 4);
        assert_eq!(
            r.transacoes[0].data.to_string(),
            "2026-12-01",
            "ordem cronológica"
        );
        assert!(!r.secoes().is_empty());
    }

    #[test]
    fn despesas_so_tem_despesas() {
        let conn = banco_com_dados();
        let r = gerar(&conn, TipoRelatorio::Despesas, &Parametros::default()).unwrap();
        assert!(
            r.transacoes
                .iter()
                .all(|t| t.tipo == TipoTransacao::Despesa)
        );
        assert_eq!(r.transacoes.len(), 3);
        assert!(r.titulo.ends_with("todo o período"));
    }

    #[test]
    fn comparacao_usa_ultimo_mes_e_o_anterior_por_padrao() {
        let conn = banco_com_dados();
        let r = gerar(&conn, TipoRelatorio::Comparacao, &Parametros::default()).unwrap();
        let c = r.comparacao.as_ref().unwrap();
        assert_eq!(c.periodo_atual, Periodo::mes(2026, 12).unwrap());
        assert_eq!(c.periodo_anterior, Periodo::mes(2026, 11).unwrap());
        assert_eq!(c.receitas.absoluta.to_string(), "1200.00");
        assert_eq!(
            r.titulo,
            "Comparação entre períodos — novembro/2026 × dezembro/2026"
        );
    }

    #[test]
    fn comparacao_sem_dados_explica_o_problema() {
        let conn = abrir_em_memoria().unwrap();
        let erro = gerar(&conn, TipoRelatorio::Comparacao, &Parametros::default()).unwrap_err();
        assert!(erro.to_string().contains("importe um extrato"));
    }

    #[test]
    fn todos_os_tipos_geram_secoes() {
        let conn = banco_com_dados();
        for tipo in TipoRelatorio::TODOS {
            let r = gerar(&conn, tipo, &Parametros::default()).unwrap();
            assert!(!r.secoes().is_empty(), "{tipo}");
        }
        assert_eq!(
            "evolucao".parse::<TipoRelatorio>().unwrap(),
            TipoRelatorio::Mensal
        );
        assert!("lucro".parse::<TipoRelatorio>().is_err());
    }
}
