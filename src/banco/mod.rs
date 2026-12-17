//! Acesso ao banco SQLite local.
//!
//! Toda conexão aberta pelo Lampard passa por [`abrir`] (ou
//! [`abrir_em_memoria`], nos testes), que garante:
//!
//! - chaves estrangeiras **ativadas** (o SQLite vem com elas desligadas);
//! - modo WAL, mais resistente a corrupção em caso de queda;
//! - espera de até 5 s quando o banco estiver ocupado;
//! - `secure_delete`: dados apagados são sobrescritos com zeros, em vez de
//!   ficarem recuperáveis nas páginas livres do arquivo;
//! - esquema migrado para a versão atual;
//! - arquivo e pasta acessíveis somente pelo usuário (`0600` / `0700`).

mod backup;
pub mod categorias;
pub mod configuracoes;
pub mod importacoes;
mod migracoes;
pub mod regras;
pub mod transacoes;

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

pub use backup::{criar_backup, destino_backup, restaurar_backup, verificar_integridade};
pub use migracoes::{VERSAO_ATUAL, migrar, versao_esquema};

use crate::erro::{Erro, Resultado};
use crate::modelos::TipoTransacao;

impl ToSql for TipoTransacao {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.como_texto()))
    }
}

impl FromSql for TipoTransacao {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        match valor.as_str()? {
            "receita" => Ok(Self::Receita),
            "despesa" => Ok(Self::Despesa),
            outro => Err(FromSqlError::Other(
                format!("tipo de transação inválido no banco: {outro}").into(),
            )),
        }
    }
}

/// Variável de ambiente que define outro caminho para o banco.
pub const VARIAVEL_CAMINHO: &str = "LAMPARD_BANCO";

/// Caminho padrão do banco, em ordem de prioridade:
///
/// 1. `$LAMPARD_BANCO`
/// 2. `$XDG_DATA_HOME/lampard/lampard.db`
/// 3. `$HOME/.local/share/lampard/lampard.db`
pub fn caminho_padrao() -> Resultado<PathBuf> {
    let variavel = |nome: &str| std::env::var_os(nome).filter(|v| !v.is_empty());

    if let Some(caminho) = variavel(VARIAVEL_CAMINHO) {
        return Ok(PathBuf::from(caminho));
    }
    let pasta_dados = variavel("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| variavel("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .ok_or(Erro::SemPastaDeDados)?;
    Ok(pasta_dados.join("lampard").join("lampard.db"))
}

/// Abre (ou cria) o banco em `caminho`, configurado e migrado.
pub fn abrir(caminho: &Path) -> Resultado<Connection> {
    if let Some(pasta) = caminho.parent() {
        criar_pasta_privada(pasta)?;
    }
    criar_arquivo_privado(caminho)?;

    let mut conn = Connection::open(caminho)?;
    // O SQLite só lê o arquivo no primeiro comando: é aqui que um arquivo
    // que não é banco aparece. Nomeamos o arquivo e dizemos como resolver.
    let nao_e_banco = |e: Erro| match &e {
        Erro::Banco(b) if b.sqlite_error_code() == Some(rusqlite::ErrorCode::NotADatabase) => {
            Erro::BancoInvalido {
                caminho: caminho.to_path_buf(),
            }
        }
        _ => e,
    };
    configurar(&conn).map_err(nao_e_banco)?;
    migrar(&mut conn).map_err(nao_e_banco)?;
    Ok(conn)
}

/// Abre um banco temporário em memória, configurado e migrado. Usado em testes.
pub fn abrir_em_memoria() -> Resultado<Connection> {
    let mut conn = Connection::open_in_memory()?;
    configurar(&conn)?;
    migrar(&mut conn)?;
    Ok(conn)
}

/// Resumo do banco para exibição (`lampard banco info` e a TUI): versão do
/// esquema, quantidade de registros por tabela e configurações gravadas.
pub fn resumo(conn: &Connection) -> Resultado<Vec<(String, String)>> {
    let contar = |tabela: &str| -> Resultado<String> {
        let total: i64 =
            conn.query_row(&format!("SELECT COUNT(*) FROM {tabela}"), [], |l| l.get(0))?;
        Ok(total.to_string())
    };
    let mut pares = vec![
        (
            "Versão do esquema".to_string(),
            versao_esquema(conn)?.to_string(),
        ),
        ("Transações".into(), contar("transacoes")?),
        ("Categorias".into(), contar("categorias")?),
        ("Regras".into(), contar("regras_categorizacao")?),
        ("Importações".into(), contar("importacoes")?),
    ];
    for (chave, valor) in configuracoes::listar(conn)? {
        pares.push((format!("Config.: {chave}"), valor));
    }
    Ok(pares)
}

/// Número que muda quando **outra** conexão (inclusive de outro processo)
/// grava no banco; gravações feitas por `conn` não o alteram. Só faz sentido
/// comparar dois valores lidos da mesma conexão (`PRAGMA data_version`).
pub fn versao_dados(conn: &Connection) -> Resultado<i64> {
    Ok(conn.query_row("PRAGMA data_version", [], |l| l.get(0))?)
}

fn configurar(conn: &Connection) -> Resultado<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000; PRAGMA secure_delete = ON;",
    )?;
    // `journal_mode` devolve o modo resultante; em memória ele continua "memory".
    let _modo: String = conn.query_row("PRAGMA journal_mode = WAL", [], |l| l.get(0))?;
    Ok(())
}

