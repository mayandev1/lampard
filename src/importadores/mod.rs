//! Importação de extratos e planilhas (CSV, XLSX e XLS).
//!
//! O processo tem duas fases, para que nada seja gravado sem confirmação:
//!
//! 1. [`preparar`] lê o arquivo, localiza o cabeçalho, identifica as colunas,
//!    valida cada linha e marca possíveis duplicidades, devolvendo uma
//!    [`PreviaImportacao`]. Nada é gravado.
//! 2. [`confirmar`] grava a prévia numa única transação SQL e registra a
//!    importação no histórico.
//!
//! Nenhuma linha é descartada em silêncio: linhas inválidas aparecem em
//! [`PreviaImportacao::erros`] com o número da linha e o motivo.

mod leitura_csv;
mod leitura_excel;
pub mod mapeamento;
pub mod valores;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use chrono::NaiveDate;
use rusqlite::Connection;
use rust_decimal::Decimal;

pub use mapeamento::{Campo, Mapeamento};

use crate::banco::{categorias, importacoes, transacoes};
use crate::categorizacao::Categorizador;
use crate::erro::{Erro, Resultado};
use crate::modelos::dinheiro::para_centavos;
use crate::modelos::{NovaTransacao, TipoTransacao};
use crate::texto::normalizar;

/// Conteúdo de uma célula, já com o tipo identificado.
#[derive(Debug, Clone, PartialEq)]
pub enum Celula {
    Vazia,
    Texto(String),
    /// Número vindo do Excel (no CSV tudo é texto).
    Numero(Decimal),
    /// Data vinda do Excel.
    Data(NaiveDate),
}

impl Celula {
    /// Representação textual, para cabeçalhos e mensagens.
    pub fn como_texto(&self) -> String {
        match self {
            Celula::Vazia => String::new(),
            Celula::Texto(t) => t.clone(),
            Celula::Numero(n) => n.to_string(),
            Celula::Data(d) => d.format("%d/%m/%Y").to_string(),
        }
    }

    fn vazia(&self) -> bool {
        matches!(self, Celula::Vazia)
    }
}

/// Linha lida do arquivo, com seu número original (começando em 1).
#[derive(Debug, Clone, PartialEq)]
pub struct LinhaBruta {
    pub numero: usize,
    pub celulas: Vec<Celula>,
}

/// Formato do arquivo importado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    Csv,
    Xlsx,
    Xls,
}

impl Formato {
    /// Identifica o formato pela extensão.
    pub fn do_caminho(caminho: &Path) -> Resultado<Self> {
        let extensao = caminho
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        match extensao.as_deref() {
            Some("csv" | "txt") => Ok(Formato::Csv),
            Some("xlsx" | "xlsm") => Ok(Formato::Xlsx),
            Some("xls") => Ok(Formato::Xls),
            _ => Err(Erro::Validacao(format!(
                "formato não suportado: {} (use .csv, .xlsx ou .xls)",
                caminho.display()
            ))),
        }
    }

    pub fn como_texto(self) -> &'static str {
        match self {
            Formato::Csv => "csv",
            Formato::Xlsx => "xlsx",
            Formato::Xls => "xls",
        }
    }
}

impl fmt::Display for Formato {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.como_texto())
    }
}

/// Opções de importação. Todas são opcionais.
#[derive(Debug, Clone, Default)]
pub struct Opcoes {
    /// Ajustes de colunas no formato `campo=coluna`.
    pub ajustes_mapeamento: Vec<String>,
    /// Separador do CSV; detectado quando ausente.
    pub separador: Option<char>,
    /// Aba da planilha; a primeira quando ausente.
    pub aba: Option<String>,
    /// Conta/origem atribuída às linhas que não informam uma.
    pub conta: Option<String>,
    /// Valores positivos são despesas (comum em faturas de cartão).
    pub positivo_e_despesa: bool,
}

