//! Tipos de domínio do Lampard.

pub mod dinheiro;
pub mod periodo;

use std::fmt;
use std::str::FromStr;

use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::Serialize;

pub use periodo::Periodo;

use crate::erro::{Erro, Resultado};
use crate::texto::normalizar;

/// Sentido da transação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoTransacao {
    Receita,
    Despesa,
}

impl TipoTransacao {
    /// Texto gravado no banco.
    pub fn como_texto(self) -> &'static str {
        match self {
            Self::Receita => "receita",
            Self::Despesa => "despesa",
        }
    }
}

impl fmt::Display for TipoTransacao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.como_texto())
    }
}

impl FromStr for TipoTransacao {
    type Err = Erro;

    /// Aceita os termos usados em extratos: receita/despesa, crédito/débito,
    /// entrada/saída, C/D.
    fn from_str(texto: &str) -> Resultado<Self> {
        match normalizar(texto).as_str() {
            "receita" | "credito" | "c" | "entrada" | "recebimento" => Ok(Self::Receita),
            "despesa" | "debito" | "d" | "saida" | "pagamento" => Ok(Self::Despesa),
            _ => Err(Erro::Validacao(format!(
                "tipo de transação desconhecido: \"{texto}\" (use receita ou despesa)"
            ))),
        }
    }
}

/// Transação gravada no banco.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Transacao {
    pub id: i64,
    pub data: NaiveDate,
    pub descricao: String,
    /// Sempre positivo; o sentido está em `tipo`.
    pub valor: Decimal,
    pub tipo: TipoTransacao,
    pub categoria_id: Option<i64>,
    pub categoria: Option<String>,
    pub conta: Option<String>,
    pub importacao_id: Option<i64>,
    pub categorizacao_manual: bool,
}

impl Transacao {
    /// Valor com sinal: positivo para receitas, negativo para despesas.
    pub fn valor_com_sinal(&self) -> Decimal {
        match self.tipo {
            TipoTransacao::Receita => self.valor,
            TipoTransacao::Despesa => -self.valor,
        }
    }
}

/// Dados de uma transação ainda não gravada.
#[derive(Debug, Clone, PartialEq)]
pub struct NovaTransacao {
    pub data: NaiveDate,
    pub descricao: String,
    /// Sempre positivo; o sentido está em `tipo`.
    pub valor: Decimal,
    pub tipo: TipoTransacao,
    pub categoria_id: Option<i64>,
    pub conta: Option<String>,
    pub categorizacao_manual: bool,
}

impl NovaTransacao {
    /// Chave que identifica possíveis duplicidades: mesma data, tipo, valor,
    /// descrição e conta (ignorando acentos, caixa e espaços).
    pub fn chave_duplicidade(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.data,
            self.tipo,
            self.valor.normalize(),
            normalizar(&self.descricao),
            normalizar(self.conta.as_deref().unwrap_or_default())
        )
    }
}

/// Categoria de receita ou despesa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Categoria {
    pub id: i64,
    pub nome: String,
    pub tipo: TipoTransacao,
}

/// Regra de categorização por palavra-chave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Regra {
    pub id: i64,
    pub categoria_id: i64,
    pub categoria: String,
    pub tipo: TipoTransacao,
    pub palavra_chave: String,
    pub prioridade: i64,
    pub ativa: bool,
}

/// Registro de uma importação de arquivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Importacao {
    pub id: i64,
    pub arquivo: String,
    pub formato: String,
    pub importada_em: NaiveDateTime,
    pub total_linhas: i64,
    pub importadas: i64,
    pub duplicadas: i64,
    pub com_erro: i64,
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn interpreta_tipos_de_extrato() {
        for t in ["Crédito", "C", "entrada", "RECEITA"] {
            assert_eq!(t.parse::<TipoTransacao>().unwrap(), TipoTransacao::Receita);
        }
        for t in ["Débito", "d", "Saída", "despesa"] {
            assert_eq!(t.parse::<TipoTransacao>().unwrap(), TipoTransacao::Despesa);
        }
        assert!("transferência".parse::<TipoTransacao>().is_err());
    }

    #[test]
    fn chave_de_duplicidade_ignora_formatacao() {
        let base = NovaTransacao {
            data: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            descricao: "PADARIA  São João".into(),
            valor: Decimal::new(1250, 2),
            tipo: TipoTransacao::Despesa,
            categoria_id: None,
            conta: None,
            categorizacao_manual: false,
        };
        let parecida = NovaTransacao {
            descricao: "padaria sao joao".into(),
            valor: Decimal::new(12500, 3),
            ..base.clone()
        };
        assert_eq!(base.chave_duplicidade(), parecida.chave_duplicidade());

        let outro_valor = NovaTransacao {
            valor: Decimal::new(1251, 2),
            ..base.clone()
        };
        assert_ne!(base.chave_duplicidade(), outro_valor.chave_duplicidade());
    }
}
