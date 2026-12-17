//! Intervalos de datas usados em filtros e relatórios.

use std::fmt;

use chrono::{Datelike, Months, NaiveDate};
use serde::Serialize;

use crate::erro::{Erro, Resultado};

const MESES: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

/// Nome do mês em português (1 = janeiro).
pub fn nome_mes(mes: u32) -> &'static str {
    MESES
        .get(mes.wrapping_sub(1) as usize)
        .copied()
        .unwrap_or("?")
}

/// Intervalo fechado de datas: `inicio` e `fim` estão incluídos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Periodo {
    pub inicio: NaiveDate,
    pub fim: NaiveDate,
}

impl Periodo {
    /// Intervalo entre duas datas (inclusive).
    pub fn entre(inicio: NaiveDate, fim: NaiveDate) -> Resultado<Self> {
        if inicio > fim {
            return Err(Erro::Validacao(format!(
                "a data inicial ({}) é posterior à final ({})",
                inicio.format("%d/%m/%Y"),
                fim.format("%d/%m/%Y")
            )));
        }
        Ok(Self { inicio, fim })
    }

    /// Mês inteiro.
    pub fn mes(ano: i32, mes: u32) -> Resultado<Self> {
        let inicio = NaiveDate::from_ymd_opt(ano, mes, 1)
            .ok_or_else(|| Erro::Validacao(format!("mês inválido: {mes}/{ano}")))?;
        let fim = inicio
            .checked_add_months(Months::new(1))
            .and_then(|d| d.pred_opt())
            .ok_or_else(|| Erro::Validacao(format!("mês inválido: {mes}/{ano}")))?;
        Ok(Self { inicio, fim })
    }

    /// Ano inteiro.
    pub fn ano(ano: i32) -> Resultado<Self> {
        let erro = || Erro::Validacao(format!("ano inválido: {ano}"));
        Ok(Self {
            inicio: NaiveDate::from_ymd_opt(ano, 1, 1).ok_or_else(erro)?,
            fim: NaiveDate::from_ymd_opt(ano, 12, 31).ok_or_else(erro)?,
        })
    }

    /// Interpreta `AAAA-MM` (mês) ou `AAAA` (ano).
    pub fn interpretar(texto: &str) -> Resultado<Self> {
        let erro = || {
            Erro::Validacao(format!(
                "período inválido: \"{texto}\" (use AAAA-MM ou AAAA, ex.: 2026-12)"
            ))
        };
        // O ano tem quatro dígitos: "26-12" seria o ano 26, e não 2026.
        let ano = |t: &str| -> Resultado<i32> {
            if t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit()) {
                t.parse().map_err(|_| erro())
            } else {
                Err(erro())
            }
        };
        let texto_limpo = texto.trim();
        match texto_limpo.split_once('-') {
            Some((a, mes)) => Self::mes(ano(a)?, mes.parse().map_err(|_| erro())?),
            None => Self::ano(ano(texto_limpo)?),
        }
    }

    /// Período imediatamente anterior, de mesma natureza: mês anterior, ano
    /// anterior ou, para intervalos livres, o mesmo número de dias logo antes.
    pub fn anterior(&self) -> Resultado<Self> {
        let erro = || Erro::Validacao(format!("não há período anterior a {self}"));
        let mes_inteiro = self.inicio.day() == 1
            && self.fim.succ_opt().is_some_and(|d| d.day() == 1)
            && (self.inicio.year(), self.inicio.month()) == (self.fim.year(), self.fim.month());
        let ano_inteiro = self.inicio.ordinal() == 1
            && self.fim.succ_opt().is_some_and(|d| d.ordinal() == 1)
            && self.inicio.year() == self.fim.year();
        if mes_inteiro {
            let anterior = self
                .inicio
                .checked_sub_months(Months::new(1))
                .ok_or_else(erro)?;
            Self::mes(anterior.year(), anterior.month())
        } else if ano_inteiro {
            Self::ano(self.inicio.year() - 1)
        } else {
            let dias = (self.fim - self.inicio).num_days() + 1;
            let fim = self.inicio.pred_opt().ok_or_else(erro)?;
            let inicio = fim
                .checked_sub_days(chrono::Days::new(dias as u64 - 1))
                .ok_or_else(erro)?;
            Self::entre(inicio, fim)
        }
    }

    /// Indica se a data está dentro do período.
    pub fn contem(&self, data: NaiveDate) -> bool {
        self.inicio <= data && data <= self.fim
    }

    /// Descrição curta: "dezembro/2026", "2026" ou "01/12/2026 a 15/12/2026".
    pub fn descricao(&self) -> String {
        let primeiro_dia = self.inicio.day() == 1;
        let ultimo_dia = self.fim.succ_opt().is_none_or(|d| d.day() == 1);
        let mesmo_ano = self.inicio.year() == self.fim.year();
        if primeiro_dia && ultimo_dia && mesmo_ano {
            if self.inicio.month() == self.fim.month() {
                return format!("{}/{}", nome_mes(self.inicio.month()), self.inicio.year());
            }
            if self.inicio.month() == 1 && self.fim.month() == 12 {
                return self.inicio.year().to_string();
            }
        }
        format!(
            "{} a {}",
            self.inicio.format("%d/%m/%Y"),
            self.fim.format("%d/%m/%Y")
        )
    }
}