/// Linha válida, pronta para ser gravada.
#[derive(Debug, Clone, PartialEq)]
pub struct RegistroPrevia {
    pub linha: usize,
    pub transacao: NovaTransacao,
    /// Nome da categoria atribuída (para exibição).
    pub categoria: Option<String>,
    /// Já existe uma transação igual no banco.
    pub duplicada: bool,
}

/// Linha que não pôde ser interpretada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErroLinha {
    pub linha: usize,
    pub mensagem: String,
}

/// Resultado da leitura e validação, antes de gravar qualquer coisa.
#[derive(Debug, Clone)]
pub struct PreviaImportacao {
    pub arquivo: String,
    pub formato: Formato,
    pub cabecalhos: Vec<String>,
    pub linha_cabecalho: usize,
    pub mapeamento: Mapeamento,
    /// Linhas de dados não vazias após o cabeçalho.
    pub total_linhas: usize,
    pub registros: Vec<RegistroPrevia>,
    pub erros: Vec<ErroLinha>,
    pub avisos: Vec<String>,
}

impl PreviaImportacao {
    pub fn novos(&self) -> usize {
        self.registros.iter().filter(|r| !r.duplicada).count()
    }

    pub fn duplicados(&self) -> usize {
        self.registros.iter().filter(|r| r.duplicada).count()
    }

    /// Nome do cabeçalho mapeado para o campo, se houver.
    pub fn coluna_de(&self, campo: Campo) -> Option<&str> {
        self.mapeamento
            .coluna(campo)
            .and_then(|i| self.cabecalhos.get(i))
            .map(String::as_str)
    }
}

/// Resultado de uma importação confirmada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumoImportacao {
    pub importacao_id: i64,
    pub importadas: usize,
    pub duplicadas_ignoradas: usize,
    pub com_erro: usize,
}

/// Lê, valida e categoriza o arquivo, sem gravar nada.
pub fn preparar(conn: &Connection, caminho: &Path, opcoes: &Opcoes) -> Resultado<PreviaImportacao> {
    let formato = Formato::do_caminho(caminho)?;
    if caminho.is_dir() {
        return Err(Erro::Validacao(format!(
            "{} é uma pasta; indique o arquivo do extrato",
            caminho.display()
        )));
    }
    if !caminho.exists() {
        return Err(Erro::NaoEncontrado(format!(
            "arquivo {}",
            caminho.display()
        )));
    }
    let linhas = match formato {
        Formato::Csv => leitura_csv::ler(
            &std::fs::read(caminho).map_err(Erro::no_arquivo("ler", caminho))?,
            opcoes.separador,
        )?,
        Formato::Xlsx | Formato::Xls => leitura_excel::ler(caminho, opcoes.aba.as_deref())?,
    };
    let arquivo = caminho.file_name().map_or_else(
        || caminho.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );

    let mut previa = interpretar(arquivo, formato, linhas, opcoes)?;
    categorizar(conn, &mut previa)?;
    marcar_duplicidades(conn, &mut previa)?;
    Ok(previa)
}

/// Grava a prévia numa única transação SQL: ou tudo é gravado, ou nada.
///
/// Linhas duplicadas são ignoradas, a menos que `incluir_duplicadas` seja verdadeiro.
pub fn confirmar(
    conn: &mut Connection,
    previa: &PreviaImportacao,
    incluir_duplicadas: bool,
) -> Resultado<ResumoImportacao> {
    let a_gravar: Vec<&RegistroPrevia> = previa
        .registros
        .iter()
        .filter(|r| incluir_duplicadas || !r.duplicada)
        .collect();
    let duplicadas_ignoradas = previa.registros.len() - a_gravar.len();

    let tx = conn.transaction()?;
    let importacao_id = importacoes::registrar(
        &tx,
        &previa.arquivo,
        previa.formato.como_texto(),
        previa.total_linhas,
        a_gravar.len(),
        duplicadas_ignoradas,
        previa.erros.len(),
    )?;
    for registro in &a_gravar {
        transacoes::inserir(&tx, &registro.transacao, Some(importacao_id))
            .map_err(|e| Erro::Validacao(format!("linha {}: {e}", registro.linha)))?;
    }
    tx.commit()?;

    Ok(ResumoImportacao {
        importacao_id,
        importadas: a_gravar.len(),
        duplicadas_ignoradas,
        com_erro: previa.erros.len(),
    })
}

