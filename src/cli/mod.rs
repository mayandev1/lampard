//! Interface de linha de comando.
//!
//! Este módulo só interpreta argumentos, chama a biblioteca e formata a
//! saída. Nenhuma regra de negócio mora aqui.

mod argumentos;
// Também usado pela TUI, para mostrar os relatórios com a mesma formatação.
pub(crate) mod saida;

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDate};
use rusqlite::Connection;

pub use argumentos::Cli;
use argumentos::*;

use crate::banco::{self, categorias, configuracoes, importacoes, regras, transacoes};
use crate::categorizacao;
use crate::erro::{Erro, Resultado};
use crate::exportadores::{self, FormatoExportacao};
use crate::importadores::{self, Campo, Opcoes, PreviaImportacao};
use crate::modelos::dinheiro::formatar_brl;
use crate::modelos::{Categoria, Periodo, TipoTransacao};
use crate::relatorios::{self, Alinhamento, Coluna, Parametros, TipoRelatorio};

/// Executa o comando, escrevendo em `saida`.
pub fn executar(cli: Cli, saida: &mut dyn Write) -> Resultado<()> {
    let caminho = match cli.banco {
        Some(caminho) => caminho,
        None => banco::caminho_padrao()?,
    };
    let mut conn = banco::abrir(&caminho)?;
    let mut out = Saida(saida);

    match cli.comando {
        Comando::Importar(args) => importar(&mut conn, &args, &mut out),
        Comando::Importacoes => listar_importacoes(&conn, &mut out),
        Comando::Transacoes(c) => comando_transacoes(&mut conn, c, &mut out),
        Comando::Categorias(c) => comando_categorias(&mut conn, c, &mut out),
        Comando::Regras(c) => comando_regras(&conn, c, &mut out),
        Comando::Relatorio(args) => {
            let r = relatorios::gerar(
                &conn,
                args.tipo.into(),
                &parametros(&args.periodo, args.comparar_com.as_deref(), args.destaques)?,
            )?;
            out.escrever(&saida::relatorio(&r, args.detalhado))
        }
        Comando::Exportar(args) => exportar(&conn, &args, &mut out),
        Comando::Backup(c) => comando_backup(&mut conn, &caminho, c, &mut out),
        Comando::Banco(c) => comando_banco(&conn, &caminho, c, &mut out),
        Comando::Tui => crate::tui::executar(conn),
    }
}

/// Embrulha a saída para converter erros de escrita (ex.: `| head`) em `Erro`.
struct Saida<'a>(&'a mut dyn Write);

impl Saida<'_> {
    fn escrever(&mut self, texto: &str) -> Resultado<()> {
        self.0.write_all(texto.as_bytes())?;
        Ok(())
    }

    fn linha(&mut self, texto: impl AsRef<str>) -> Resultado<()> {
        self.escrever(texto.as_ref())?;
        self.escrever("\n")
    }
}

// ---------------------------------------------------------------- importar

fn importar(conn: &mut Connection, args: &ArgsImportar, out: &mut Saida<'_>) -> Resultado<()> {
    let opcoes = Opcoes {
        ajustes_mapeamento: args.mapear.clone(),
        separador: args.separador,
        aba: args.aba.clone(),
        conta: args.conta.clone(),
        positivo_e_despesa: args.positivo_e_despesa,
    };
    let previa = importadores::preparar(conn, &args.arquivo, &opcoes)?;
    mostrar_previa(&previa, args.linhas, args.incluir_duplicadas, out)?;

    let a_gravar = if args.incluir_duplicadas {
        previa.registros.len()
    } else {
        previa.novos()
    };
    if args.previa {
        return out.linha("\nPrévia apenas: nada foi gravado.");
    }
    if a_gravar == 0 {
        return out.linha("\nNada a importar: nenhuma linha nova.");
    }
    if !args.sim
        && !confirmar(
            &format!("\nImportar {a_gravar} transação(ões)? [s/N] "),
            out,
        )?
    {
        return out.linha("Importação cancelada: nada foi gravado.");
    }

    let resumo = importadores::confirmar(conn, &previa, args.incluir_duplicadas)?;
    out.linha(format!(
        "✔ Importação #{} concluída: {} importada(s), {} duplicada(s) ignorada(s), {} linha(s) com erro.",
        resumo.importacao_id, resumo.importadas, resumo.duplicadas_ignoradas, resumo.com_erro
    ))
}

