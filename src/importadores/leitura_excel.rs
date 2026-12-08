//! Leitura de planilhas Excel (`.xlsx` e `.xls`) com a biblioteca calamine.

use std::path::Path;
use std::str::FromStr;

use calamine::{Data, Reader, open_workbook_auto};
use rust_decimal::Decimal;

use super::{Celula, LinhaBruta};
use crate::erro::{Erro, Resultado};

/// Lê a aba indicada (ou a primeira) da planilha.
pub fn ler(caminho: &Path, aba: Option<&str>) -> Resultado<Vec<LinhaBruta>> {
    let erro_abrir = |e: calamine::Error| {
        Erro::Validacao(format!(
            "não foi possível ler a planilha {}: {e}",
            caminho.display()
        ))
    };
    let mut planilha = open_workbook_auto(caminho).map_err(erro_abrir)?;
    let abas = planilha.sheet_names();
    let nome_aba = match aba {
        Some(nome) => abas
            .iter()
            .find(|a| a.eq_ignore_ascii_case(nome))
            .cloned()
            .ok_or_else(|| {
                Erro::Validacao(format!(
                    "a aba \"{nome}\" não existe; abas disponíveis: {}",
                    abas.join(", ")
                ))
            })?,
        None => abas
            .first()
            .cloned()
            .ok_or_else(|| Erro::Validacao("a planilha não tem nenhuma aba".into()))?,
    };
    let intervalo = planilha.worksheet_range(&nome_aba).map_err(erro_abrir)?;

    // O intervalo pode não começar na linha 1 (linhas vazias no topo).
    let primeira_linha = intervalo.start().map_or(0, |(linha, _)| linha as usize);
    let linhas = intervalo
        .rows()
        .enumerate()
        .map(|(i, celulas)| LinhaBruta {
            numero: primeira_linha + i + 1,
            celulas: celulas.iter().map(converter).collect(),
        })
        .collect();
    Ok(linhas)
}

fn converter(dado: &Data) -> Celula {
    match dado {
        Data::Empty => Celula::Vazia,
        Data::String(s) if s.trim().is_empty() => Celula::Vazia,
        Data::String(s) => Celula::Texto(s.trim().to_string()),
        Data::Int(i) => Celula::Numero(Decimal::from(*i)),
        Data::Float(f) => numero_de_float(*f),
        Data::Bool(b) => Celula::Texto(b.to_string()),
        Data::DateTime(dt) => dt
            .as_datetime()
            .map_or_else(|| Celula::Texto(dt.to_string()), |d| Celula::Data(d.date())),
        Data::DateTimeIso(s) | Data::DurationIso(s) => Celula::Texto(s.clone()),
        Data::Error(e) => Celula::Texto(format!("#ERRO {e}")),
    }
}

/// O Excel guarda números como `f64`. Convertemos pela representação textual
/// mais curta (`0.1` continua `0.1`) e arredondamos a 8 casas para eliminar
/// resíduos de fórmulas como `=0,1+0,2` (0.30000000000000004).
fn numero_de_float(f: f64) -> Celula {
    match Decimal::from_str(&f.to_string()).or_else(|_| Decimal::from_scientific(&f.to_string())) {
        Ok(d) => Celula::Numero(d.round_dp(8).normalize()),
        Err(_) => Celula::Texto(f.to_string()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn floats_do_excel_viram_decimais_exatos() {
        assert_eq!(numero_de_float(0.1), Celula::Numero(Decimal::new(1, 1)));
        assert_eq!(
            numero_de_float(0.30000000000000004),
            Celula::Numero(Decimal::new(3, 1))
        );
        assert_eq!(
            numero_de_float(-1250.5),
            Celula::Numero(Decimal::new(-12505, 1))
        );
    }
}
