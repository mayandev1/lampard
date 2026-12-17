//! Formatação de texto para o terminal: tabelas, pares rótulo/valor,
//! relatórios e a prévia de importação.
//!
//! Fica fora de `cli` e de `tui` porque as duas interfaces mostram o mesmo
//! texto; assim nenhuma delas depende da outra.

use std::fmt::Write;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::importadores::{Campo, PreviaImportacao};
use crate::modelos::TipoTransacao;
use crate::modelos::dinheiro::formatar_brl;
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

/// Prévia de uma importação: colunas identificadas, contagens, as primeiras
/// `limite` linhas válidas, erros e avisos. Usada pela CLI e pela TUI.
pub fn previa_importacao(p: &PreviaImportacao, limite: usize, incluir_duplicadas: bool) -> String {
    let mut saida = String::new();
    let _ = writeln!(saida, "Arquivo: {} ({})", p.arquivo, p.formato);
    let _ = writeln!(
        saida,
        "Cabeçalho na linha {}. Colunas identificadas:",
        p.linha_cabecalho
    );
    for campo in Campo::TODOS {
        // Crédito e débito só aparecem nos extratos que os usam.
        let separado = matches!(campo, Campo::Credito | Campo::Debito);
        if separado && !p.mapeamento.usa_credito_debito() {
            continue;
        }
        let coluna = p
            .coluna_de(campo)
            .map_or_else(|| "—".to_string(), |c| format!("\"{c}\""));
        let _ = writeln!(saida, "  {:<10} ← {coluna}", campo.nome());
    }

    let _ = writeln!(
        saida,
        "\n{} linha(s) de dados: {} válida(s) ({} nova(s), {} duplicada(s)), {} com erro.",
        p.total_linhas,
        p.registros.len(),
        p.novos(),
        p.duplicados(),
        p.erros.len()
    );

    if !p.registros.is_empty() {
        let _ = writeln!(
            saida,
            "\nPrévia ({} de {}):",
            limite.min(p.registros.len()),
            p.registros.len()
        );
        let colunas: Vec<Coluna> = [
            ("Linha", Alinhamento::Direita),
            ("Data", Alinhamento::Esquerda),
            ("Descrição", Alinhamento::Esquerda),
            ("Categoria", Alinhamento::Esquerda),
            ("Valor", Alinhamento::Direita),
            ("Situação", Alinhamento::Esquerda),
        ]
        .into_iter()
        .map(|(nome, alinhamento)| Coluna {
            nome,
            alinhamento,
            peso: 1,
        })
        .collect();
        let linhas: Vec<Vec<String>> = p
            .registros
            .iter()
            .take(limite)
            .map(|r| {
                let t = &r.transacao;
                let valor = match t.tipo {
                    TipoTransacao::Receita => t.valor,
                    TipoTransacao::Despesa => -t.valor,
                };
                let situacao = match (r.duplicada, incluir_duplicadas) {
                    (false, _) => "nova",
                    (true, false) => "duplicada (ignorada)",
                    (true, true) => "duplicada (será importada)",
                };
                vec![
                    r.linha.to_string(),
                    t.data.format("%d/%m/%Y").to_string(),
                    t.descricao.clone(),
                    r.categoria.clone().unwrap_or_else(|| "—".into()),
                    formatar_brl(valor),
                    situacao.into(),
                ]
            })
            .collect();
        saida.push_str(&tabela(&colunas, &linhas));
    }

    if !p.erros.is_empty() {
        let _ = writeln!(saida, "\nLinhas com erro (não serão importadas):");
        for e in &p.erros {
            let _ = writeln!(saida, "  linha {}: {}", e.linha, e.mensagem);
        }
    }
    if !p.avisos.is_empty() {
        let _ = writeln!(saida, "\nAvisos:");
        for a in &p.avisos {
            let _ = writeln!(saida, "  • {a}");
        }
    }
    saida
}

/// Colunas que o texto ocupa no terminal (não o número de caracteres:
/// "🍕" ocupa duas, um acento combinante, nenhuma).
fn largura(texto: &str) -> usize {
    UnicodeWidthStr::width(texto)
}

fn cortar(texto: &str, maximo: usize) -> String {
    if largura(texto) <= maximo {
        return texto.to_string();
    }
    // Reserva uma coluna para o "…" e para antes de um caractere que
    // passaria do limite (um emoji não pode ficar pela metade).
    let limite = maximo.saturating_sub(1);
    let mut usada = 0;
    let mut cortado = String::new();
    for c in texto.chars() {
        let l = UnicodeWidthChar::width(c).unwrap_or(0);
        if usada + l > limite {
            break;
        }
        usada += l;
        cortado.push(c);
    }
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

    #[test]
    fn alinha_pela_largura_no_terminal() {
        assert_eq!(largura("Pizza 🍕"), 8, "o emoji ocupa duas colunas");
        assert_eq!(largura("寿司"), 4);
        assert_eq!(largura("Açaí"), 4);
        assert_eq!(preencher("🍕", 4, Alinhamento::Esquerda), "🍕  ");
        assert_eq!(preencher("🍕", 4, Alinhamento::Direita), "  🍕");
    }

    #[test]
    fn corta_sem_partir_caracteres_largos() {
        assert_eq!(cortar("寿司寿司寿司", 6), "寿司…");
        assert_eq!(
            largura(&cortar("寿司寿司寿司", 6)),
            5,
            "não passa do limite"
        );
        assert_eq!(cortar("ab🍕cd", 4), "ab…", "o emoji não cabe inteiro");
        assert_eq!(cortar("Mercado", 7), "Mercado");
    }
}
