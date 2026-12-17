//! Interpretação de valores monetários e datas escritos como texto.

use std::str::FromStr;

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;

use crate::erro::{Erro, Resultado};
use crate::modelos::TipoTransacao;

/// Separa o sufixo de natureza que vários bancos usam no valor: `150,00 D`
/// (débito, uma despesa) e `150,00 C` (crédito, uma receita). Devolve o
/// valor sem o sufixo e a natureza, se havia uma.
///
/// O sufixo só vale depois de um número (`10 D`, `10,00D`), para não
/// confundir com texto que termine em "c" ou "d".
pub fn separar_natureza(texto: &str) -> (&str, Option<TipoTransacao>) {
    let aparado = texto.trim_end();
    let Some(ultimo) = aparado.chars().next_back() else {
        return (texto, None);
    };
    let natureza = match ultimo.to_ascii_uppercase() {
        'D' => TipoTransacao::Despesa,
        'C' => TipoTransacao::Receita,
        _ => return (texto, None),
    };
    let resto = aparado[..aparado.len() - 1].trim_end();
    if resto.ends_with(|c: char| c.is_ascii_digit() || c == ')') {
        (resto, Some(natureza))
    } else {
        (texto, None)
    }
}

/// Interpreta um valor monetário escrito em formato brasileiro ou internacional.
///
/// Aceita, entre outros: `1.250,50`, `1250,50`, `1250.50`, `1,250.50`,
/// `R$ 1.250,50`, `-R$ 12,00`, `R$ -12,00`, `12,00-` e `(12,00)` (negativo
/// contábil).
///
/// Regras para separadores:
/// - com `.` e `,` juntos, o último que aparece é o decimal;
/// - só com `,`, a vírgula é decimal (padrão brasileiro);
/// - só com `.`: vários pontos, ou um ponto seguido de exatamente três
///   dígitos (`1.250`), indicam milhar; caso contrário, o ponto é decimal.
pub fn interpretar_valor(texto: &str) -> Resultado<Decimal> {
    let invalido = || Erro::Validacao(format!("valor inválido: \"{}\"", texto.trim()));

    let mut s: String = texto
        .replace("R$", "")
        .replace("r$", "")
        .replace("BRL", "")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if s.is_empty() {
        return Err(Erro::Validacao("valor vazio".into()));
    }

    let mut negativo = false;
    if s.starts_with('(') && s.ends_with(')') {
        negativo = true;
        s = s[1..s.len() - 1].to_string();
    }
    if let Some(resto) = s.strip_prefix('-') {
        negativo = !negativo;
        s = resto.to_string();
    } else if let Some(resto) = s.strip_prefix('+') {
        s = resto.to_string();
    }
    if let Some(resto) = s.strip_suffix('-') {
        negativo = !negativo;
        s = resto.to_string();
    }
    // Depois de remover o sinal, sobra "R$" em casos como "-R$ 10" (já removido)
    // e só pode haver dígitos e separadores.
    if s.is_empty()
        || !s
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    {
        return Err(invalido());
    }

    let ultimo_ponto = s.rfind('.');
    let ultima_virgula = s.rfind(',');
    let (inteiro, decimal) = match (ultimo_ponto, ultima_virgula) {
        (Some(p), Some(v)) => {
            let (sep_milhar, pos_decimal) = if v > p { ('.', v) } else { (',', p) };
            let inteiro = &s[..pos_decimal];
            (
                validar_milhar(inteiro, sep_milhar).ok_or_else(invalido)?,
                &s[pos_decimal + 1..],
            )
        }
        (None, Some(v)) => {
            if s.matches(',').count() > 1 {
                return Err(invalido());
            }
            (s[..v].to_string(), &s[v + 1..])
        }
        (Some(p), None) => {
            let pontos = s.matches('.').count();
            let digitos_depois = s.len() - p - 1;
            if pontos > 1 || digitos_depois == 3 {
                (validar_milhar(&s, '.').ok_or_else(invalido)?, "")
            } else {
                (s[..p].to_string(), &s[p + 1..])
            }
        }
        (None, None) => (s.clone(), ""),
    };

    if inteiro.is_empty() && decimal.is_empty() {
        return Err(invalido());
    }
    if !decimal.chars().all(|c| c.is_ascii_digit()) {
        return Err(invalido());
    }
    let normalizado = if decimal.is_empty() {
        inteiro
    } else {
        format!(
            "{}.{decimal}",
            if inteiro.is_empty() { "0" } else { &inteiro }
        )
    };
    let valor = Decimal::from_str(&normalizado).map_err(|_| invalido())?;
    Ok(if negativo { -valor } else { valor })
}

/// Confere grupos de milhar (`1.250.000`) e devolve só os dígitos.
fn validar_milhar(texto: &str, separador: char) -> Option<String> {
    let grupos: Vec<&str> = texto.split(separador).collect();
    let (primeiro, demais) = grupos.split_first()?;
    // "0.123" não é milhar: um grupo inicial com zero à esquerda é suspeito.
    let primeiro_ok = (1..=3).contains(&primeiro.len()) && !primeiro.starts_with('0');
    let demais_ok = demais.iter().all(|g| g.len() == 3);
    let digitos = grupos.iter().all(|g| g.chars().all(|c| c.is_ascii_digit()));
    (primeiro_ok && demais_ok && digitos).then(|| grupos.concat())
}