fn mostrar_previa(
    p: &PreviaImportacao,
    limite: usize,
    incluir_duplicadas: bool,
    out: &mut Saida<'_>,
) -> Resultado<()> {
    out.linha(format!("Arquivo: {} ({})", p.arquivo, p.formato))?;
    out.linha(format!(
        "Cabeçalho na linha {}. Colunas identificadas:",
        p.linha_cabecalho
    ))?;
    for campo in Campo::TODOS {
        let coluna = p
            .coluna_de(campo)
            .map_or_else(|| "—".to_string(), |c| format!("\"{c}\""));
        out.linha(format!("  {:<10} ← {coluna}", campo.nome()))?;
    }

    out.linha(format!(
        "\n{} linha(s) de dados: {} válida(s) ({} nova(s), {} duplicada(s)), {} com erro.",
        p.total_linhas,
        p.registros.len(),
        p.novos(),
        p.duplicados(),
        p.erros.len()
    ))?;

    if !p.registros.is_empty() {
        out.linha(format!(
            "\nPrévia ({} de {}):",
            limite.min(p.registros.len()),
            p.registros.len()
        ))?;
        let colunas = vec![
            Coluna {
                nome: "Linha",
                alinhamento: Alinhamento::Direita,
                peso: 1,
            },
            Coluna {
                nome: "Data",
                alinhamento: Alinhamento::Esquerda,
                peso: 1,
            },
            Coluna {
                nome: "Descrição",
                alinhamento: Alinhamento::Esquerda,
                peso: 1,
            },
            Coluna {
                nome: "Categoria",
                alinhamento: Alinhamento::Esquerda,
                peso: 1,
            },
            Coluna {
                nome: "Valor",
                alinhamento: Alinhamento::Direita,
                peso: 1,
            },
            Coluna {
                nome: "Situação",
                alinhamento: Alinhamento::Esquerda,
                peso: 1,
            },
        ];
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
        out.escrever(&saida::tabela(&colunas, &linhas))?;
    }

    if !p.erros.is_empty() {
        out.linha("\nLinhas com erro (não serão importadas):")?;
        for e in &p.erros {
            out.linha(format!("  linha {}: {}", e.linha, e.mensagem))?;
        }
    }
    if !p.avisos.is_empty() {
        out.linha("\nAvisos:")?;
        for a in &p.avisos {
            out.linha(format!("  • {a}"))?;
        }
    }
    Ok(())
}

fn listar_importacoes(conn: &Connection, out: &mut Saida<'_>) -> Resultado<()> {
    let lista = importacoes::listar(conn)?;
    let colunas = colunas_simples(&[
        ("#", Alinhamento::Direita),
        ("Data", Alinhamento::Esquerda),
        ("Arquivo", Alinhamento::Esquerda),
        ("Linhas", Alinhamento::Direita),
        ("Importadas", Alinhamento::Direita),
        ("Duplicadas", Alinhamento::Direita),
        ("Com erro", Alinhamento::Direita),
    ]);
    let linhas: Vec<Vec<String>> = lista
        .iter()
        .map(|i| {
            vec![
                i.id.to_string(),
                i.importada_em.format("%d/%m/%Y %H:%M").to_string(),
                i.arquivo.clone(),
                i.total_linhas.to_string(),
                i.importadas.to_string(),
                i.duplicadas.to_string(),
                i.com_erro.to_string(),
            ]
        })
        .collect();
    out.escrever(&saida::tabela(&colunas, &linhas))
}

// -------------------------------------------------------------- transações

