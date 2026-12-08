//! Histórico de importações.

use rusqlite::{Connection, params};

use crate::erro::Resultado;
use crate::modelos::Importacao;

/// Registra uma importação e devolve seu id.
#[allow(clippy::too_many_arguments)]
pub fn registrar(
    conn: &Connection,
    arquivo: &str,
    formato: &str,
    total_linhas: usize,
    importadas: usize,
    duplicadas: usize,
    com_erro: usize,
) -> Resultado<i64> {
    conn.execute(
        "INSERT INTO importacoes (arquivo, formato, total_linhas, importadas, duplicadas, com_erro)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            arquivo,
            formato,
            total_linhas as i64,
            importadas as i64,
            duplicadas as i64,
            com_erro as i64
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Lista as importações, da mais recente para a mais antiga.
pub fn listar(conn: &Connection) -> Resultado<Vec<Importacao>> {
    let mut consulta = conn.prepare(
        "SELECT id, arquivo, formato, importada_em, total_linhas, importadas, duplicadas, com_erro
           FROM importacoes
          ORDER BY id DESC",
    )?;
    let linhas = consulta.query_map([], |l| {
        Ok(Importacao {
            id: l.get(0)?,
            arquivo: l.get(1)?,
            formato: l.get(2)?,
            importada_em: l.get(3)?,
            total_linhas: l.get(4)?,
            importadas: l.get(5)?,
            duplicadas: l.get(6)?,
            com_erro: l.get(7)?,
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}
