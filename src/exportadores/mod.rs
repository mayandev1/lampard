//! Exportação de relatórios para CSV, JSON e PDF.
//!
//! Os arquivos exportados contêm dados financeiros: são criados com
//! permissão `0600` e nunca sobrescrevem um arquivo existente sem pedido
//! explícito. Ao sobrescrever, a permissão também volta a ser `0600`.
//!
//! No CSV, textos vindos dos extratos (descrição, categoria, conta) que
//! começam como fórmula (`=`, `+`, `-`, `@`) ganham um apóstrofo na frente,
//! para que planilhas não os executem ao abrir o arquivo.

mod pdf;

use std::fmt;
use std::io::Write;
use std::path::Path;
use std::str::FromStr;

use rust_decimal::Decimal;

use crate::erro::{Erro, Resultado};
use crate::modelos::periodo::nome_mes;
use crate::relatorios::{Relatorio, TipoRelatorio};
use crate::texto::normalizar;

/// Formatos de exportação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatoExportacao {
    Csv,
    Json,
    Pdf,
}

impl FormatoExportacao {
    pub fn extensao(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
            Self::Pdf => "pdf",
        }
    }
}

impl fmt::Display for FormatoExportacao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.extensao())
    }
}

impl FromStr for FormatoExportacao {
    type Err = Erro;

    fn from_str(texto: &str) -> Resultado<Self> {
        match normalizar(texto).as_str() {
            "csv" => Ok(Self::Csv),
            "json" => Ok(Self::Json),
            "pdf" => Ok(Self::Pdf),
            _ => Err(Erro::Validacao(format!(
                "formato de exportação desconhecido: \"{texto}\" (use csv, json ou pdf)"
            ))),
        }
    }
}

/// Gera o conteúdo do arquivo, sem gravar.
pub fn gerar(relatorio: &Relatorio, formato: FormatoExportacao) -> Resultado<Vec<u8>> {
    match formato {
        FormatoExportacao::Csv => gerar_csv(relatorio),
        FormatoExportacao::Json => serde_json::to_vec_pretty(relatorio)
            .map_err(|e| Erro::Validacao(format!("falha ao gerar JSON: {e}"))),
        FormatoExportacao::Pdf => Ok(pdf::gerar(relatorio)),
    }
}

/// Gera e grava o relatório em `destino`.
pub fn exportar(
    relatorio: &Relatorio,
    formato: FormatoExportacao,
    destino: &Path,
    sobrescrever: bool,
) -> Resultado<()> {
    if destino.exists() && !sobrescrever {
        return Err(Erro::Validacao(format!(
            "o arquivo {} já existe; use --sobrescrever para substituí-lo",
            destino.display()
        )));
    }
    let conteudo = gerar(relatorio, formato)?;
    if let Some(pasta) = destino.parent() {
        crate::banco::criar_pasta_privada(pasta)?;
    }
    let mut opcoes = std::fs::OpenOptions::new();
    opcoes.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opcoes.mode(0o600);
    }
    let gravar = Erro::no_arquivo("gravar", destino);
    let mut arquivo = opcoes
        .open(destino)
        .map_err(Erro::no_arquivo("criar", destino))?;
    // `mode` só vale para arquivos novos: um arquivo sobrescrito manteria a
    // permissão antiga, talvez legível por outros usuários.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        arquivo
            .set_permissions(std::fs::Permissions::from_mode(0o600))
            .map_err(Erro::no_arquivo("ajustar a permissão de", destino))?;
    }
    arquivo
        .write_all(&conteudo)
        .and_then(|()| arquivo.sync_all())
        .map_err(gravar)?;
    Ok(())
}

/// Nome de arquivo sugerido: `lampard-resumo-2026-12.pdf`.
pub fn nome_padrao(relatorio: &Relatorio, formato: FormatoExportacao) -> String {
    let periodo = match relatorio.periodo {
        None => "completo".to_string(),
        Some(p) => {
            let descricao = p.descricao();
            if let Ok(ano) = descricao.parse::<i32>() {
                ano.to_string()
            } else if descricao.contains('/') && !descricao.contains(" a ") {
                p.inicio.format("%Y-%m").to_string()
            } else {
                format!("{}_{}", p.inicio, p.fim)
            }
        }
    };
    format!(
        "lampard-{}-{periodo}.{}",
        relatorio.tipo.identificador(),
        formato.extensao()
    )
}

