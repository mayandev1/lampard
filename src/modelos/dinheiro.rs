//! Conversões e formatação de valores monetários.
//!
//! No Rust, dinheiro é [`Decimal`] (exato). No banco, é `i64` em centavos.
//! As conversões entre os dois ficam todas aqui, testadas.

use rust_decimal::{Decimal, RoundingStrategy};

use crate::erro::{Erro, Resultado};

/// Converte um valor em reais para centavos.
///
/// Recusa valores com mais de duas casas decimais em vez de arredondar
/// silenciosamente: `12,345` provavelmente é um erro de formatação.
pub fn para_centavos(valor: Decimal) -> Resultado<i64> {
    let normalizado = valor.normalize();
    if normalizado.scale() > 2 {
        return Err(Erro::Validacao(format!(
            "o valor {valor} tem mais de duas casas decimais"
        )));
    }
    let centavos = normalizado
        .checked_mul(Decimal::ONE_HUNDRED)
        .ok_or_else(|| Erro::Validacao(format!("o valor {valor} é grande demais")))?;
    i64::try_from(centavos).map_err(|_| Erro::Validacao(format!("o valor {valor} é grande demais")))
}

/// Converte centavos para reais.
pub fn de_centavos(centavos: i64) -> Decimal {
    Decimal::new(centavos, 2)
}

/// Arredonda para centavos (meio para longe do zero), para exibir médias.
pub fn arredondar(valor: Decimal) -> Decimal {
    valor.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Formata no padrão brasileiro: `R$ 1.250,50` / `-R$ 0,99`.
pub fn formatar_brl(valor: Decimal) -> String {
    let valor = arredondar(valor);
    let sinal = if valor.is_sign_negative() && !valor.is_zero() {
        "-"
    } else {
        ""
    };
    format!("{sinal}R$ {}", formatar_numero(valor.abs()))
}

/// Formata um decimal positivo com separador de milhar `.` e decimal `,`.
pub fn formatar_numero(valor: Decimal) -> String {
    let texto = format!("{:.2}", arredondar(valor).abs());
    let (inteiro, decimal) = texto.split_once('.').unwrap_or((&texto, "00"));
    let mut agrupado = String::new();
    for (i, digito) in inteiro.chars().enumerate() {
        if i > 0 && (inteiro.len() - i) % 3 == 0 {
            agrupado.push('.');
        }
        agrupado.push(digito);
    }
    format!("{agrupado},{decimal}")
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::str::FromStr;

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    #[test]
    fn converte_para_centavos_e_volta() {
        assert_eq!(para_centavos(d("1250.50")).unwrap(), 125_050);
        assert_eq!(para_centavos(d("0.1")).unwrap(), 10);
        assert_eq!(para_centavos(d("7")).unwrap(), 700);
        assert_eq!(para_centavos(d("10.500")).unwrap(), 1050, "zeros à direita");
        assert_eq!(de_centavos(125_050), d("1250.50"));
    }

    #[test]
    fn recusa_mais_de_duas_casas() {
        assert!(para_centavos(d("12.345")).is_err());
    }

    #[test]
    fn soma_decimal_e_exata() {
        // Em f64, 0.1 + 0.2 == 0.30000000000000004.
        assert_eq!(d("0.1") + d("0.2"), d("0.3"));
        let total: i64 = (0..1000).map(|_| para_centavos(d("0.01")).unwrap()).sum();
        assert_eq!(de_centavos(total), d("10"));
    }

    #[test]
    fn formata_em_reais() {
        assert_eq!(formatar_brl(d("1250.5")), "R$ 1.250,50");
        assert_eq!(formatar_brl(d("-0.99")), "-R$ 0,99");
        assert_eq!(formatar_brl(d("1234567.891")), "R$ 1.234.567,89");
        assert_eq!(formatar_brl(d("0")), "R$ 0,00");
        assert_eq!(formatar_brl(d("100")), "R$ 100,00");
        assert_eq!(
            formatar_brl(d("0.005")),
            "R$ 0,01",
            "meio arredonda para cima"
        );
    }
}