/// Cria a pasta (e as intermediárias) com permissão `0700`, se não existir.
pub(crate) fn criar_pasta_privada(pasta: &Path) -> Resultado<()> {
    if pasta.as_os_str().is_empty() || pasta.exists() {
        return Ok(());
    }
    let mut construtor = std::fs::DirBuilder::new();
    construtor.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        construtor.mode(0o700);
    }
    construtor
        .create(pasta)
        .map_err(Erro::no_arquivo("criar a pasta", pasta))?;
    Ok(())
}

/// Garante que o arquivo exista com permissão `0600` antes de o SQLite abri-lo.
///
/// Criar o arquivo antes evita uma janela em que ele existiria com a
/// permissão padrão do sistema (geralmente legível por outros usuários). Os
/// arquivos auxiliares `-wal` e `-shm` herdam a permissão do banco.
pub(crate) fn criar_arquivo_privado(caminho: &Path) -> Resultado<()> {
    let mut opcoes = std::fs::OpenOptions::new();
    opcoes.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        opcoes.mode(0o600);
        opcoes
            .open(caminho)
            .map_err(Erro::no_arquivo("abrir", caminho))?;
        // Corrige também bancos antigos criados com permissão mais aberta.
        std::fs::set_permissions(caminho, std::fs::Permissions::from_mode(0o600))
            .map_err(Erro::no_arquivo("ajustar a permissão de", caminho))?;
    }
    #[cfg(not(unix))]
    opcoes
        .open(caminho)
        .map_err(Erro::no_arquivo("abrir", caminho))?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelos::TipoTransacao as Tipo;
    use crate::testes_util::PastaTemporaria;

    #[test]
    fn apaga_dados_de_forma_segura() {
        let conn = abrir_em_memoria().unwrap();
        let ativo: i64 = conn
            .query_row("PRAGMA secure_delete", [], |l| l.get(0))
            .unwrap();
        assert_eq!(ativo, 1);
    }

    #[test]
    fn versao_dados_muda_so_com_gravacao_de_outra_conexao() {
        let pasta = PastaTemporaria::nova();
        let caminho = pasta.caminho().join("lampard.db");
        let tui = abrir(&caminho).unwrap();
        let cli = abrir(&caminho).unwrap();
        let inicial = versao_dados(&tui).unwrap();

        categorias::criar(&tui, "Própria", Tipo::Despesa).unwrap();
        assert_eq!(versao_dados(&tui).unwrap(), inicial, "gravação própria");

        categorias::criar(&cli, "Externa", Tipo::Despesa).unwrap();
        assert_ne!(
            versao_dados(&tui).unwrap(),
            inicial,
            "gravação de outra conexão"
        );
    }

    #[test]
    fn banco_novo_e_migrado_para_versao_atual() {
        let conn = abrir_em_memoria().unwrap();
        assert_eq!(versao_esquema(&conn).unwrap(), VERSAO_ATUAL);
    }

    #[test]
    fn migrar_duas_vezes_nao_altera_nada() {
        let mut conn = abrir_em_memoria().unwrap();
        assert_eq!(migrar(&mut conn).unwrap(), VERSAO_ATUAL);
        assert_eq!(versao_esquema(&conn).unwrap(), VERSAO_ATUAL);
    }

    #[test]
    fn chaves_estrangeiras_estao_ativas() {
        let conn = abrir_em_memoria().unwrap();
        let ativas: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |l| l.get(0))
            .unwrap();
        assert_eq!(ativas, 1);
    }

    #[test]
    fn banco_mais_novo_que_o_app_e_recusado() {
        let mut conn = abrir_em_memoria().unwrap();
        conn.pragma_update(None, "user_version", VERSAO_ATUAL + 1)
            .unwrap();
        assert!(matches!(migrar(&mut conn), Err(Erro::EsquemaFuturo { .. })));
    }

    #[cfg(unix)]
    #[test]
    fn arquivo_e_pasta_sao_privados() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = PastaTemporaria::nova();
        let caminho = tmp.caminho().join("dados/lampard.db");
        let conn = abrir(&caminho).unwrap();
        conn.execute("INSERT INTO configuracoes VALUES ('a', 'b')", [])
            .unwrap();

        let modo = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(modo(&caminho), 0o600);
        assert_eq!(modo(caminho.parent().unwrap()), 0o700);
        let wal = caminho.with_extension("db-wal");
        assert!(wal.exists());
        assert_eq!(modo(&wal), 0o600, "o arquivo WAL contém dados reais");
    }

    #[test]
    fn backup_e_restauracao_preservam_os_dados() {
        let tmp = PastaTemporaria::nova();
        let mut conn = abrir(&tmp.caminho().join("lampard.db")).unwrap();
        conn.execute("INSERT INTO configuracoes VALUES ('moeda', 'BRL')", [])
            .unwrap();

        let destino = tmp.caminho().join("backups/copia.db");
        criar_backup(&conn, &destino).unwrap();
        assert!(
            criar_backup(&conn, &destino).is_err(),
            "não pode sobrescrever"
        );

        conn.execute("DELETE FROM configuracoes", []).unwrap();
        restaurar_backup(&mut conn, &destino).unwrap();

        let moeda: String = conn
            .query_row(
                "SELECT valor FROM configuracoes WHERE chave = 'moeda'",
                [],
                |l| l.get(0),
            )
            .unwrap();
        assert_eq!(moeda, "BRL");
        assert!(verificar_integridade(&conn).unwrap().is_empty());
    }

    #[test]
    fn restaurar_arquivo_que_nao_e_banco_falha_sem_estragar_o_atual() {
        let tmp = PastaTemporaria::nova();
        let mut conn = abrir(&tmp.caminho().join("lampard.db")).unwrap();
        conn.execute("INSERT INTO configuracoes VALUES ('a', 'b')", [])
            .unwrap();

        let falso = tmp.caminho().join("falso.db");
        std::fs::write(&falso, "isto não é um banco SQLite, apenas texto qualquer").unwrap();
        assert!(restaurar_backup(&mut conn, &falso).is_err());

        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM configuracoes", [], |l| l.get(0))
            .unwrap();
        assert_eq!(total, 1);
    }
}
