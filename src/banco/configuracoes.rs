//! Configurações da aplicação (pares chave/valor).

use rusqlite::{Connection, OptionalExtension, params};

use crate::erro::Resultado;

/// Lê uma configuração.
pub fn obter(conn: &Connection, chave: &str) -> Resultado<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT valor FROM configuracoes WHERE chave = ?1",
            [chave],
            |l| l.get(0),
        )
        .optional()?)
}

/// Grava (ou substitui) uma configuração.
pub fn definir(conn: &Connection, chave: &str, valor: &str) -> Resultado<()> {
    conn.execute(
        "INSERT INTO configuracoes (chave, valor) VALUES (?1, ?2)
         ON CONFLICT (chave) DO UPDATE SET valor = excluded.valor",
        params![chave, valor],
    )?;
    Ok(())
}

/// Lista todas as configurações em ordem alfabética.
pub fn listar(conn: &Connection) -> Resultado<Vec<(String, String)>> {
    let mut consulta = conn.prepare("SELECT chave, valor FROM configuracoes ORDER BY chave")?;
    let linhas = consulta.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::abrir_em_memoria;

    #[test]
    fn grava_substitui_e_le() {
        let conn = abrir_em_memoria().unwrap();
        assert_eq!(obter(&conn, "tema").unwrap(), None);
        definir(&conn, "tema", "escuro").unwrap();
        definir(&conn, "tema", "claro").unwrap();
        assert_eq!(obter(&conn, "tema").unwrap().as_deref(), Some("claro"));
        assert_eq!(listar(&conn).unwrap().len(), 1);
    }
}