fn comando_transacoes(
    conn: &mut Connection,
    comando: ComandoTransacoes,
    out: &mut Saida<'_>,
) -> Resultado<()> {
    match comando {
        ComandoTransacoes::Listar(args) => {
            let tipo: Option<TipoTransacao> = args.tipo.map(Into::into);
            let categoria_id = match &args.categoria {
                Some(nome) => Some(categorias::buscar_por_nome(conn, nome, tipo)?.id),
                None => None,
            };
            let filtro = transacoes::Filtro {
                periodo: periodo(&args.periodo)?,
                tipo,
                categoria_id,
                busca: args.busca.clone(),
                limite: Some(args.limite),
            };
            let lista = transacoes::listar(conn, &filtro)?;
            let colunas = colunas_simples(&[
                ("#", Alinhamento::Direita),
                ("Data", Alinhamento::Esquerda),
                ("Descrição", Alinhamento::Esquerda),
                ("Categoria", Alinhamento::Esquerda),
                ("Conta", Alinhamento::Esquerda),
                ("Valor", Alinhamento::Direita),
            ]);
            let linhas: Vec<Vec<String>> = lista
                .iter()
                .map(|t| {
                    let mut categoria = t.categoria.clone().unwrap_or_else(|| "—".into());
                    if t.categorizacao_manual {
                        categoria.push_str(" *");
                    }
                    vec![
                        t.id.to_string(),
                        t.data.format("%d/%m/%Y").to_string(),
                        t.descricao.clone(),
                        categoria,
                        t.conta.clone().unwrap_or_default(),
                        formatar_brl(t.valor_com_sinal()),
                    ]
                })
                .collect();
            out.escrever(&saida::tabela(&colunas, &linhas))?;
            if lista.iter().any(|t| t.categorizacao_manual) {
                out.linha("* categoria definida manualmente")?;
            }
            if lista.len() == args.limite {
                out.linha(format!(
                    "(limite de {} linha(s) atingido; use --limite para ver mais)",
                    args.limite
                ))?;
            }
            Ok(())
        }
        ComandoTransacoes::Categorizar { id, categoria } => {
            let transacao = transacoes::buscar(conn, id)?;
            let categoria = categorias::buscar_por_nome(conn, &categoria, Some(transacao.tipo))?;
            transacoes::definir_categoria(conn, id, Some(categoria.id), true)?;
            out.linha(format!(
                "✔ Transação #{id} ({}) agora é \"{}\". A recategorização automática não a altera mais.",
                transacao.descricao, categoria.nome
            ))
        }
        ComandoTransacoes::Recategorizar { incluir_manuais } => {
            let r = categorizacao::recategorizar(conn, incluir_manuais)?;
            out.linha(format!(
                "✔ {} transação(ões) analisada(s), {} com categoria alterada.",
                r.analisadas, r.alteradas
            ))
        }
    }
}

// -------------------------------------------------------------- categorias

fn comando_categorias(
    conn: &mut Connection,
    comando: ComandoCategorias,
    out: &mut Saida<'_>,
) -> Resultado<()> {
    match comando {
        ComandoCategorias::Listar => {
            let lista = categorias::listar(conn)?;
            let colunas = colunas_simples(&[
                ("#", Alinhamento::Direita),
                ("Categoria", Alinhamento::Esquerda),
                ("Tipo", Alinhamento::Esquerda),
                ("Transações", Alinhamento::Direita),
                ("Regras", Alinhamento::Direita),
            ]);
            let linhas: Vec<Vec<String>> = lista
                .iter()
                .map(|c| {
                    vec![
                        c.categoria.id.to_string(),
                        c.categoria.nome.clone(),
                        c.categoria.tipo.to_string(),
                        c.transacoes.to_string(),
                        c.regras.to_string(),
                    ]
                })
                .collect();
            out.escrever(&saida::tabela(&colunas, &linhas))
        }
        ComandoCategorias::Criar { nome, tipo } => {
            let id = categorias::criar(conn, &nome, tipo.into())?;
            out.linha(format!("✔ Categoria \"{}\" criada (#{id}).", nome.trim()))
        }
        ComandoCategorias::Renomear {
            nome,
            novo_nome,
            tipo,
        } => {
            let categoria = categorias::buscar_por_nome(conn, &nome, tipo.map(Into::into))?;
            categorias::renomear(conn, categoria.id, &novo_nome)?;
            out.linha(format!(
                "✔ \"{}\" renomeada para \"{}\".",
                categoria.nome,
                novo_nome.trim()
            ))
        }
        ComandoCategorias::Excluir {
            nome,
            tipo,
            mover_para,
        } => {
            let categoria = categorias::buscar_por_nome(conn, &nome, tipo.map(Into::into))?;
            let destino: Option<Categoria> = match &mover_para {
                Some(d) => Some(categorias::buscar_por_nome(conn, d, Some(categoria.tipo))?),
                None => None,
            };
            let r = categorias::excluir(conn, categoria.id, destino.as_ref().map(|d| d.id))?;
            out.linha(format!("✔ Categoria \"{}\" excluída.", categoria.nome))?;
            if let Some(d) = destino {
                out.linha(format!(
                    "  {} transação(ões) e {} regra(s) movidas para \"{}\".",
                    r.transacoes_movidas, r.regras_movidas, d.nome
                ))?;
            }
            if r.regras_removidas > 0 {
                out.linha(format!(
                    "  {} regra(s) vinculada(s) removida(s).",
                    r.regras_removidas
                ))?;
            }
            Ok(())
        }
    }
}

// ------------------------------------------------------------------ regras

