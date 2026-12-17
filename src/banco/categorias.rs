//! Operações sobre categorias.

use rusqlite::{Connection, ErrorCode, OptionalExtension, params};

use crate::erro::{Erro, Resultado};
use crate::modelos::{Categoria, TipoTransacao};
use crate::texto::normalizar;

/// Categoria acompanhada de quantas transações e regras a utilizam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaComUso {
    pub categoria: Categoria,
    pub transacoes: i64,
    pub regras: i64,
}

/// O que aconteceu ao excluir uma categoria.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResultadoExclusao {
    pub transacoes_movidas: usize,
    pub regras_movidas: usize,
    pub regras_removidas: usize,
}

/// Lista as categorias, receitas primeiro, em ordem alfabética.
pub fn listar(conn: &Connection) -> Resultado<Vec<CategoriaComUso>> {
    let mut consulta = conn.prepare(
        "SELECT c.id, c.nome, c.tipo,
                (SELECT COUNT(*) FROM transacoes t WHERE t.categoria_id = c.id),
                (SELECT COUNT(*) FROM regras_categorizacao r WHERE r.categoria_id = c.id)
           FROM categorias c
          ORDER BY c.tipo DESC, c.nome COLLATE NOCASE",
    )?;
    let linhas = consulta.query_map([], |l| {
        Ok(CategoriaComUso {
            categoria: Categoria {
                id: l.get(0)?,
                nome: l.get(1)?,
                tipo: l.get(2)?,
            },
            transacoes: l.get(3)?,
            regras: l.get(4)?,
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Busca por id.
pub fn buscar(conn: &Connection, id: i64) -> Resultado<Categoria> {
    conn.query_row(
        "SELECT id, nome, tipo FROM categorias WHERE id = ?1",
        [id],
        |l| {
            Ok(Categoria {
                id: l.get(0)?,
                nome: l.get(1)?,
                tipo: l.get(2)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| Erro::NaoEncontrado(format!("categoria {id}")))
}

/// Busca por nome, ignorando acentos e maiúsculas ("saude" encontra "Saúde").
///
/// Como "Outros" existe para receitas e despesas, informe `tipo` quando o
/// nome puder ser ambíguo; sem ele, um nome ambíguo gera erro explicativo.
pub fn buscar_por_nome(
    conn: &Connection,
    nome: &str,
    tipo: Option<TipoTransacao>,
) -> Resultado<Categoria> {
    let procurado = normalizar(nome);
    let encontradas: Vec<Categoria> = listar(conn)?
        .into_iter()
        .map(|c| c.categoria)
        .filter(|c| normalizar(&c.nome) == procurado)
        .filter(|c| tipo.is_none_or(|t| c.tipo == t))
        .collect();

    match encontradas.as_slice() {
        [] => Err(Erro::NaoEncontrado(format!("categoria \"{nome}\""))),
        [unica] => Ok(unica.clone()),
        _ => Err(Erro::Validacao(format!(
            "existe mais de uma categoria \"{nome}\"; informe o tipo (receita ou despesa)"
        ))),
    }
}

/// Cria uma categoria e devolve seu id.
pub fn criar(conn: &Connection, nome: &str, tipo: TipoTransacao) -> Resultado<i64> {
    let nome = validar_nome(nome)?;
    if buscar_por_nome(conn, nome, Some(tipo)).is_ok() {
        return Err(ja_existe(nome, tipo));
    }
    conn.execute(
        "INSERT INTO categorias (nome, tipo) VALUES (?1, ?2)",
        params![nome, tipo],
    )
    .map_err(|e| traduzir_unicidade(e, nome, tipo))?;
    Ok(conn.last_insert_rowid())
}

/// Renomeia uma categoria.
pub fn renomear(conn: &Connection, id: i64, novo_nome: &str) -> Resultado<()> {
    let atual = buscar(conn, id)?;
    let novo_nome = validar_nome(novo_nome)?;
    if let Ok(outra) = buscar_por_nome(conn, novo_nome, Some(atual.tipo))
        && outra.id != id
    {
        return Err(ja_existe(novo_nome, atual.tipo));
    }
    conn.execute(
        "UPDATE categorias SET nome = ?1 WHERE id = ?2",
        params![novo_nome, id],
    )
    .map_err(|e| traduzir_unicidade(e, novo_nome, atual.tipo))?;
    Ok(())
}

/// Exclui uma categoria, respeitando os vínculos:
///
/// - com `mover_para`, transações e regras são movidas para a outra categoria
///   (que precisa ser do mesmo tipo) antes da exclusão;
/// - sem `mover_para`, a exclusão é recusada se houver transações; regras
///   vinculadas são removidas junto.
///
/// Tudo acontece numa única transação SQL.
pub fn excluir(
    conn: &mut Connection,
    id: i64,
    mover_para: Option<i64>,
) -> Resultado<ResultadoExclusao> {
    let categoria = buscar(conn, id)?;
    let tx = conn.transaction()?;
    let mut resultado = ResultadoExclusao::default();

    if let Some(destino_id) = mover_para {
        let destino = buscar(&tx, destino_id)?;
        if destino.id == categoria.id {
            return Err(Erro::Validacao(
                "a categoria de destino precisa ser diferente da excluída".into(),
            ));
        }
        if destino.tipo != categoria.tipo {
            return Err(Erro::Validacao(format!(
                "não é possível mover {}s para a categoria \"{}\", que é de {}",
                categoria.tipo, destino.nome, destino.tipo
            )));
        }
        resultado.transacoes_movidas = tx.execute(
            "UPDATE transacoes SET categoria_id = ?1 WHERE categoria_id = ?2",
            params![destino_id, id],
        )?;
        resultado.regras_movidas = tx.execute(
            "UPDATE regras_categorizacao SET categoria_id = ?1 WHERE categoria_id = ?2",
            params![destino_id, id],
        )?;
    } else {
        let vinculadas: i64 = tx.query_row(
            "SELECT COUNT(*) FROM transacoes WHERE categoria_id = ?1",
            [id],
            |l| l.get(0),
        )?;
        if vinculadas > 0 {
            return Err(Erro::Validacao(format!(
                "a categoria \"{}\" possui {vinculadas} transação(ões); \
                 mova-as para outra categoria antes de excluir",
                categoria.nome
            )));
        }
        resultado.regras_removidas = tx.query_row(
            "SELECT COUNT(*) FROM regras_categorizacao WHERE categoria_id = ?1",
            [id],
            |l| l.get::<_, i64>(0),
        )? as usize;
    }

    tx.execute("DELETE FROM categorias WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(resultado)
}

fn validar_nome(nome: &str) -> Resultado<&str> {
    let nome = nome.trim();
    if nome.is_empty() {
        return Err(Erro::Validacao(
            "o nome da categoria não pode ser vazio".into(),
        ));
    }
    if nome.chars().count() > 60 {
        return Err(Erro::Validacao(
            "o nome da categoria pode ter no máximo 60 caracteres".into(),
        ));
    }
    Ok(nome)
}

fn ja_existe(nome: &str, tipo: TipoTransacao) -> Erro {
    Erro::Validacao(format!(
        "já existe uma categoria de {tipo} chamada \"{nome}\""
    ))
}

fn traduzir_unicidade(erro: rusqlite::Error, nome: &str, tipo: TipoTransacao) -> Erro {
    match erro.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => ja_existe(nome, tipo),
        _ => erro.into(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::abrir_em_memoria;

    #[test]
    fn exclusao_nao_move_para_a_propria_categoria() {
        let mut conn = abrir_em_memoria().unwrap();
        let id = criar(&conn, "Pets", TipoTransacao::Despesa).unwrap();
        let erro = excluir(&mut conn, id, Some(id)).unwrap_err().to_string();
        assert!(erro.contains("precisa ser diferente"), "{erro}");
        assert!(buscar(&conn, id).is_ok(), "nada foi excluído");
    }

    #[test]
    fn nome_tem_limite_de_60_caracteres() {
        let conn = abrir_em_memoria().unwrap();
        let limite = "ç".repeat(60);
        assert!(
            criar(&conn, &limite, TipoTransacao::Despesa).is_ok(),
            "60 cabem"
        );
        let erro = criar(&conn, &"ç".repeat(61), TipoTransacao::Despesa)
            .unwrap_err()
            .to_string();
        assert!(erro.contains("no máximo 60"), "{erro}");
    }

    #[test]
    fn categorias_padrao_existem() {
        let conn = abrir_em_memoria().unwrap();
        let todas = listar(&conn).unwrap();
        assert_eq!(todas.len(), 15);
        let saude = buscar_por_nome(&conn, "SAUDE", None).unwrap();
        assert_eq!(saude.nome, "Saúde");
    }

    #[test]
    fn outros_e_ambiguo_sem_tipo() {
        let conn = abrir_em_memoria().unwrap();
        assert!(buscar_por_nome(&conn, "Outros", None).is_err());
        let outros = buscar_por_nome(&conn, "Outros", Some(TipoTransacao::Receita)).unwrap();
        assert_eq!(outros.tipo, TipoTransacao::Receita);
    }

    #[test]
    fn cria_renomeia_e_impede_duplicadas() {
        let conn = abrir_em_memoria().unwrap();
        let id = criar(&conn, "  Pets ", TipoTransacao::Despesa).unwrap();
        assert_eq!(buscar(&conn, id).unwrap().nome, "Pets");
        assert!(criar(&conn, "pets", TipoTransacao::Despesa).is_err());
        assert!(criar(&conn, "Pets", TipoTransacao::Receita).is_ok());
        assert!(criar(&conn, "   ", TipoTransacao::Despesa).is_err());

        renomear(&conn, id, "Animais").unwrap();
        assert_eq!(buscar(&conn, id).unwrap().nome, "Animais");
        assert!(renomear(&conn, id, "Lazer").is_err());
    }
}