impl fmt::Display for Periodo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.descricao())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn data(a: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, d).unwrap()
    }

    #[test]
    fn mes_considera_ano_bissexto() {
        assert_eq!(Periodo::mes(2028, 2).unwrap().fim, data(2028, 2, 29));
        assert_eq!(Periodo::mes(2026, 2).unwrap().fim, data(2026, 2, 28));
        assert_eq!(Periodo::mes(2026, 12).unwrap().fim, data(2026, 12, 31));
        assert!(Periodo::mes(2026, 13).is_err());
    }

    #[test]
    fn interpreta_texto() {
        assert_eq!(
            Periodo::interpretar("2026-12").unwrap(),
            Periodo::mes(2026, 12).unwrap()
        );
        assert_eq!(
            Periodo::interpretar("2026").unwrap(),
            Periodo::ano(2026).unwrap()
        );
        assert!(Periodo::interpretar("dez/2026").is_err());
        for curto in ["26-12", "26", "+2026", "02026-12", "-2026"] {
            assert!(Periodo::interpretar(curto).is_err(), "{curto}");
        }
    }

    #[test]
    fn descreve_periodos() {
        assert_eq!(Periodo::mes(2026, 3).unwrap().descricao(), "março/2026");
        assert_eq!(Periodo::ano(2026).unwrap().descricao(), "2026");
        let p = Periodo::entre(data(2026, 12, 1), data(2026, 12, 15)).unwrap();
        assert_eq!(p.descricao(), "01/12/2026 a 15/12/2026");
        assert!(p.contem(data(2026, 12, 15)));
        assert!(!p.contem(data(2026, 12, 16)));
    }

    #[test]
    fn periodo_anterior() {
        assert_eq!(
            Periodo::mes(2026, 1).unwrap().anterior().unwrap(),
            Periodo::mes(2025, 12).unwrap()
        );
        assert_eq!(
            Periodo::mes(2026, 3).unwrap().anterior().unwrap(),
            Periodo::mes(2026, 2).unwrap()
        );
        assert_eq!(
            Periodo::ano(2026).unwrap().anterior().unwrap(),
            Periodo::ano(2025).unwrap()
        );
        let livre = Periodo::entre(data(2026, 12, 11), data(2026, 12, 20)).unwrap();
        assert_eq!(
            livre.anterior().unwrap(),
            Periodo::entre(data(2026, 12, 1), data(2026, 12, 10)).unwrap()
        );
    }

    #[test]
    fn recusa_intervalo_invertido() {
        assert!(Periodo::entre(data(2026, 2, 1), data(2026, 1, 1)).is_err());
    }
}