/// Valor de uma célula e a natureza indicada por um sufixo D/C, se houver.
/// `None` para célula vazia.
fn ler_valor(celula: &Celula) -> Resultado<Option<(Decimal, Option<TipoTransacao>)>> {
    match celula {
        Celula::Vazia => Ok(None),
        Celula::Numero(n) => Ok(Some((*n, None))),
        Celula::Texto(t) => {
            let (numero, natureza) = valores::separar_natureza(t);
            Ok(Some((valores::interpretar_valor(numero)?, natureza)))
        }
        Celula::Data(_) => Err(Erro::Validacao("a coluna de valor contém uma data".into())),
    }
}

/// Extratos com colunas separadas: o crédito é receita e o débito, despesa,
/// qualquer que seja o sinal escrito. Zero conta como vazio, porque alguns
/// bancos preenchem a outra coluna com 0,00.
fn valor_de_credito_e_debito(
    credito: &Celula,
    debito: &Celula,
) -> Resultado<(Decimal, Option<TipoTransacao>)> {
    let ler = |celula| -> Resultado<Option<Decimal>> {
        Ok(ler_valor(celula)?.map(|(v, _)| v).filter(|v| !v.is_zero()))
    };
    match (ler(credito)?, ler(debito)?) {
        (Some(c), None) => Ok((c.abs(), Some(TipoTransacao::Receita))),
        (None, Some(d)) => Ok((d.abs(), Some(TipoTransacao::Despesa))),
        (Some(_), Some(_)) => Err(Erro::Validacao(
            "a linha tem valor de crédito e de débito ao mesmo tempo".into(),
        )),
        (None, None) => Err(Erro::Validacao("valor vazio".into())),
    }
}

/// Linhas como "SALDO ANTERIOR" ou "Saldo do dia" informam o saldo da
/// conta, não uma transação: importá-las contaria dinheiro que não entrou.
fn eh_linha_de_saldo(linha: &LinhaBruta, mapeamento: &Mapeamento) -> bool {
    mapeamento
        .coluna(Campo::Descricao)
        .and_then(|i| linha.celulas.get(i))
        .is_some_and(|c| normalizar(&c.como_texto()).starts_with("saldo"))
}