fn comando_regras(conn: &Connection, comando: ComandoRegras, out: &mut Saida<'_>) -> Resultado<()> {
    match comando {
        ComandoRegras::Listar => {
            let lista = regras::listar(conn)?;
            let colunas = colunas_simples(&[
                ("#", Alinhamento::Direita),
                ("Palavra-chave", Alinhamento::Esquerda),
                ("Categoria", Alinhamento::Esquerda),
                ("Tipo", Alinhamento::Esquerda),
                ("Prioridade", Alinhamento::Direita),
                ("Ativa", Alinhamento::Esquerda),
            ]);
            let linhas: Vec<Vec<String>> = lista
                .iter()
                .map(|r| {
                    vec![
                        r.id.to_string(),
                        r.palavra_chave.clone(),
                        r.categoria.clone(),
                        r.tipo.to_string(),
                        r.prioridade.to_string(),
                        if r.ativa { "sim" } else { "não" }.into(),
                    ]
                })
                .collect();
            out.escrever(&saida::tabela(&colunas, &linhas))
        }
        ComandoRegras::Criar {
            palavra,
            categoria,
            tipo,
            prioridade,
        } => {
            let categoria = categorias::buscar_por_nome(conn, &categoria, tipo.map(Into::into))?;
            let id = regras::criar(conn, categoria.id, &palavra, prioridade)?;
            out.linha(format!(
                "✔ Regra #{id} criada: \"{}\" → {}. Use `lampard transacoes recategorizar` para aplicá-la às transações existentes.",
                palavra.trim(),
                categoria.nome
            ))
        }
        ComandoRegras::Editar {
            id,
            palavra,
            categoria,
            tipo,
            prioridade,
            ativar,
            desativar,
        } => {
            let categoria_id = match categoria {
                Some(nome) => {
                    Some(categorias::buscar_por_nome(conn, &nome, tipo.map(Into::into))?.id)
                }
                None => None,
            };
            let ativa = match (ativar, desativar) {
                (true, _) => Some(true),
                (_, true) => Some(false),
                _ => None,
            };
            regras::editar(
                conn,
                id,
                &regras::Alteracao {
                    categoria_id,
                    palavra_chave: palavra,
                    prioridade,
                    ativa,
                },
            )?;
            let r = regras::buscar(conn, id)?;
            out.linha(format!(
                "✔ Regra #{id}: \"{}\" → {} (prioridade {}, {}).",
                r.palavra_chave,
                r.categoria,
                r.prioridade,
                if r.ativa { "ativa" } else { "inativa" }
            ))
        }
        ComandoRegras::Excluir { id } => {
            regras::excluir(conn, id)?;
            out.linha(format!("✔ Regra #{id} excluída."))
        }
    }
}

// ------------------------------------------------------ relatórios/exportar

fn exportar(conn: &Connection, args: &ArgsExportar, out: &mut Saida<'_>) -> Resultado<()> {
    let tipo: TipoRelatorio = args.relatorio.into();
    let formato: FormatoExportacao = args.formato.into();
    let r = relatorios::gerar(
        conn,
        tipo,
        &parametros(&args.periodo, args.comparar_com.as_deref(), 5)?,
    )?;
    let destino = args
        .saida
        .clone()
        .unwrap_or_else(|| PathBuf::from(exportadores::nome_padrao(&r, formato)));
    exportadores::exportar(&r, formato, &destino, args.sobrescrever)?;
    out.linha(format!(
        "✔ Relatório \"{}\" exportado para {}",
        r.titulo,
        destino.display()
    ))?;
    out.linha("  O arquivo contém dados financeiros pessoais: guarde-o com cuidado.")
}

fn parametros(
    args: &ArgsPeriodo,
    comparar_com: Option<&str>,
    destaques: usize,
) -> Resultado<Parametros> {
    Ok(Parametros {
        periodo: periodo(args)?,
        comparar_com: comparar_com.map(Periodo::interpretar).transpose()?,
        destaques,
    })
}

/// Converte os argumentos de período num [`Periodo`].
fn periodo(args: &ArgsPeriodo) -> Resultado<Option<Periodo>> {
    if let Some(texto) = &args.periodo {
        return Periodo::interpretar(texto).map(Some);
    }
    match (args.mes, args.ano) {
        (Some(mes), Some(ano)) => return Periodo::mes(ano, mes).map(Some),
        (None, Some(ano)) => return Periodo::ano(ano).map(Some),
        _ => {}
    }
    let data = |texto: &Option<String>| {
        texto
            .as_deref()
            .map(importadores::valores::interpretar_data)
            .transpose()
    };
    match (data(&args.de)?, data(&args.ate)?) {
        (None, None) => Ok(None),
        (de, ate) => {
            let inicio = de.unwrap_or(NaiveDate::from_ymd_opt(1900, 1, 1).unwrap_or_default());
            let fim = ate.unwrap_or_else(|| Local::now().date_naive());
            Periodo::entre(inicio, fim).map(Some)
        }
    }
}

