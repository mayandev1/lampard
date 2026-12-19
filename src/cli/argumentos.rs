//! Definição dos comandos e argumentos da linha de comando.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::exportadores::FormatoExportacao;
use crate::modelos::TipoTransacao;
use crate::relatorios::TipoRelatorio;

/// Lampard — relatórios financeiros locais e privados no terminal.
///
/// Seus dados ficam somente na sua máquina, num banco SQLite local.
#[derive(Debug, Parser)]
#[command(name = "lampard", version, about, long_about)]
pub struct Cli {
    /// Caminho do banco de dados (padrão: $LAMPARD_BANCO ou ~/.local/share/lampard/lampard.db).
    #[arg(long, global = true, value_name = "ARQUIVO")]
    pub banco: Option<PathBuf>,

    #[command(subcommand)]
    pub comando: Comando,
}

#[derive(Debug, Subcommand)]
pub enum Comando {
    /// Importa um extrato ou planilha (CSV, XLSX ou XLS).
    Importar(ArgsImportar),
    /// Mostra o histórico de importações.
    Importacoes,
    /// Lista e reclassifica transações.
    #[command(subcommand)]
    Transacoes(ComandoTransacoes),
    /// Gerencia categorias de receitas e despesas.
    #[command(subcommand)]
    Categorias(ComandoCategorias),
    /// Gerencia regras de categorização automática.
    #[command(subcommand)]
    Regras(ComandoRegras),
    /// Exibe um relatório no terminal.
    Relatorio(ArgsRelatorio),
    /// Exporta um relatório para CSV, JSON ou PDF.
    Exportar(ArgsExportar),
    /// Cria ou restaura backups do banco.
    #[command(subcommand)]
    Backup(ComandoBackup),
    /// Informações e verificação de integridade do banco.
    #[command(subcommand)]
    Banco(ComandoBanco),
    /// Abre a interface interativa no terminal (TUI).
    Tui,
}

impl Comando {
    /// Se o comando faz sentido num banco novo e, por isso, pode criá-lo.
    /// Os demais só consultam ou alteram dados existentes: num banco que não
    /// existe, falham em vez de criar um banco vazio.
    pub fn pode_criar_banco(&self) -> bool {
        matches!(
            self,
            Comando::Importar(_)
                | Comando::Categorias(ComandoCategorias::Criar { .. })
                | Comando::Regras(ComandoRegras::Criar { .. })
                | Comando::Backup(ComandoBackup::Restaurar { .. })
                | Comando::Tui
        )
    }
}

#[derive(Debug, Args)]
pub struct ArgsImportar {
    /// Arquivo a importar.
    pub arquivo: PathBuf,
    /// Indica a coluna de um campo: campo=coluna (nome ou número). Pode repetir.
    ///
    /// Campos: data, descricao, valor, credito, debito, tipo, categoria, conta.
    /// Extratos com colunas separadas de crédito e débito dispensam "valor".
    /// Exemplo: --mapear valor="Valor (R$)" --mapear data=1
    #[arg(long = "mapear", value_name = "CAMPO=COLUNA")]
    pub mapear: Vec<String>,
    /// Separador do CSV (detectado automaticamente se omitido).
    #[arg(long)]
    pub separador: Option<char>,
    /// Aba da planilha (padrão: a primeira).
    #[arg(long)]
    pub aba: Option<String>,
    /// Conta/origem atribuída às linhas que não informam uma.
    #[arg(long)]
    pub conta: Option<String>,
    /// Trata valores positivos como despesas (faturas de cartão).
    #[arg(long)]
    pub positivo_e_despesa: bool,
    /// Apenas mostra a prévia, sem gravar nada.
    #[arg(long, conflicts_with = "sim")]
    pub previa: bool,
    /// Confirma a importação sem perguntar.
    #[arg(long, short = 's')]
    pub sim: bool,
    /// Importa também as linhas que já existem no banco.
    #[arg(long)]
    pub incluir_duplicadas: bool,
    /// Quantas linhas mostrar na prévia.
    #[arg(long, default_value_t = 10)]
    pub linhas: usize,
}

#[derive(Debug, Subcommand)]
pub enum ComandoTransacoes {
    /// Lista transações (mais recentes primeiro).
    Listar(ArgsListarTransacoes),
    /// Define manualmente a categoria de uma transação.
    Categorizar {
        /// Id da transação (veja `transacoes listar`).
        id: i64,
        /// Nome da categoria.
        categoria: String,
    },
    /// Reaplica as regras de categorização às transações gravadas.
    Recategorizar {
        /// Inclui transações categorizadas manualmente.
        #[arg(long)]
        incluir_manuais: bool,
    },
}

