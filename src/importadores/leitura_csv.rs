//! Leitura de arquivos CSV.
//!
//! Extratos de bancos brasileiros costumam usar `;` como separador (porque a
//! vírgula é o separador decimal) e muitas vezes vêm em Windows-1252 em vez
//! de UTF-8. As duas situações são detectadas automaticamente.

use super::{Celula, LinhaBruta};
use crate::erro::{Erro, Resultado};
use crate::texto::limpar_celula;

/// Lê o conteúdo de um CSV. Com `separador = None`, ele é detectado.
pub fn ler(bytes: &[u8], separador: Option<char>) -> Resultado<Vec<LinhaBruta>> {
    let texto = decodificar(bytes);
    let separador = match separador {
        Some(s) if s.is_ascii() => s as u8,
        Some(s) => {
            return Err(Erro::Validacao(format!(
                "separador inválido: \"{s}\" (use ; , | ou tab)"
            )));
        }
        None => detectar_separador(&texto),
    };

    let mut leitor = csv::ReaderBuilder::new()
        .delimiter(separador)
        .has_headers(false)
        .flexible(true)
        .from_reader(texto.as_bytes());

    let mut linhas = Vec::new();
    for registro in leitor.records() {
        let registro = registro.map_err(|e| Erro::Validacao(format!("CSV malformado: {e}")))?;
        let numero = registro
            .position()
            .map_or(0, |p| linha_real(texto.as_bytes(), p));
        let celulas = registro
            .iter()
            .map(|c| limpar_celula(c).map_or(Celula::Vazia, Celula::Texto))
            .collect();
        linhas.push(LinhaBruta { numero, celulas });
    }
    Ok(linhas)
}

/// Linha do arquivo onde o registro começa, contando a partir de 1.
///
/// O leitor de CSV pula linhas em branco, mas a posição que ele informa fica
/// no fim do registro anterior. Sem este ajuste, depois de uma linha em
/// branco os erros apontariam para a linha errada.
fn linha_real(bytes: &[u8], posicao: &csv::Position) -> usize {
    let quebras = bytes
        .get(posicao.byte() as usize..)
        .unwrap_or_default()
        .iter()
        .take_while(|b| matches!(b, b'\n' | b'\r'))
        .filter(|&&b| b == b'\n')
        .count();
    posicao.line() as usize + quebras
}

/// Decodifica UTF-8 (removendo o BOM) ou, se não for UTF-8 válido, Windows-1252.
fn decodificar(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(texto) => texto.to_string(),
        Err(_) => bytes.iter().map(|&b| windows_1252(b)).collect(),
    }
}

/// Converte um byte Windows-1252 no caractere Unicode correspondente.
fn windows_1252(byte: u8) -> char {
    const FAIXA_80_9F: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => FAIXA_80_9F[(byte - 0x80) as usize],
        // Nas demais posições, Windows-1252 coincide com Latin-1 / Unicode.
        _ => char::from(byte),
    }
}

/// Escolhe o separador que aparece o mesmo número de vezes (e ao menos uma)
/// no maior número das primeiras linhas, ignorando o que está entre aspas.
fn detectar_separador(texto: &str) -> u8 {
    const CANDIDATOS: [u8; 4] = *b";\t,|";
    let linhas: Vec<&str> = texto
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(20)
        .collect();

    let pontuar = |sep: u8| -> usize {
        let contagens: Vec<usize> = linhas
            .iter()
            .map(|l| contar_fora_de_aspas(l, sep))
            .collect();
        let moda = contagens
            .iter()
            .filter(|&&c| c > 0)
            .max_by_key(|&&c| contagens.iter().filter(|&&x| x == c).count())
            .copied();
        moda.map_or(0, |m| contagens.iter().filter(|&&c| c == m).count())
    };

    CANDIDATOS
        .iter()
        .copied()
        .map(|sep| (sep, pontuar(sep)))
        // Em empate, `max_by_key` fica com o último; invertendo, vence a ordem
        // de preferência dos candidatos.
        .rev()
        .max_by_key(|&(_, pontos)| pontos)
        .filter(|&(_, pontos)| pontos > 0)
        .map_or(b',', |(sep, _)| sep)
}

fn contar_fora_de_aspas(linha: &str, separador: u8) -> usize {
    let mut entre_aspas = false;
    linha
        .bytes()
        .filter(|&b| {
            if b == b'"' {
                entre_aspas = !entre_aspas;
            }
            b == separador && !entre_aspas
        })
        .count()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn textos(linhas: &[LinhaBruta]) -> Vec<Vec<String>> {
        linhas
            .iter()
            .map(|l| l.celulas.iter().map(Celula::como_texto).collect())
            .collect()
    }

    #[test]
    fn detecta_ponto_e_virgula_com_valores_brasileiros() {
        let csv = "Data;Descrição;Valor\n01/12/2026;Padaria;-12,50\n02/12/2026;Salário;5.000,00\n";
        let linhas = ler(csv.as_bytes(), None).unwrap();
        assert_eq!(textos(&linhas)[1], vec!["01/12/2026", "Padaria", "-12,50"]);
        assert_eq!(linhas[2].numero, 3);
    }

    #[test]
    fn detecta_virgula_respeitando_aspas() {
        let csv = "date,description,amount\n2026-12-01,\"Padaria, Pão & Cia\",-12.50\n";
        let linhas = ler(csv.as_bytes(), None).unwrap();
        assert_eq!(textos(&linhas)[1][1], "Padaria, Pão & Cia");
    }

    #[test]
    fn decodifica_windows_1252_e_remove_bom() {
        // "Descrição" e "Pão" em Windows-1252.
        let latin = b"Data;Descri\xe7\xe3o;Valor\n01/12/2026;P\xe3o;1,00\n";
        let linhas = ler(latin, None).unwrap();
        assert_eq!(textos(&linhas)[0][1], "Descrição");
        assert_eq!(textos(&linhas)[1][1], "Pão");

        let com_bom = "\u{feff}Data;Valor\n01/12/2026;1,00\n";
        assert_eq!(
            textos(&ler(com_bom.as_bytes(), None).unwrap())[0][0],
            "Data"
        );
    }

    #[test]
    fn remove_sequencias_de_terminal_das_celulas() {
        // ESC [2J limparia a tela; ESC ]0;... mudaria o título da janela.
        let csv = "Data;Descrição;Valor\n01/12/2026;Loja\u{1b}[2J\u{1b}]0;x\u{7};\u{1b}\n";
        let linhas = ler(csv.as_bytes(), None).unwrap();
        assert_eq!(
            textos(&linhas)[1],
            vec!["01/12/2026", "Loja [2J ]0", "x", ""]
        );
        assert_eq!(linhas[1].celulas.len(), 4);
        assert_eq!(linhas[1].celulas[3], Celula::Vazia, "só ESC vira vazia");
    }

    #[test]
    fn separador_manual() {
        let linhas = ler(b"a|b\n1|2\n", Some('|')).unwrap();
        assert_eq!(textos(&linhas)[1], vec!["1", "2"]);
    }

    #[test]
    fn numera_as_linhas_mesmo_com_linhas_em_branco() {
        let texto = "Data;Valor\n\n01/12/2026;1\n\n\n02/12/2026;2\r\n\r\n03/12/2026;3\n";
        let numeros: Vec<usize> = ler(texto.as_bytes(), None)
            .unwrap()
            .iter()
            .map(|l| l.numero)
            .collect();
        assert_eq!(numeros, vec![1, 3, 6, 8]);
    }
}
