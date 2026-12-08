//! Normalização de texto para comparações tolerantes.
//!
//! Extratos bancários escrevem a mesma coisa de muitos jeitos
//! ("PADARIA SÃO JOÃO", "Padaria Sao  Joao"). Para comparar, convertemos para
//! minúsculas, removemos acentos e juntamos espaços repetidos.

/// Minúsculas, sem acentos e com espaços simples entre palavras.
///
/// ```
/// assert_eq!(lampard::texto::normalizar("  PADARIA  São João "), "padaria sao joao");
/// ```
pub fn normalizar(texto: &str) -> String {
    let sem_acentos: String = texto
        .chars()
        .flat_map(char::to_lowercase)
        .map(remover_acento)
        .collect();
    sem_acentos.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn remover_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        outro => outro,
    }
}

/// Indica se `palavra` aparece em `texto` como palavra inteira (ou expressão
/// inteira), considerando ambos já normalizados.
///
/// Evita falsos positivos como "gas" dentro de "gastos".
pub fn contem_palavra(texto: &str, palavra: &str) -> bool {
    if palavra.is_empty() {
        return false;
    }
    let eh_limite = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    texto.match_indices(palavra).any(|(inicio, _)| {
        let antes = texto[..inicio].chars().next_back();
        let depois = texto[inicio + palavra.len()..].chars().next();
        eh_limite(antes) && eh_limite(depois)
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn normaliza_acentos_caixa_e_espacos() {
        assert_eq!(
            normalizar("AÇOUGUE  Pão de Açúcar"),
            "acougue pao de acucar"
        );
        assert_eq!(normalizar(""), "");
    }

    #[test]
    fn palavra_inteira() {
        assert!(contem_palavra("posto de gas", "gas"));
        assert!(!contem_palavra("gastos gerais", "gas"));
        assert!(contem_palavra("uber *trip", "uber"));
        assert!(contem_palavra("compra mercado livre sp", "mercado livre"));
        assert!(contem_palavra("pix 99 app", "99"));
        assert!(!contem_palavra("pedido 1990", "99"));
        assert!(!contem_palavra("qualquer", ""));
    }
}
