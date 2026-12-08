//! Formatação de texto para o terminal.

use std::fmt::Write;

use crate::relatorios::{Alinhamento, Coluna, Conteudo, Relatorio, Secao};

/// Largura máxima de uma coluna de texto no terminal.
const LARGURA_MAXIMA_COLUNA: usize = 42;

/// Desenha o relatório. Seções de detalhe só aparecem com `detalhado`.
pub fn relatorio(r: &Relatorio, detalhado: bool) -> String {
    let mut saida = String::new();
    let _ = writeln!(saida, "{}", r.titulo);
    let _ = writeln!(saida, "{}", "═".repeat(largura(&r.titulo)));
    let mut omitidas = 0;
    for secao in r.secoes() {
        if secao.detalhe && !detalhado {
            omitidas += 1;
            continue;
        }
        saida.push('\n');
        saida.push_str(&self::secao(&secao));
    }
    if omitidas > 0 {
        let _ = writeln!(
            saida,
            "\n(use --detalhado para ver a lista completa de transações)"
        );
    }
    saida
}

/// Desenha uma seção com título.
pub fn secao(secao: &Secao) -> String {
    let mut saida = String::new();
    let _ = writeln!(saida, "{}", secao.titulo);
    let _ = writeln!(saida, "{}", "─".repeat(largura(&secao.titulo)));
    match &secao.conteudo {
        Conteudo::Pares(pares) => saida.push_str(&self::pares(pares)),
        Conteudo::Tabela { colunas, linhas } => saida.push_str(&tabela(colunas, linhas)),
    }
    saida
}

/// Rótulos alinhados à esquerda e valores alinhados à direita.
pub fn pares(pares: &[(String, String)]) -> String {
    let rotulo = pares.iter().map(|(r, _)| largura(r)).max().unwrap_or(0);
    let valor = pares.iter().map(|(_, v)| largura(v)).max().unwrap_or(0);
    let mut saida = String::new();
    for (r, v) in pares {
        let _ = writeln!(
            saida,
            "{}  {}",
            preencher(r, rotulo, Alinhamento::Esquerda),
            preencher(v, valor, Alinhamento::Direita)
        );
    }
    saida
}

/// Tabela com colunas alinhadas; textos longos são cortados com "…".
pub fn tabela(colunas: &[Coluna], linhas: &[Vec<String>]) -> String {
    if linhas.is_empty() {
        return "Nenhum registro.\n".into();
    }
    let larguras: Vec<usize> = colunas
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let maior = linhas
                .iter()
                .filter_map(|l| l.get(i))
                .map(|v| largura(v))
                .max()
                .unwrap_or(0);
            maior.max(largura(c.nome)).min(LARGURA_MAXIMA_COLUNA)
        })
        .collect();

    let mut saida = String::new();
    let cabecalho: Vec<String> = colunas
        .iter()
        .zip(&larguras)
        .map(|(c, &l)| preencher(c.nome, l, c.alinhamento))
        .collect();
    let _ = writeln!(saida, "{}", cabecalho.join("  ").trim_end());
    let separador: Vec<String> = larguras.iter().map(|&l| "─".repeat(l)).collect();
    let _ = writeln!(saida, "{}", separador.join("  "));
    for linha in linhas {
        let celulas: Vec<String> = colunas
            .iter()
            .zip(&larguras)
            .zip(linha)
            .map(|((c, &l), v)| preencher(&cortar(v, l), l, c.alinhamento))
            .collect();
        let _ = writeln!(saida, "{}", celulas.join("  ").trim_end());
    }
    saida
}

fn largura(texto: &str) -> usize {
    texto.chars().count()
}

fn cortar(texto: &str, maximo: usize) -> String {
    if largura(texto) <= maximo {
        return texto.to_string();
    }
    let mut cortado: String = texto.chars().take(maximo.saturating_sub(1)).collect();
    cortado.truncate(cortado.trim_end().len());
    cortado.push('…');
    cortado
}

fn preencher(texto: &str, largura_total: usize, alinhamento: Alinhamento) -> String {
    let espacos = " ".repeat(largura_total.saturating_sub(largura(texto)));
    match alinhamento {
        Alinhamento::Esquerda => format!("{texto}{espacos}"),
        Alinhamento::Direita => format!("{espacos}{texto}"),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn alinha_tabela_com_acentos() {
        let colunas = vec![
            Coluna {
                nome: "Descrição",
                alinhamento: Alinhamento::Esquerda,
                peso: 1,
            },
            Coluna {
                nome: "Valor",
                alinhamento: Alinhamento::Direita,
                peso: 1,
            },
        ];
        let linhas = vec![
            vec!["Pão".to_string(), "R$ 1,00".to_string()],
            vec!["Açougue".to_string(), "R$ 100,00".to_string()],
        ];
        let texto = tabela(&colunas, &linhas);
        let linhas: Vec<&str> = texto.lines().collect();
        assert_eq!(linhas[0], "Descrição      Valor");
        assert_eq!(linhas[2], "Pão          R$ 1,00");
        assert_eq!(linhas[3], "Açougue    R$ 100,00");
    }

    #[test]
    fn corta_textos_longos() {
        assert_eq!(cortar("abcdef", 4), "abc…");
        assert_eq!(cortar("abc", 4), "abc");
    }
}
