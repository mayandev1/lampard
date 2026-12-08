//! Operações sobre regras de categorização.

use rusqlite::{Connection, OptionalExtension, params};

use crate::banco::categorias;
use crate::erro::{Erro, Resultado};
use crate::modelos::Regra;

const SELECT_REGRA: &str = "
    SELECT r.id, r.categoria_id, c.nome, c.tipo, r.palavra_chave, r.prioridade, r.ativa
      FROM regras_categorizacao r
      JOIN categorias c ON c.id = r.categoria_id";

fn ler_regra(l: &rusqlite::Row<'_>) -> rusqlite::Result<Regra> {
    Ok(Regra {
        id: l.get(0)?,
        categoria_id: l.get(1)?,
        categoria: l.get(2)?,
        tipo: l.get(3)?,
        palavra_chave: l.get(4)?,
        prioridade: l.get(5)?,
        ativa: l.get(6)?,
    })
}

/// Lista as regras por categoria e palavra-chave.
pub fn listar(conn: &Connection) -> Resultado<Vec<Regra>> {
    let mut consulta = conn.prepare(&format!(
        "{SELECT_REGRA} ORDER BY c.tipo DESC, c.nome COLLATE NOCASE, r.prioridade DESC, r.palavra_chave"
    ))?;
    let linhas = consulta.query_map([], ler_regra)?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Busca uma regra por id.
pub fn buscar(conn: &Connection, id: i64) -> Resultado<Regra> {
    conn.query_row(&format!("{SELECT_REGRA} WHERE r.id = ?1"), [id], ler_regra)
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado(format!("regra {id}")))
}

/// Cria uma regra e devolve seu id.
pub fn criar(
    conn: &Connection,
    categoria_id: i64,
    palavra_chave: &str,
    prioridade: i64,
) -> Resultado<i64> {
    categorias::buscar(conn, categoria_id)?;
    let palavra = validar_palavra(palavra_chave)?;
    conn.execute(
        "INSERT INTO regras_categorizacao (categoria_id, palavra_chave, prioridade)
         VALUES (?1, ?2, ?3)",
        params![categoria_id, palavra, prioridade],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Alterações possíveis numa regra; campos `None` ficam como estão.
#[derive(Debug, Clone, Default)]
pub struct Alteracao {
    pub categoria_id: Option<i64>,
    pub palavra_chave: Option<String>,
    pub prioridade: Option<i64>,
    pub ativa: Option<bool>,
}

/// Edita uma regra.
pub fn editar(conn: &Connection, id: i64, alteracao: &Alteracao) -> Resultado<()> {
    let atual = buscar(conn, id)?;
    let categoria_id = alteracao.categoria_id.unwrap_or(atual.categoria_id);
    categorias::buscar(conn, categoria_id)?;
    let palavra = match &alteracao.palavra_chave {
        Some(p) => validar_palavra(p)?.to_string(),
        None => atual.palavra_chave,
    };
    conn.execute(
        "UPDATE regras_categorizacao
            SET categoria_id = ?1, palavra_chave = ?2, prioridade = ?3, ativa = ?4
          WHERE id = ?5",
        params![
            categoria_id,
            palavra,
            alteracao.prioridade.unwrap_or(atual.prioridade),
            alteracao.ativa.unwrap_or(atual.ativa),
            id
        ],
    )?;
    Ok(())
}

/// Exclui uma regra.
pub fn excluir(conn: &Connection, id: i64) -> Resultado<()> {
    if conn.execute("DELETE FROM regras_categorizacao WHERE id = ?1", [id])? == 0 {
        return Err(Erro::NaoEncontrado(format!("regra {id}")));
    }
    Ok(())
}

fn validar_palavra(palavra: &str) -> Resultado<&str> {
    let palavra = palavra.trim();
    if palavra.is_empty() {
        return Err(Erro::Validacao("a palavra-chave não pode ser vazia".into()));
    }
    Ok(palavra)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::abrir_em_memoria;
    use crate::modelos::TipoTransacao;

    #[test]
    fn regras_padrao_foram_criadas() {
        let conn = abrir_em_memoria().unwrap();
        let regras = listar(&conn).unwrap();
        assert!(regras.len() > 50);
        assert!(
            regras
                .iter()
                .any(|r| r.palavra_chave == "padaria" && r.categoria == "Alimentação")
        );
    }

    #[test]
    fn cria_edita_e_exclui() {
        let conn = abrir_em_memoria().unwrap();
        let lazer = categorias::buscar_por_nome(&conn, "Lazer", None).unwrap();
        let compras = categorias::buscar_por_nome(&conn, "Compras", None).unwrap();
        let id = criar(&conn, lazer.id, " Parque ", 5).unwrap();
        let r = buscar(&conn, id).unwrap();
        assert_eq!(
            (r.palavra_chave.as_str(), r.prioridade, r.tipo),
            ("Parque", 5, TipoTransacao::Despesa)
        );

        editar(
            &conn,
            id,
            &Alteracao {
                categoria_id: Some(compras.id),
                ativa: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        let r = buscar(&conn, id).unwrap();
        assert_eq!(r.categoria, "Compras");
        assert!(!r.ativa);

        assert!(criar(&conn, lazer.id, "  ", 0).is_err());
        assert!(criar(&conn, 9999, "x", 0).is_err());
        excluir(&conn, id).unwrap();
        assert!(excluir(&conn, id).is_err());
    }
}