/// Interpreta uma data. Aceita `dd/mm/aaaa`, `dd/mm/aa`, `aaaa-mm-dd`,
/// `dd-mm-aaaa`, `dd.mm.aaaa` e as mesmas formas seguidas de horário.
///
/// Datas no formato americano (mm/dd) não são aceitas: `03/04/2026` é
/// sempre 3 de abril.
pub fn interpretar_data(texto: &str) -> Resultado<NaiveDate> {
    const FORMATOS: [&str; 6] = [
        "%d/%m/%Y", "%Y-%m-%d", "%d-%m-%Y", "%d.%m.%Y", "%Y/%m/%d", "%d/%m/%y",
    ];
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(Erro::Validacao("data vazia".into()));
    }
    // Remove um eventual horário ("01/12/2026 14:30", "2026-12-01T14:30:00").
    let so_data = texto.split([' ', 'T']).next().unwrap_or(texto);

    FORMATOS
        .iter()
        .filter_map(|f| NaiveDate::parse_from_str(so_data, f).ok())
        .find(|d| (1900..=2200).contains(&d.year()))
        .ok_or_else(|| {
            Erro::Validacao(format!(
                "data inválida: \"{texto}\" (use dd/mm/aaaa ou aaaa-mm-dd)"
            ))
        })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn v(texto: &str) -> String {
        interpretar_valor(texto).unwrap().normalize().to_string()
    }

    #[test]
    fn formatos_brasileiros() {
        assert_eq!(v("1.250,50"), "1250.5");
        assert_eq!(v("1250,50"), "1250.5");
        assert_eq!(v("R$ 1.250,50"), "1250.5");
        assert_eq!(v("R$1.250,50"), "1250.5");
        assert_eq!(v("1.234.567,89"), "1234567.89");
        assert_eq!(v("0,99"), "0.99");
        assert_eq!(v(",99"), "0.99");
        assert_eq!(v("1.250"), "1250", "ponto + 3 dígitos = milhar");
        assert_eq!(v("1.000.000"), "1000000");
        assert_eq!(v("R$\u{a0}10,00"), "10", "espaço não separável");
    }

    #[test]
    fn formatos_internacionais() {
        assert_eq!(v("1250.50"), "1250.5");
        assert_eq!(v("1,250.50"), "1250.5");
        assert_eq!(v("12.5"), "12.5");
        assert_eq!(v("42"), "42");
    }

    #[test]
    fn sufixo_de_natureza() {
        use TipoTransacao::{Despesa, Receita};
        assert_eq!(separar_natureza("150,00 D"), ("150,00", Some(Despesa)));
        assert_eq!(separar_natureza("150,00C"), ("150,00", Some(Receita)));
        assert_eq!(
            separar_natureza(" 1.234,56 d "),
            (" 1.234,56", Some(Despesa))
        );
        assert_eq!(separar_natureza("(12,00) D"), ("(12,00)", Some(Despesa)));
        assert_eq!(separar_natureza("150,00"), ("150,00", None));
        assert_eq!(
            separar_natureza("ABC"),
            ("ABC", None),
            "texto que termina em c"
        );
        assert_eq!(separar_natureza("D"), ("D", None));
        assert_eq!(separar_natureza(""), ("", None));
    }

    #[test]
    fn sinais() {
        assert_eq!(v("-1.250,50"), "-1250.5");
        assert_eq!(v("-R$ 12,00"), "-12");
        assert_eq!(v("R$ -12,00"), "-12");
        assert_eq!(v("12,00-"), "-12");
        assert_eq!(v("(12,00)"), "-12");
        assert_eq!(v("+5,00"), "5");
    }

    #[test]
    fn rejeita_valores_invalidos() {
        for texto in [
            "",
            "R$",
            "abc",
            "12,50,00",
            "1.25.0",
            "1..0",
            "12a",
            "1.2345,00",
            "--5",
            "-",
            "0.123",
        ] {
            assert!(
                interpretar_valor(texto).is_err(),
                "deveria rejeitar {texto:?}"
            );
        }
    }

    #[test]
    fn datas() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        for texto in [
            "01/12/2026",
            "1/12/2026",
            "2026-12-01",
            "01-12-2026",
            "01.12.2026",
            "01/12/26",
            "01/12/2026 14:30",
            "2026-12-01T10:00:00",
        ] {
            assert_eq!(interpretar_data(texto).unwrap(), d, "{texto}");
        }
        assert_eq!(
            interpretar_data("03/04/2026").unwrap(),
            NaiveDate::from_ymd_opt(2026, 4, 3).unwrap()
        );
        assert!(interpretar_data("31/02/2026").is_err());
        assert!(interpretar_data("12/31/2026").is_err(), "formato americano");
        assert!(interpretar_data("ontem").is_err());
    }
}
