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

/// Limpa o texto de uma célula importada: troca caracteres de controle e de
/// direção de texto por espaço e remove espaços das pontas. Devolve `None`
/// se não sobrar nada.
///
/// Extratos vêm de fora: um caractere `ESC` numa descrição viraria um
/// comando para o terminal ao listar as transações, e marcas de direção
/// (como `U+202E`) fazem o texto aparecer diferente do que está gravado.
///
/// ```
/// use lampard::texto::limpar_celula;
/// assert_eq!(limpar_celula(" Loja\u{1b}[2J X ").as_deref(), Some("Loja [2J X"));
/// assert_eq!(limpar_celula("\t\r\n"), None);
/// ```
pub fn limpar_celula(texto: &str) -> Option<String> {
    let limpo: String = texto
        .chars()
        .map(|c| if perigoso(c) { ' ' } else { c })
        .collect();
    let limpo = limpo.trim();
    (!limpo.is_empty()).then(|| limpo.to_string())
}

/// Caracteres de controle (C0, C1, DEL) e de formatação bidirecional.
fn perigoso(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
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
    fn limpa_controles_e_direcao_de_texto() {
        assert_eq!(limpar_celula("Padaria").as_deref(), Some("Padaria"));
        assert_eq!(
            limpar_celula("PIX\u{1b}]0;titulo\u{7}Fulano").as_deref(),
            Some("PIX ]0;titulo Fulano")
        );
        assert_eq!(
            limpar_celula("Loja \u{202E}fdp.exe").as_deref(),
            Some("Loja  fdp.exe")
        );
        assert_eq!(
            limpar_celula("\u{9b}31m").as_deref(),
            Some("31m"),
            "CSI de 8 bits"
        );
        assert_eq!(
            limpar_celula("Café ☕ São João").as_deref(),
            Some("Café ☕ São João")
        );
        assert_eq!(limpar_celula("   "), None);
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
