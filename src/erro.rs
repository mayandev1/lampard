//! Tipo de erro único da biblioteca.
//!
//! Cada variante descreve uma falha que o código chamador pode querer tratar
//! de forma diferente. As mensagens são exibidas ao usuário, por isso estão
//! em português e evitam jargão quando possível.

use std::io;
use std::path::{Path, PathBuf};

use rusqlite::ErrorCode;
use thiserror::Error;

/// Erros que as operações do Lampard podem produzir.
#[derive(Debug, Error)]
pub enum Erro {
    #[error("erro no banco de dados: {}", motivo_banco(.0))]
    Banco(#[from] rusqlite::Error),

    #[error("erro de leitura/escrita: {}", motivo_io(.0))]
    Io(#[from] io::Error),

    /// Falha de leitura/escrita num arquivo conhecido; a mensagem diz qual.
    #[error("não foi possível {acao} {}: {}", .caminho.display(), motivo_io(.origem))]
    Arquivo {
        acao: &'static str,
        caminho: PathBuf,
        #[source]
        origem: io::Error,
    },

    /// O arquivo do banco não é um banco SQLite: o SQLite nem consegue abri-lo.
    #[error(
        "{} não é um banco do Lampard ou está danificado demais para ser aberto; \
         se for o seu banco, renomeie o arquivo (para guardá-lo) e restaure um \
         backup com: lampard backup restaurar <arquivo>",
        .caminho.display()
    )]
    BancoInvalido { caminho: PathBuf },

    /// Comando de consulta num banco que ainda não existe. Não criamos um
    /// banco vazio: um caminho digitado errado pareceria "dados sumiram".
    #[error(
        "o banco {} não existe; confira o caminho (--banco ou LAMPARD_BANCO) \
         ou comece importando um extrato com: lampard importar <arquivo>",
        .caminho.display()
    )]
    BancoInexistente { caminho: PathBuf },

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

impl Erro {
    /// Para `map_err`: o erro de leitura/escrita passa a dizer a ação e o
    /// arquivo, ex.: `fs::read(c).map_err(Erro::no_arquivo("ler", c))`.
    pub fn no_arquivo(acao: &'static str, caminho: &Path) -> impl FnOnce(io::Error) -> Erro {
        let caminho = caminho.to_path_buf();
        move |origem| Erro::Arquivo {
            acao,
            caminho,
            origem,
        }
    }
}

/// Motivo em português para os erros de arquivo mais comuns. Os raros ficam
/// com o texto do sistema, que ao menos é preciso.
fn motivo_io(erro: &io::Error) -> String {
    use io::ErrorKind as K;
    let motivo = match erro.kind() {
        K::NotFound => "não existe",
        K::PermissionDenied => "sem permissão de acesso",
        K::AlreadyExists => "o arquivo já existe",
        K::IsADirectory => "é uma pasta, não um arquivo",
        K::NotADirectory => "uma parte do caminho não é uma pasta",
        K::StorageFull => "não há espaço livre no disco",
        K::ReadOnlyFilesystem => "o disco está somente para leitura",
        K::InvalidFilename => "nome de arquivo inválido",
        _ => return erro.to_string(),
    };
    motivo.to_string()
}

/// Motivo em português para as falhas do SQLite que o usuário pode resolver.
/// As demais (como restrições violadas) ficam com o texto do SQLite.
fn motivo_banco(erro: &rusqlite::Error) -> String {
    let motivo = match erro.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
            "o banco está em uso por outro processo; tente de novo em instantes"
        }
        Some(ErrorCode::ReadOnly) => {
            "o banco está somente para leitura; confira as permissões do arquivo"
        }
        Some(ErrorCode::PermissionDenied) => "sem permissão de acesso ao banco",
        Some(ErrorCode::DiskFull) => "não há espaço livre no disco",
        Some(ErrorCode::CannotOpen) => "não foi possível abrir o arquivo do banco",
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
            "o banco está danificado (lampard banco verificar mostra os detalhes); \
             restaure um backup com: lampard backup restaurar <arquivo>"
        }
        _ => return erro.to_string(),
    };
    motivo.to_string()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn erros_de_arquivo_dizem_qual_arquivo_e_o_motivo() {
        let erro = Erro::no_arquivo("ler", Path::new("/tmp/extrato.csv"))(io::Error::from(
            io::ErrorKind::PermissionDenied,
        ));
        assert_eq!(
            erro.to_string(),
            "não foi possível ler /tmp/extrato.csv: sem permissão de acesso"
        );
        let sem_caminho = Erro::from(io::Error::from(io::ErrorKind::StorageFull));
        assert_eq!(
            sem_caminho.to_string(),
            "erro de leitura/escrita: não há espaço livre no disco"
        );
    }

    #[test]
    fn falhas_do_sqlite_em_portugues() {
        let falha = |codigo| {
            Erro::from(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(codigo),
                None,
            ))
            .to_string()
        };
        assert!(falha(rusqlite::ffi::SQLITE_BUSY).contains("em uso por outro processo"));
        let corrompido = falha(rusqlite::ffi::SQLITE_CORRUPT);
        assert!(corrompido.contains("danificado"), "{corrompido}");
        assert!(
            corrompido.contains("lampard backup restaurar"),
            "{corrompido}"
        );
    }
}