#[derive(Debug, Args)]
pub struct ArgsListarTransacoes {
    #[command(flatten)]
    pub periodo: ArgsPeriodo,
    /// Somente receitas ou somente despesas.
    #[arg(long, value_enum)]
    pub tipo: Option<TipoArg>,
    /// Somente desta categoria.
    #[arg(long)]
    pub categoria: Option<String>,
    /// Trecho da descrição.
    #[arg(long)]
    pub busca: Option<String>,
    /// Número máximo de linhas.
    #[arg(long, default_value_t = 50)]
    pub limite: usize,
}

#[derive(Debug, Subcommand)]
pub enum ComandoCategorias {
    /// Lista as categorias com a quantidade de transações e regras.
    Listar,
    /// Cria uma categoria.
    Criar {
        nome: String,
        #[arg(long, value_enum)]
        tipo: TipoArg,
    },
    /// Renomeia uma categoria.
    Renomear {
        nome: String,
        novo_nome: String,
        /// Necessário quando o nome existe para receitas e despesas (ex.: Outros).
        #[arg(long, value_enum)]
        tipo: Option<TipoArg>,
    },
    /// Exclui uma categoria.
    Excluir {
        nome: String,
        #[arg(long, value_enum)]
        tipo: Option<TipoArg>,
        /// Move transações e regras para esta categoria antes de excluir.
        #[arg(long, value_name = "CATEGORIA")]
        mover_para: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ComandoRegras {
    /// Lista as regras de categorização.
    Listar,
    /// Cria uma regra: descrições com PALAVRA vão para a categoria.
    Criar {
        palavra: String,
        #[arg(long)]
        categoria: String,
        #[arg(long, value_enum)]
        tipo: Option<TipoArg>,
        /// Regras de maior prioridade vencem em caso de conflito.
        #[arg(long, default_value_t = 0, allow_hyphen_values = true)]
        prioridade: i64,
    },
    /// Edita uma regra.
    Editar {
        id: i64,
        #[arg(long)]
        palavra: Option<String>,
        #[arg(long)]
        categoria: Option<String>,
        #[arg(long, value_enum)]
        tipo: Option<TipoArg>,
        #[arg(long, allow_hyphen_values = true)]
        prioridade: Option<i64>,
        #[arg(long, conflicts_with = "desativar")]
        ativar: bool,
        #[arg(long)]
        desativar: bool,
    },
    /// Exclui uma regra.
    Excluir { id: i64 },
}

#[derive(Debug, Args)]
pub struct ArgsRelatorio {
    /// Tipo de relatório.
    #[arg(value_enum, default_value_t = RelatorioArg::Resumo)]
    pub tipo: RelatorioArg,
    #[command(flatten)]
    pub periodo: ArgsPeriodo,
    /// No relatório de comparação, período anterior (AAAA-MM ou AAAA).
    #[arg(long, value_name = "PERIODO")]
    pub comparar_com: Option<String>,
    /// Quantas maiores receitas/despesas destacar.
    #[arg(long, default_value_t = 5)]
    pub destaques: usize,
    /// Inclui a lista completa de transações no resumo.
    #[arg(long)]
    pub detalhado: bool,
}

#[derive(Debug, Args)]
pub struct ArgsExportar {
    /// Formato do arquivo.
    #[arg(long, short = 'f', value_enum)]
    pub formato: FormatoArg,
    /// Relatório a exportar.
    #[arg(long, short = 'r', value_enum, default_value_t = RelatorioArg::Resumo)]
    pub relatorio: RelatorioArg,
    #[command(flatten)]
    pub periodo: ArgsPeriodo,
    /// No relatório de comparação, período anterior (AAAA-MM ou AAAA).
    #[arg(long, value_name = "PERIODO")]
    pub comparar_com: Option<String>,
    /// Arquivo de saída (padrão: lampard-<relatório>-<período>.<formato> na pasta atual).
    #[arg(long, short = 'o', value_name = "ARQUIVO")]
    pub saida: Option<PathBuf>,
    /// Substitui o arquivo de saída, se existir.
    #[arg(long)]
    pub sobrescrever: bool,
}

#[derive(Debug, Subcommand)]
pub enum ComandoBackup {
    /// Cria um backup do banco.
    Criar {
        /// Arquivo de destino (padrão: pasta "backups" ao lado do banco).
        #[arg(long)]
        destino: Option<PathBuf>,
    },
    /// Substitui o banco atual pelo conteúdo de um backup.
    ///
    /// Antes, um backup automático do estado atual é criado.
    Restaurar {
        arquivo: PathBuf,
        /// Confirma sem perguntar.
        #[arg(long, short = 's')]
        sim: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ComandoBanco {
    /// Mostra o caminho, a versão do esquema e as quantidades de registros.
    Info,
    /// Verifica a integridade do banco.
    Verificar,
}

/// Filtro de período compartilhado por vários comandos.
#[derive(Debug, Args, Default)]
pub struct ArgsPeriodo {
    /// Mês (AAAA-MM) ou ano (AAAA), ex.: 2026-12.
    #[arg(long, value_name = "PERIODO", conflicts_with_all = ["mes", "ano", "de", "ate"])]
    pub periodo: Option<String>,
    /// Mês (1 a 12); use junto com --ano.
    #[arg(long, requires = "ano", value_parser = super::ajuda::ler_mes)]
    pub mes: Option<u32>,
    /// Ano com quatro dígitos, ex.: 2026.
    #[arg(long, conflicts_with_all = ["de", "ate"], value_parser = super::ajuda::ler_ano)]
    pub ano: Option<i32>,
    /// Data inicial (dd/mm/aaaa).
    #[arg(long, value_name = "DATA")]
    pub de: Option<String>,
    /// Data final (dd/mm/aaaa).
    #[arg(long, value_name = "DATA")]
    pub ate: Option<String>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum TipoArg {
    Receita,
    Despesa,
}

impl From<TipoArg> for TipoTransacao {
    fn from(t: TipoArg) -> Self {
        match t {
            TipoArg::Receita => TipoTransacao::Receita,
            TipoArg::Despesa => TipoTransacao::Despesa,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum RelatorioArg {
    Resumo,
    Receitas,
    Despesas,
    Categorias,
    #[value(alias = "evolucao")]
    Mensal,
    Comparacao,
    Historico,
}

impl From<RelatorioArg> for TipoRelatorio {
    fn from(r: RelatorioArg) -> Self {
        match r {
            RelatorioArg::Resumo => TipoRelatorio::Resumo,
            RelatorioArg::Receitas => TipoRelatorio::Receitas,
            RelatorioArg::Despesas => TipoRelatorio::Despesas,
            RelatorioArg::Categorias => TipoRelatorio::Categorias,
            RelatorioArg::Mensal => TipoRelatorio::Mensal,
            RelatorioArg::Comparacao => TipoRelatorio::Comparacao,
            RelatorioArg::Historico => TipoRelatorio::Historico,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FormatoArg {
    Csv,
    Json,
    Pdf,
}

impl From<FormatoArg> for FormatoExportacao {
    fn from(f: FormatoArg) -> Self {
        match f {
            FormatoArg::Csv => FormatoExportacao::Csv,
            FormatoArg::Json => FormatoExportacao::Json,
            FormatoArg::Pdf => FormatoExportacao::Pdf,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn definicao_da_cli_e_consistente() {
        Cli::command().debug_assert();
    }

    #[test]
    fn interpreta_exemplos_da_documentacao() {
        let ok = |args: &[&str]| Cli::try_parse_from(args).unwrap();
        ok(&["lampard", "importar", "extrato.csv"]);
        ok(&["lampard", "relatorio", "resumo"]);
        ok(&[
            "lampard",
            "relatorio",
            "mensal",
            "--mes",
            "12",
            "--ano",
            "2026",
        ]);
        ok(&["lampard", "relatorio", "evolucao", "--ano", "2026"]);
        ok(&["lampard", "exportar", "--formato", "pdf"]);
        ok(&[
            "lampard",
            "regras",
            "criar",
            "pet shop",
            "--categoria",
            "Compras",
            "--prioridade",
            "-1",
        ]);

        assert!(
            Cli::try_parse_from(["lampard", "relatorio", "resumo", "--mes", "12"]).is_err(),
            "--mes exige --ano"
        );
        assert!(
            Cli::try_parse_from([
                "lampard",
                "relatorio",
                "resumo",
                "--mes",
                "13",
                "--ano",
                "2026"
            ])
            .is_err()
        );
        assert!(
            Cli::try_parse_from([
                "lampard",
                "relatorio",
                "resumo",
                "--periodo",
                "2026",
                "--ano",
                "2026"
            ])
            .is_err()
        );
    }
}