/// Transforma as linhas brutas em registros e erros (sem acesso ao banco).
fn interpretar(
    arquivo: String,
    formato: Formato,
    linhas: Vec<LinhaBruta>,
    opcoes: &Opcoes,
) -> Resultado<PreviaImportacao> {
    let linhas: Vec<LinhaBruta> = linhas
        .into_iter()
        .filter(|l| !l.celulas.iter().all(Celula::vazia))
        .collect();
    if linhas.is_empty() {
        return Err(Erro::Validacao(format!("o arquivo {arquivo} está vazio")));
    }

    let (posicao, mut mapeamento) = localizar_cabecalho(&linhas, &opcoes.ajustes_mapeamento);
    let cabecalhos: Vec<String> = linhas[posicao]
        .celulas
        .iter()
        .map(Celula::como_texto)
        .collect();
    mapeamento.ajustar(&opcoes.ajustes_mapeamento, &cabecalhos)?;
    if !mapeamento.completo() {
        let faltando: Vec<&str> = mapeamento
            .faltando()
            .iter()
            .map(|c| match c {
                Campo::Valor => "valor (ou credito e debito)",
                outro => outro.nome(),
            })
            .collect();
        return Err(Erro::Validacao(format!(
            "não identifiquei as colunas: {}. Colunas encontradas: {}. \
             Indique-as com --mapear campo=coluna (ex.: --mapear valor=\"Valor (R$)\")",
            faltando.join(", "),
            cabecalhos.join(" | ")
        )));
    }

    let mut avisos = Vec::new();
    if posicao > 0 {
        avisos.push(format!(
            "{posicao} linha(s) antes do cabeçalho (linha {}) foram ignoradas",
            linhas[posicao].numero
        ));
    }

    let (saldos, dados): (Vec<&LinhaBruta>, Vec<&LinhaBruta>) = linhas[posicao + 1..]
        .iter()
        .partition(|l| eh_linha_de_saldo(l, &mapeamento));
    if !saldos.is_empty() {
        let numeros: Vec<String> = saldos.iter().map(|l| l.numero.to_string()).collect();
        avisos.push(format!(
            "{} linha(s) de saldo ignorada(s), por não serem transações (linha {})",
            saldos.len(),
            numeros.join(", ")
        ));
    }

    let mut registros = Vec::new();
    let mut erros = Vec::new();
    for linha in &dados {
        match interpretar_linha(linha, &mapeamento, opcoes) {
            Ok((transacao, categoria)) => registros.push(RegistroPrevia {
                linha: linha.numero,
                transacao,
                categoria,
                duplicada: false,
            }),
            Err(e) => erros.push(ErroLinha {
                linha: linha.numero,
                mensagem: e.to_string(),
            }),
        }
    }

    Ok(PreviaImportacao {
        arquivo,
        formato,
        cabecalhos,
        linha_cabecalho: linhas[posicao].numero,
        mapeamento,
        total_linhas: dados.len(),
        registros,
        erros,
        avisos,
    })
}

/// Procura, nas primeiras linhas, um cabeçalho com data, descrição e valor.
/// Extratos às vezes trazem nome do banco, agência etc. antes da tabela.
fn localizar_cabecalho(linhas: &[LinhaBruta], ajustes: &[String]) -> (usize, Mapeamento) {
    let candidatos: Vec<(usize, Mapeamento)> = linhas
        .iter()
        .take(20)
        .enumerate()
        .map(|(i, l)| {
            let textos: Vec<String> = l.celulas.iter().map(Celula::como_texto).collect();
            let mut mapa = Mapeamento::detectar(&textos);
            // Os ajustes do usuário (--mapear) também valem para achar o
            // cabeçalho; numa linha sem a coluna indicada, eles não se aplicam.
            let _ = mapa.ajustar(ajustes, &textos);
            (i, mapa)
        })
        .collect();
    if let Some(completo) = candidatos.iter().find(|(_, m)| m.completo()) {
        return completo.clone();
    }
    // Nenhuma linha serve: fica a que mais se parece com um cabeçalho, para a
    // mensagem de erro mostrar as colunas certas (e não o título do extrato).
    candidatos
        .into_iter()
        .max_by_key(|(i, m)| (m.identificados(), std::cmp::Reverse(*i)))
        .unwrap_or_default()
}