// ------------------------------------------------------------ backup/banco

fn comando_backup(
    conn: &mut Connection,
    caminho: &Path,
    comando: ComandoBackup,
    out: &mut Saida<'_>,
) -> Resultado<()> {
    match comando {
        ComandoBackup::Criar { destino } => {
            let destino = destino.unwrap_or_else(|| destino_backup_padrao(caminho, "lampard"));
            banco::criar_backup(conn, &destino)?;
            out.linha(format!("✔ Backup criado em {}", destino.display()))
        }
        ComandoBackup::Restaurar { arquivo, sim } => {
            if !arquivo.is_file() {
                return Err(Erro::NaoEncontrado(format!(
                    "arquivo de backup {}",
                    arquivo.display()
                )));
            }
            if !sim
                && !confirmar(
                    &format!(
                        "Substituir TODOS os dados de {} pelo backup {}? [s/N] ",
                        caminho.display(),
                        arquivo.display()
                    ),
                    out,
                )?
            {
                return out.linha("Restauração cancelada: nada foi alterado.");
            }
            let seguranca = destino_backup_padrao(caminho, "antes-de-restaurar");
            banco::criar_backup(conn, &seguranca)?;
            banco::restaurar_backup(conn, &arquivo)?;
            out.linha(format!(
                "✔ Banco restaurado a partir de {}",
                arquivo.display()
            ))?;
            out.linha(format!(
                "  O estado anterior foi salvo em {}",
                seguranca.display()
            ))
        }
    }
}

fn destino_backup_padrao(caminho_banco: &Path, prefixo: &str) -> PathBuf {
    let pasta = caminho_banco
        .parent()
        .unwrap_or(Path::new("."))
        .join("backups");
    pasta.join(format!(
        "{prefixo}-{}.db",
        Local::now().format("%Y%m%d-%H%M%S")
    ))
}

fn comando_banco(
    conn: &Connection,
    caminho: &Path,
    comando: ComandoBanco,
    out: &mut Saida<'_>,
) -> Resultado<()> {
    match comando {
        ComandoBanco::Info => {
            let contar = |tabela: &str| -> Resultado<i64> {
                Ok(conn.query_row(&format!("SELECT COUNT(*) FROM {tabela}"), [], |l| l.get(0))?)
            };
            let mut pares = vec![
                ("Arquivo".to_string(), caminho.display().to_string()),
                (
                    "Versão do esquema".into(),
                    banco::versao_esquema(conn)?.to_string(),
                ),
                ("Transações".into(), contar("transacoes")?.to_string()),
                ("Categorias".into(), contar("categorias")?.to_string()),
                ("Regras".into(), contar("regras_categorizacao")?.to_string()),
                ("Importações".into(), contar("importacoes")?.to_string()),
            ];
            for (chave, valor) in configuracoes::listar(conn)? {
                pares.push((format!("Config.: {chave}"), valor));
            }
            let largura = pares
                .iter()
                .map(|(r, _)| r.chars().count())
                .max()
                .unwrap_or(0);
            for (rotulo, valor) in pares {
                out.linha(format!("{rotulo:<largura$}  {valor}"))?;
            }
            Ok(())
        }
        ComandoBanco::Verificar => {
            let problemas = banco::verificar_integridade(conn)?;
            if problemas.is_empty() {
                out.linha("✔ Banco íntegro: nenhum problema encontrado.")
            } else {
                for p in &problemas {
                    out.linha(format!("✘ {p}"))?;
                }
                Err(Erro::Validacao(format!(
                    "{} problema(s) de integridade encontrado(s)",
                    problemas.len()
                )))
            }
        }
    }
}

// --------------------------------------------------------------- utilitários

fn colunas_simples(definicao: &[(&'static str, Alinhamento)]) -> Vec<Coluna> {
    definicao
        .iter()
        .map(|&(nome, alinhamento)| Coluna {
            nome,
            alinhamento,
            peso: 1,
        })
        .collect()
}

/// Pergunta sim/não na entrada padrão. Sem resposta (ex.: entrada fechada), é "não".
fn confirmar(pergunta: &str, out: &mut Saida<'_>) -> Resultado<bool> {
    out.escrever(pergunta)?;
    out.0.flush()?;
    let mut resposta = String::new();
    std::io::stdin().lock().read_line(&mut resposta)?;
    Ok(matches!(
        resposta.trim().to_lowercase().as_str(),
        "s" | "sim" | "y" | "yes"
    ))
}