/// CSV no padrão brasileiro: separador `;`, vírgula decimal, datas
/// dd/mm/aaaa e BOM UTF-8 (para o Excel reconhecer os acentos). Valores são
/// números puros, sem "R$" nem separador de milhar, para facilitar cálculos.
fn gerar_csv(r: &Relatorio) -> Resultado<Vec<u8>> {
    let mut saida = b"\xEF\xBB\xBF".to_vec();
    {
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(&mut saida);
        let mut escrever = |campos: Vec<String>| {
            csv.write_record(&campos)
                .map_err(|e| Erro::Validacao(format!("falha ao gerar CSV: {e}")))
        };
        let numero = |d: Decimal| d.to_string().replace('.', ",");
        let opcional = |d: Option<Decimal>| d.map(numero).unwrap_or_default();

        match r.tipo {
            TipoRelatorio::Resumo => {
                escrever(campos(&["indicador", "valor"]))?;
                if let Some(s) = &r.resumo {
                    for (nome, valor) in [
                        ("total_receitas", s.total_receitas),
                        ("total_despesas", s.total_despesas),
                        ("saldo", s.saldo),
                        ("quantidade_receitas", Decimal::from(s.quantidade_receitas)),
                        ("quantidade_despesas", Decimal::from(s.quantidade_despesas)),
                        ("media_receitas", s.media_receitas),
                        ("media_despesas", s.media_despesas),
                        ("meses", Decimal::from(s.meses)),
                        ("media_mensal_receitas", s.media_mensal_receitas),
                        ("media_mensal_despesas", s.media_mensal_despesas),
                    ] {
                        escrever(vec![nome.into(), numero(valor)])?;
                    }
                }
            }
            TipoRelatorio::Receitas | TipoRelatorio::Despesas | TipoRelatorio::Historico => {
                escrever(campos(&[
                    "data",
                    "descricao",
                    "categoria",
                    "tipo",
                    "valor",
                    "conta",
                ]))?;
                for t in &r.transacoes {
                    escrever(vec![
                        t.data.format("%d/%m/%Y").to_string(),
                        texto_seguro(&t.descricao),
                        texto_seguro(t.categoria.as_deref().unwrap_or_default()),
                        t.tipo.to_string(),
                        numero(t.valor_com_sinal()),
                        texto_seguro(t.conta.as_deref().unwrap_or_default()),
                    ])?;
                }
            }
            TipoRelatorio::Categorias => {
                escrever(campos(&[
                    "tipo",
                    "categoria",
                    "quantidade",
                    "total",
                    "percentual",
                ]))?;
                for c in &r.categorias {
                    escrever(vec![
                        c.tipo.to_string(),
                        texto_seguro(&c.categoria),
                        c.quantidade.to_string(),
                        numero(c.total),
                        numero(c.percentual),
                    ])?;
                }
            }
            TipoRelatorio::Mensal => {
                escrever(campos(&[
                    "ano",
                    "mes",
                    "receitas",
                    "despesas",
                    "saldo",
                    "saldo_acumulado",
                ]))?;
                for m in &r.mensal {
                    escrever(vec![
                        m.ano.to_string(),
                        nome_mes(m.mes).into(),
                        numero(m.receitas),
                        numero(m.despesas),
                        numero(m.saldo),
                        numero(m.saldo_acumulado),
                    ])?;
                }
            }
            TipoRelatorio::Comparacao => {
                escrever(campos(&[
                    "item",
                    "tipo",
                    "anterior",
                    "atual",
                    "variacao",
                    "variacao_percentual",
                ]))?;
                if let Some(c) = &r.comparacao {
                    for (nome, v) in [
                        ("receitas", &c.receitas),
                        ("despesas", &c.despesas),
                        ("saldo", &c.saldo),
                    ] {
                        escrever(vec![
                            nome.into(),
                            "total".into(),
                            numero(v.anterior),
                            numero(v.atual),
                            numero(v.absoluta),
                            opcional(v.percentual),
                        ])?;
                    }
                    for v in &c.categorias {
                        escrever(vec![
                            texto_seguro(&v.categoria),
                            v.tipo.to_string(),
                            numero(v.variacao.anterior),
                            numero(v.variacao.atual),
                            numero(v.variacao.absoluta),
                            opcional(v.variacao.percentual),
                        ])?;
                    }
                }
            }
        }
        csv.flush()?;
    }
    Ok(saida)
}