fn interpretar_linha(
    linha: &LinhaBruta,
    mapeamento: &Mapeamento,
    opcoes: &Opcoes,
) -> Resultado<(NovaTransacao, Option<String>)> {
    let celula = |campo: Campo| -> &Celula {
        mapeamento
            .coluna(campo)
            .and_then(|i| linha.celulas.get(i))
            .unwrap_or(&Celula::Vazia)
    };
    let texto = |campo: Campo| -> Option<String> {
        Some(celula(campo).como_texto()).filter(|t| !t.trim().is_empty())
    };

    let data = match celula(Campo::Data) {
        Celula::Data(d) => *d,
        Celula::Vazia => return Err(Erro::Validacao("data vazia".into())),
        outra => valores::interpretar_data(&outra.como_texto())?,
    };
    let descricao =
        texto(Campo::Descricao).ok_or_else(|| Erro::Validacao("descrição vazia".into()))?;
    let (valor, natureza) = if mapeamento.usa_credito_debito() {
        valor_de_credito_e_debito(celula(Campo::Credito), celula(Campo::Debito))?
    } else {
        match ler_valor(celula(Campo::Valor))? {
            Some(lido) => lido,
            None => return Err(Erro::Validacao("valor vazio".into())),
        }
    };
    if valor.is_zero() {
        return Err(Erro::Validacao("valor zero".into()));
    }
    // Garante já na prévia que o valor cabe em centavos (até 2 casas).
    para_centavos(valor)?;

    // A natureza explícita (sufixo D/C, coluna de crédito ou débito) vem
    // antes da coluna de tipo e do sinal do valor.
    let tipo = match (natureza, texto(Campo::Tipo)) {
        (Some(tipo), _) => tipo,
        (None, Some(t)) => t.parse::<TipoTransacao>()?,
        (None, None) if valor.is_sign_negative() != opcoes.positivo_e_despesa => {
            TipoTransacao::Despesa
        }
        (None, None) => TipoTransacao::Receita,
    };

    let transacao = NovaTransacao {
        data,
        descricao,
        valor: valor.abs(),
        tipo,
        categoria_id: None,
        conta: texto(Campo::Conta).or_else(|| opcoes.conta.clone()),
        categorizacao_manual: false,
    };
    Ok((transacao, texto(Campo::Categoria)))
}

/// Atribui categorias: a informada no arquivo, se existir no banco; senão,
/// a sugerida pelas regras de categorização.
fn categorizar(conn: &Connection, previa: &mut PreviaImportacao) -> Resultado<()> {
    let categorizador = Categorizador::carregar(conn)?;
    let mut desconhecidas: Vec<String> = Vec::new();

    for registro in &mut previa.registros {
        let t = &mut registro.transacao;
        if let Some(nome) = registro.categoria.take() {
            match categorias::buscar_por_nome(conn, &nome, Some(t.tipo)) {
                Ok(c) => {
                    t.categoria_id = Some(c.id);
                    t.categorizacao_manual = true;
                    registro.categoria = Some(c.nome);
                    continue;
                }
                Err(_) => {
                    if !desconhecidas.contains(&nome) {
                        desconhecidas.push(nome);
                    }
                }
            }
        }
        if let Some(c) = categorizador.sugerir(&t.descricao, t.tipo) {
            t.categoria_id = Some(c.id);
            registro.categoria = Some(c.nome.clone());
        }
    }

    if !desconhecidas.is_empty() {
        previa.avisos.push(format!(
            "categorias do arquivo que não existem no Lampard (usadas as regras automáticas): {}. \
             Crie-as com `lampard categorias criar` se quiser usá-las",
            desconhecidas.join(", ")
        ));
    }
    Ok(())
}

/// Marca como duplicadas as linhas que já existem no banco.
///
/// Usa contagem: se o banco tem 1 "Café R$ 5,00" no dia e o arquivo tem 2,
/// só um deles é duplicado. Assim, reimportar o mesmo extrato não duplica
/// nada, mas duas compras iguais legítimas no mesmo dia continuam possíveis.
fn marcar_duplicidades(conn: &Connection, previa: &mut PreviaImportacao) -> Resultado<()> {
    let mut no_banco: HashMap<String, i64> = HashMap::new();
    let mut no_arquivo: HashMap<String, Vec<usize>> = HashMap::new();

    for registro in &mut previa.registros {
        let chave = registro.transacao.chave_duplicidade();
        let restantes = match no_banco.get_mut(&chave) {
            Some(n) => n,
            None => no_banco
                .entry(chave.clone())
                .or_insert(transacoes::contar_por_chave(conn, &chave)?),
        };
        if *restantes > 0 {
            *restantes -= 1;
            registro.duplicada = true;
        }
        no_arquivo.entry(chave).or_default().push(registro.linha);
    }

    let mut repetidas: Vec<Vec<usize>> = no_arquivo.into_values().filter(|l| l.len() > 1).collect();
    repetidas.sort();
    for linhas in repetidas {
        let lista: Vec<String> = linhas.iter().map(usize::to_string).collect();
        previa.avisos.push(format!(
            "as linhas {} são idênticas; todas são consideradas transações distintas",
            lista.join(", ")
        ));
    }
    Ok(())
}

