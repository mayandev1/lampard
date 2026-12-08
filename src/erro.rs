//! Tipo de erro único da biblioteca.
//!
//! Cada variante descreve uma falha que o código chamador pode querer tratar
//! de forma diferente. As mensagens são exibidas ao usuário, por isso estão
//! em português e evitam jargão quando possível.

use thiserror::Error;

/// Erros que as operações do Lampard podem produzir.
#[derive(Debug, Error)]
pub enum Erro {
    #[error("erro no banco de dados: {0}")]
    Banco(#[from] rusqlite::Error),

    #[error("erro de leitura/escrita: {0}")]
    Io(#[from] std::io::Error),

    #[error("falha ao aplicar a migração {versao} do banco: {origem}")]
    Migracao {
        versao: u32,
        #[source]
        origem: rusqlite::Error,
    },

    #[error(
        "o banco está na versão de esquema {encontrada}, mas esta versão do Lampard \
         conhece somente até a {suportada}; atualize o Lampard"
    )]
    EsquemaFuturo { encontrada: u32, suportada: u32 },

    #[error(
        "não foi possível determinar onde guardar o banco: defina a variável HOME \
         ou LAMPARD_BANCO"
    )]
    SemPastaDeDados,

    /// Dado de entrada inválido (valor, data, arquivo, parâmetro…).
    #[error("{0}")]
    Validacao(String),

    /// Registro procurado não existe (categoria, regra, transação…).
    #[error("{0} não encontrado(a)")]
    NaoEncontrado(String),
}

/// Atalho para `Result<T, Erro>`.
pub type Resultado<T> = std::result::Result<T, Erro>;