/// Neutraliza injeção de fórmulas em planilhas (CSV injection): um texto
/// como `=HIPERLINK(...)` vindo de um extrato seria executado pelo Excel ou
/// LibreOffice. O apóstrofo faz a planilha tratá-lo como texto.
fn texto_seguro(texto: &str) -> String {
    if texto.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{texto}")
    } else {
        texto.to_string()
    }
}

fn campos(nomes: &[&str]) -> Vec<String> {
    nomes.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::relatorios::{self, Parametros};
    use crate::testes_util::PastaTemporaria;

    fn relatorio(tipo: TipoRelatorio) -> Relatorio {
        let conn = relatorios::testes::banco_com_dados();
        relatorios::gerar(&conn, tipo, &Parametros::default()).unwrap()
    }

    #[test]
    fn csv_brasileiro_com_bom() {
        let bytes = gerar(&relatorio(TipoRelatorio::Historico), FormatoExportacao::Csv).unwrap();
        assert!(bytes.starts_with(b"\xEF\xBB\xBF"));
        let texto = String::from_utf8(bytes[3..].to_vec()).unwrap();
        let linhas: Vec<&str> = texto.lines().collect();
        assert_eq!(linhas[0], "data;descricao;categoria;tipo;valor;conta");
        assert_eq!(
            linhas[1],
            "01/11/2026;Salário Empresa Fictícia;Salário;receita;5000,00;"
        );
        assert!(linhas.contains(&"02/12/2026;Aluguel Apartamento;Moradia;despesa;-1500,00;"));
    }

    #[test]
    fn json_preserva_valores_exatos_como_texto() {
        let bytes = gerar(&relatorio(TipoRelatorio::Resumo), FormatoExportacao::Json).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["tipo"], "resumo");
        assert_eq!(json["resumo"]["saldo"], "9270.00");
        assert_eq!(json["transacoes"][0]["data"], "2026-11-01");
    }

    #[test]
    fn todos_os_relatorios_exportam_em_todos_os_formatos() {
        for tipo in TipoRelatorio::TODOS {
            let r = relatorio(tipo);
            for formato in [
                FormatoExportacao::Csv,
                FormatoExportacao::Json,
                FormatoExportacao::Pdf,
            ] {
                assert!(
                    !gerar(&r, formato).unwrap().is_empty(),
                    "{tipo} em {formato}"
                );
            }
        }
    }

    #[test]
    fn pdf_tem_estrutura_valida() {
        let pdf = gerar(&relatorio(TipoRelatorio::Resumo), FormatoExportacao::Pdf).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));

        // Cada entrada da tabela xref precisa apontar para "N 0 obj".
        // (Trabalhamos com bytes: o conteúdo tem acentos em WinAnsi, não UTF-8.)
        let marcador = b"startxref\n";
        let pos = pdf
            .windows(marcador.len())
            .rposition(|j| j == marcador)
            .unwrap();
        let resto = std::str::from_utf8(&pdf[pos + marcador.len()..]).unwrap();
        let inicio_xref: usize = resto.lines().next().unwrap().parse().unwrap();
        let xref = std::str::from_utf8(&pdf[inicio_xref..]).unwrap();
        assert!(xref.starts_with("xref"));
        let entradas: Vec<&str> = xref
            .lines()
            .skip(3)
            .take_while(|l| l.ends_with(" n "))
            .collect();
        assert!(entradas.len() >= 7);
        for (i, entrada) in entradas.iter().enumerate() {
            let deslocamento: usize = entrada[..10].parse().unwrap();
            let esperado = format!("{} 0 obj", i + 1);
            assert!(
                pdf[deslocamento..].starts_with(esperado.as_bytes()),
                "objeto {}",
                i + 1
            );
        }
        assert!(String::from_utf8_lossy(&pdf).contains("/BaseFont /Helvetica"));
    }

    #[test]
    fn pdf_com_muitas_transacoes_quebra_paginas() {
        let mut r = relatorio(TipoRelatorio::Historico);
        let modelo = r.transacoes[0].clone();
        r.transacoes = (0..200).map(|_| modelo.clone()).collect();
        let pdf = gerar(&r, FormatoExportacao::Pdf).unwrap();
        let texto = String::from_utf8_lossy(&pdf);
        let paginas = texto.matches("/Type /Page ").count();
        assert!(paginas >= 4, "{paginas} páginas");
        assert!(texto.contains(&format!("de {paginas}")));
    }

    #[test]
    fn exportar_cria_arquivo_privado_e_nao_sobrescreve() {
        let tmp = PastaTemporaria::nova();
        let r = relatorio(TipoRelatorio::Categorias);
        let destino = tmp.caminho().join("saida/relatorio.pdf");
        exportar(&r, FormatoExportacao::Pdf, &destino, false).unwrap();
        assert!(exportar(&r, FormatoExportacao::Pdf, &destino, false).is_err());
        exportar(&r, FormatoExportacao::Pdf, &destino, true).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modo = std::fs::metadata(&destino).unwrap().permissions().mode() & 0o777;
            assert_eq!(modo, 0o600);
        }
    }

    #[test]
    #[cfg(unix)]
    fn sobrescrever_restaura_a_permissao_privada() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = PastaTemporaria::nova();
        let destino = tmp.caminho().join("aberto.csv");
        std::fs::write(&destino, "antigo").unwrap();
        std::fs::set_permissions(&destino, std::fs::Permissions::from_mode(0o644)).unwrap();

        let r = relatorio(TipoRelatorio::Resumo);
        exportar(&r, FormatoExportacao::Csv, &destino, true).unwrap();
        let modo = std::fs::metadata(&destino).unwrap().permissions().mode() & 0o777;
        assert_eq!(modo, 0o600);
    }

    #[test]
    fn csv_neutraliza_formulas_vindas_dos_extratos() {
        let mut r = relatorio(TipoRelatorio::Historico);
        r.transacoes.truncate(1);
        r.transacoes[0].descricao = "=HYPERLINK(\"http://exemplo.invalido\")".into();
        r.transacoes[0].categoria = Some("+Lazer".into());
        r.transacoes[0].conta = Some("@conta".into());
        let bytes = gerar(&r, FormatoExportacao::Csv).unwrap();
        let texto = String::from_utf8(bytes[3..].to_vec()).unwrap();
        let linha = texto.lines().nth(1).unwrap();
        assert!(linha.contains(";\"'=HYPERLINK(\"\"http"), "{linha}");
        assert!(linha.contains(";'+Lazer;"), "{linha}");
        assert!(linha.ends_with(";'@conta"), "{linha}");
        assert!(
            linha.contains(";5000,00;"),
            "números continuam números: {linha}"
        );

        assert_eq!(texto_seguro("-150"), "'-150");
        assert_eq!(texto_seguro("Mercado"), "Mercado");
        assert_eq!(texto_seguro(""), "");
    }

    #[test]
    fn nomes_de_arquivo() {
        let mut r = relatorio(TipoRelatorio::Resumo);
        assert_eq!(
            nome_padrao(&r, FormatoExportacao::Pdf),
            "lampard-resumo-completo.pdf"
        );
        r.periodo = Some(crate::modelos::Periodo::mes(2026, 12).unwrap());
        assert_eq!(
            nome_padrao(&r, FormatoExportacao::Csv),
            "lampard-resumo-2026-12.csv"
        );
        r.periodo = Some(crate::modelos::Periodo::ano(2026).unwrap());
        assert_eq!(
            nome_padrao(&r, FormatoExportacao::Json),
            "lampard-resumo-2026.json"
        );
    }
}