/// Ajuda para os testes: interpreta texto CSV direto, sem arquivo.
#[cfg(test)]
pub(crate) fn interpretar_csv_em_memoria(
    conn: &Connection,
    conteudo: &str,
    opcoes: &Opcoes,
) -> Resultado<PreviaImportacao> {
    let linhas = leitura_csv::ler(conteudo.as_bytes(), opcoes.separador)?;
    let mut previa = interpretar("memoria.csv".into(), Formato::Csv, linhas, opcoes)?;
    categorizar(conn, &mut previa)?;
    marcar_duplicidades(conn, &mut previa)?;
    Ok(previa)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::abrir_em_memoria;

    const EXTRATO: &str = "\
Banco Fictício S.A.;;;
Agência 0000 Conta 00000-0;;;
Data;Histórico;Valor (R$);Categoria
01/12/2026;Salário Empresa Exemplo;5.000,00;
02/12/2026;Padaria Pão Quente;-12,50;
02/12/2026;Padaria Pão Quente;-12,50;
03/12/2026;Uber *Viagem;-23,90;Transporte
05/12/2026;Linha sem valor;;
31/02/2026;Data impossível;-1,00;
;;;
Saldo final;;4.951,10;
";

    fn previa(conn: &Connection) -> PreviaImportacao {
        interpretar_csv_em_memoria(conn, EXTRATO, &Opcoes::default()).unwrap()
    }

    /// Prévia de um CSV escrito no teste, com as opções dadas.
    fn previa_de(csv: &str, opcoes: &Opcoes) -> PreviaImportacao {
        let conn = abrir_em_memoria().unwrap();
        interpretar_csv_em_memoria(&conn, csv, opcoes).unwrap()
    }

    /// (linha, valor com sinal) de cada registro, para comparar fácil.
    fn valores(p: &PreviaImportacao) -> Vec<(usize, String)> {
        p.registros
            .iter()
            .map(|r| {
                let sinal = match r.transacao.tipo {
                    TipoTransacao::Receita => "+",
                    TipoTransacao::Despesa => "-",
                };
                (r.linha, format!("{sinal}{}", r.transacao.valor))
            })
            .collect()
    }

    #[test]
    fn colunas_de_credito_e_debito() {
        let p = previa_de(
            "Data;Histórico;Crédito;Débito;Saldo\n\
             01/12/2026;Pix recebido;500,00;;1.500,00\n\
             02/12/2026;Mercado;;-120,50;1.379,50\n\
             03/12/2026;Tarifa;0,00;30,00;1.349,50\n\
             04/12/2026;Estorno estranho;10,00;10,00;1.349,50\n\
             05/12/2026;Sem valor;;;1.349,50\n",
            &Opcoes::default(),
        );
        assert!(p.mapeamento.usa_credito_debito());
        assert_eq!(
            valores(&p),
            vec![
                (2, "+500.00".into()),
                (3, "-120.50".into()),
                (4, "-30.00".into())
            ],
            "débito é despesa mesmo escrito negativo; 0,00 conta como vazio"
        );
        let erros: Vec<(usize, &str)> = p
            .erros
            .iter()
            .map(|e| (e.linha, e.mensagem.as_str()))
            .collect();
        assert_eq!(
            erros,
            vec![
                (5, "a linha tem valor de crédito e de débito ao mesmo tempo"),
                (6, "valor vazio")
            ]
        );
    }

    #[test]
    fn natureza_explicita_vence_a_opcao_de_positivos() {
        let csv = "Data;Descrição;Valor\n01/12/2026;Compra;80,00 D\n02/12/2026;Estorno;80,00 C\n03/12/2026;Loja;50,00\n";
        let fatura = Opcoes {
            positivo_e_despesa: true,
            ..Default::default()
        };
        assert_eq!(
            valores(&previa_de(csv, &fatura)),
            vec![
                (2, "-80.00".into()),
                (3, "+80.00".into()),
                (4, "-50.00".into())
            ],
            "o C continua receita; só o valor sem sufixo segue a opção"
        );
    }

    #[test]
    fn linhas_de_saldo_sao_ignoradas_com_aviso() {
        let p = previa_de(
            "Data;Histórico;Valor\n\
             01/12/2026;SALDO ANTERIOR;1.000,00\n\
             02/12/2026;Pagamento saldo devedor;-200,00\n\
             31/12/2026;Saldo do dia;800,00\n",
            &Opcoes::default(),
        );
        assert_eq!(
            valores(&p),
            vec![(3, "-200.00".into())],
            "só começa com saldo"
        );
        assert_eq!(p.total_linhas, 1);
        assert!(p.erros.is_empty());
        assert!(
            p.avisos
                .iter()
                .any(|a| a.contains("2 linha(s) de saldo") && a.contains("linha 2, 4")),
            "{:?}",
            p.avisos
        );
    }

    #[test]
    fn mapear_tambem_acha_o_cabecalho_depois_do_preambulo() {
        let csv = "Extrato fictício\nConta 0000\nQuando;O quê;Quanto\n01/12/2026;Mercado;-10,00\n";
        let opcoes = Opcoes {
            ajustes_mapeamento: vec![
                "data=Quando".into(),
                "descricao=O quê".into(),
                "valor=Quanto".into(),
            ],
            ..Default::default()
        };
        let p = previa_de(csv, &opcoes);
        assert_eq!(p.linha_cabecalho, 3);
        assert_eq!(valores(&p), vec![(4, "-10.00".into())]);
    }

    #[test]
    fn erro_de_colunas_mostra_a_linha_que_parece_cabecalho() {
        let conn = abrir_em_memoria().unwrap();
        let erro = interpretar_csv_em_memoria(
            &conn,
            "Extrato fictício\nData;Histórico;Quanto\n01/12/2026;Mercado;-10,00\n",
            &Opcoes::default(),
        )
        .unwrap_err()
        .to_string();
        assert!(erro.contains("valor (ou credito e debito)"), "{erro}");
        assert!(erro.contains("Data | Histórico | Quanto"), "{erro}");
        assert!(!erro.contains("Extrato fictício"), "{erro}");
    }

    #[test]
    fn localiza_cabecalho_depois_do_preambulo() {
        let conn = abrir_em_memoria().unwrap();
        let p = previa(&conn);
        assert_eq!(p.linha_cabecalho, 3);
        assert_eq!(p.coluna_de(Campo::Valor), Some("Valor (R$)"));
        assert!(p.avisos.iter().any(|a| a.contains("antes do cabeçalho")));
    }

    #[test]
    fn nenhuma_linha_e_descartada_em_silencio() {
        let conn = abrir_em_memoria().unwrap();
        let p = previa(&conn);
        assert_eq!(p.total_linhas, 7, "a linha totalmente vazia não conta");
        assert_eq!(p.registros.len() + p.erros.len(), p.total_linhas);
        let linhas_com_erro: Vec<usize> = p.erros.iter().map(|e| e.linha).collect();
        assert_eq!(linhas_com_erro, vec![8, 9, 11]);
        assert!(p.erros[0].mensagem.contains("valor vazio"));
        assert!(p.erros[1].mensagem.contains("data inválida"));
    }

    #[test]
    fn sinal_define_tipo_e_valor_fica_positivo() {
        let conn = abrir_em_memoria().unwrap();
        let p = previa(&conn);
        let salario = &p.registros[0].transacao;
        assert_eq!(salario.tipo, TipoTransacao::Receita);
        assert_eq!(salario.valor, Decimal::new(500_000, 2));
        let padaria = &p.registros[1].transacao;
        assert_eq!(padaria.tipo, TipoTransacao::Despesa);
        assert_eq!(padaria.valor, Decimal::new(1250, 2));
    }

    #[test]
    fn categoria_do_arquivo_e_respeitada() {
        let conn = abrir_em_memoria().unwrap();
        let p = previa(&conn);
        let uber = &p.registros[3];
        assert_eq!(uber.categoria.as_deref(), Some("Transporte"));
        assert!(uber.transacao.categorizacao_manual);
    }

    #[test]
    fn reimportar_o_mesmo_arquivo_nao_duplica() {
        let mut conn = abrir_em_memoria().unwrap();
        let p = previa(&conn);
        assert_eq!(p.duplicados(), 0);
        assert!(p.avisos.iter().any(|a| a.contains("linhas 5, 6")));

        let r = confirmar(&mut conn, &p, false).unwrap();
        assert_eq!(r.importadas, 4);
        assert_eq!(r.com_erro, 3);

        let de_novo = previa(&conn);
        assert_eq!(de_novo.duplicados(), 4);
        assert_eq!(de_novo.novos(), 0);
        let r2 = confirmar(&mut conn, &de_novo, false).unwrap();
        assert_eq!(r2.importadas, 0);
        assert_eq!(r2.duplicadas_ignoradas, 4);

        let historico = importacoes::listar(&conn).unwrap();
        assert_eq!(historico.len(), 2);
        assert_eq!(historico[0].duplicadas, 4);
    }

    #[test]
    fn coluna_de_tipo_e_fatura_de_cartao() {
        let conn = abrir_em_memoria().unwrap();
        let csv = "Data;Descrição;Valor;D/C\n01/12/2026;Estorno;10,00;C\n01/12/2026;Loja;10,00;D\n";
        let p = interpretar_csv_em_memoria(&conn, csv, &Opcoes::default()).unwrap();
        assert_eq!(p.registros[0].transacao.tipo, TipoTransacao::Receita);
        assert_eq!(p.registros[1].transacao.tipo, TipoTransacao::Despesa);

        let fatura =
            "Data;Descrição;Valor\n01/12/2026;Loja;10,00\n02/12/2026;Pagamento recebido;-10,00\n";
        let opcoes = Opcoes {
            positivo_e_despesa: true,
            ..Default::default()
        };
        let p = interpretar_csv_em_memoria(&conn, fatura, &opcoes).unwrap();
        assert_eq!(p.registros[0].transacao.tipo, TipoTransacao::Despesa);
        assert_eq!(p.registros[1].transacao.tipo, TipoTransacao::Receita);
    }

    #[test]
    fn explica_colunas_nao_identificadas() {
        let conn = abrir_em_memoria().unwrap();
        let erro = interpretar_csv_em_memoria(
            &conn,
            "Quando;O quê;Quanto\n01/12/2026;x;1\n",
            &Opcoes::default(),
        )
        .unwrap_err()
        .to_string();
        assert!(erro.contains("data, descricao, valor"), "{erro}");
        assert!(erro.contains("Quando | O quê | Quanto"), "{erro}");

        let opcoes = Opcoes {
            ajustes_mapeamento: vec![
                "data=Quando".into(),
                "descricao=O quê".into(),
                "valor=3".into(),
            ],
            ..Default::default()
        };
        let p = interpretar_csv_em_memoria(&conn, "Quando;O quê;Quanto\n01/12/2026;x;1\n", &opcoes)
            .unwrap();
        assert_eq!(p.registros.len(), 1);
    }

    #[test]
    fn conta_padrao_e_aplicada() {
        let conn = abrir_em_memoria().unwrap();
        let opcoes = Opcoes {
            conta: Some("Nubank".into()),
            ..Default::default()
        };
        let p = interpretar_csv_em_memoria(
            &conn,
            "Data;Descrição;Valor\n01/12/2026;x;-1,00\n",
            &opcoes,
        )
        .unwrap();
        assert_eq!(p.registros[0].transacao.conta.as_deref(), Some("Nubank"));
    }
}
