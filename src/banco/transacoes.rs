//! Operações sobre transações.

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};

use crate::erro::{Erro, Resultado};
use crate::modelos::dinheiro::{de_centavos, para_centavos};
use crate::modelos::{NovaTransacao, Periodo, TipoTransacao, Transacao};

/// Critérios para listar transações. Campos `None` não filtram.
#[derive(Debug, Clone, Default)]
pub struct Filtro {
    pub periodo: Option<Periodo>,
    pub tipo: Option<TipoTransacao>,
    pub categoria_id: Option<i64>,
    /// Trecho da descrição (sem diferenciar maiúsculas).
    pub busca: Option<String>,
    pub limite: Option<usize>,
}

const SELECT_TRANSACAO: &str = "
    SELECT t.id, t.data, t.descricao, t.valor_centavos, t.tipo, t.categoria_id,
           c.nome, t.conta, t.importacao_id, t.categorizacao_manual
      FROM transacoes t
      LEFT JOIN categorias c ON c.id = t.categoria_id";

fn ler_transacao(l: &Row<'_>) -> rusqlite::Result<Transacao> {
    Ok(Transacao {
        id: l.get(0)?,
        data: l.get(1)?,
        descricao: l.get(2)?,
        valor: de_centavos(l.get(3)?),
        tipo: l.get(4)?,
        categoria_id: l.get(5)?,
        categoria: l.get(6)?,
        conta: l.get(7)?,
        importacao_id: l.get(8)?,
        categorizacao_manual: l.get(9)?,
    })
}

/// Grava uma transação e devolve seu id.
pub fn inserir(
    conn: &Connection,
    nova: &NovaTransacao,
    importacao_id: Option<i64>,
) -> Resultado<i64> {
    if nova.descricao.trim().is_empty() {
        return Err(Erro::Validacao("a descrição não pode ser vazia".into()));
    }
    let centavos = para_centavos(nova.valor)?;
    if centavos <= 0 {
        return Err(Erro::Validacao(
            "o valor da transação precisa ser maior que zero".into(),
        ));
    }
    conn.execute(
        "INSERT INTO transacoes (data, descricao, valor_centavos, tipo, categoria_id,
                                 conta, importacao_id, categorizacao_manual, chave_duplicidade)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            nova.data,
            nova.descricao.trim(),
            centavos,
            nova.tipo,
            nova.categoria_id,
            nova.conta
                .as_deref()
                .map(str::trim)
                .filter(|c| !c.is_empty()),
            importacao_id,
            nova.categorizacao_manual,
            nova.chave_duplicidade(),
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Busca uma transação por id.
pub fn buscar(conn: &Connection, id: i64) -> Resultado<Transacao> {
    conn.query_row(
        &format!("{SELECT_TRANSACAO} WHERE t.id = ?1"),
        [id],
        ler_transacao,
    )
    .optional()?
    .ok_or_else(|| Erro::NaoEncontrado(format!("transação {id}")))
}

/// Lista transações conforme o filtro, das mais recentes para as mais antigas.
///
/// A consulta é montada dinamicamente, mas todos os valores vão como
/// parâmetros (`?N`), nunca concatenados no SQL.
pub fn listar(conn: &Connection, filtro: &Filtro) -> Resultado<Vec<Transacao>> {
    let mut condicoes: Vec<String> = Vec::new();
    let mut valores: Vec<Value> = Vec::new();
    let mut adicionar = |condicao: &str, valor: Value| {
        valores.push(valor);
        condicoes.push(condicao.replace('?', &format!("?{}", valores.len())));
    };

    if let Some(p) = filtro.periodo {
        adicionar("t.data >= ?", Value::Text(p.inicio.to_string()));
        adicionar("t.data <= ?", Value::Text(p.fim.to_string()));
    }
    if let Some(tipo) = filtro.tipo {
        adicionar("t.tipo = ?", Value::Text(tipo.como_texto().into()));
    }
    if let Some(categoria_id) = filtro.categoria_id {
        adicionar("t.categoria_id = ?", Value::Integer(categoria_id));
    }
    if let Some(busca) = filtro.busca.as_deref().filter(|b| !b.trim().is_empty()) {
        // `instr` evita que % e _ digitados pelo usuário virem curingas do LIKE.
        adicionar(
            "instr(lower(t.descricao), lower(?)) > 0",
            Value::Text(busca.trim().into()),
        );
    }

    let mut sql = SELECT_TRANSACAO.to_string();
    if !condicoes.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&condicoes.join(" AND "));
    }
    sql.push_str(" ORDER BY t.data DESC, t.id DESC");
    if let Some(limite) = filtro.limite {
        sql.push_str(&format!(" LIMIT {limite}"));
    }

    let mut consulta = conn.prepare(&sql)?;
    let linhas = consulta.query_map(params_from_iter(valores), ler_transacao)?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Define a categoria de uma transação.
///
/// `manual = true` marca a escolha como do usuário: a recategorização
/// automática deixa de alterar essa transação.
pub fn definir_categoria(
    conn: &Connection,
    id: i64,
    categoria_id: Option<i64>,
    manual: bool,
) -> Resultado<()> {
    let alteradas = conn.execute(
        "UPDATE transacoes SET categoria_id = ?1, categorizacao_manual = ?2 WHERE id = ?3",
        params![categoria_id, manual, id],
    )?;
    if alteradas == 0 {
        return Err(Erro::NaoEncontrado(format!("transação {id}")));
    }
    Ok(())
}

/// Quantas transações gravadas têm a mesma chave de duplicidade.
pub fn contar_por_chave(conn: &Connection, chave: &str) -> Resultado<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM transacoes WHERE chave_duplicidade = ?1",
        [chave],
        |l| l.get(0),
    )?)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::{abrir_em_memoria, categorias};
    use chrono::NaiveDate;
    use rust_decimal::Decimal;

    pub(crate) fn nova(
        data: (i32, u32, u32),
        descricao: &str,
        centavos: i64,
        tipo: TipoTransacao,
    ) -> NovaTransacao {
        NovaTransacao {
            data: NaiveDate::from_ymd_opt(data.0, data.1, data.2).unwrap(),
            descricao: descricao.into(),
            valor: Decimal::new(centavos, 2),
            tipo,
            categoria_id: None,
            conta: None,
            categorizacao_manual: false,
        }
    }

    #[test]
    fn insere_e_le_com_valor_exato() {
        let conn = abrir_em_memoria().unwrap();
        let id = inserir(
            &conn,
            &nova((2026, 12, 5), "Padaria", 1999, TipoTransacao::Despesa),
            None,
        )
        .unwrap();
        let t = buscar(&conn, id).unwrap();
        assert_eq!(t.valor, Decimal::new(1999, 2));
        assert_eq!(t.valor_com_sinal(), Decimal::new(-1999, 2));
        assert_eq!(t.data, NaiveDate::from_ymd_opt(2026, 12, 5).unwrap());
    }

    #[test]
    fn recusa_valor_zero_e_descricao_vazia() {
        let conn = abrir_em_memoria().unwrap();
        assert!(
            inserir(
                &conn,
                &nova((2026, 1, 1), "x", 0, TipoTransacao::Despesa),
                None
            )
            .is_err()
        );
        assert!(
            inserir(
                &conn,
                &nova((2026, 1, 1), " ", 100, TipoTransacao::Despesa),
                None
            )
            .is_err()
        );
    }

    #[test]
    fn coluna_strict_recusa_texto_em_valor() {
        let conn = abrir_em_memoria().unwrap();
        let r = conn.execute(
            "INSERT INTO transacoes (data, descricao, valor_centavos, tipo, chave_duplicidade)
             VALUES ('2026-01-01', 'x', 'mil reais', 'despesa', 'k')",
            [],
        );
        assert!(r.is_err());
    }

    #[test]
    fn filtra_por_periodo_tipo_e_busca() {
        let conn = abrir_em_memoria().unwrap();
        inserir(
            &conn,
            &nova((2026, 11, 30), "Mercado 100%", 5000, TipoTransacao::Despesa),
            None,
        )
        .unwrap();
        inserir(
            &conn,
            &nova((2026, 12, 1), "Mercado", 3000, TipoTransacao::Despesa),
            None,
        )
        .unwrap();
        inserir(
            &conn,
            &nova((2026, 12, 5), "Salário", 500_000, TipoTransacao::Receita),
            None,
        )
        .unwrap();

        let dezembro = Filtro {
            periodo: Some(Periodo::mes(2026, 12).unwrap()),
            ..Default::default()
        };
        let r = listar(&conn, &dezembro).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].descricao, "Salário", "mais recente primeiro");

        let despesas = Filtro {
            tipo: Some(TipoTransacao::Despesa),
            ..Default::default()
        };
        assert_eq!(listar(&conn, &despesas).unwrap().len(), 2);

        let busca = Filtro {
            busca: Some("100%".into()),
            ..Default::default()
        };
        assert_eq!(listar(&conn, &busca).unwrap().len(), 1, "% não é curinga");

        let limite = Filtro {
            limite: Some(1),
            ..Default::default()
        };
        assert_eq!(listar(&conn, &limite).unwrap().len(), 1);
    }

    #[test]
    fn categoria_com_transacao_nao_pode_ser_excluida_sem_mover() {
        let mut conn = abrir_em_memoria().unwrap();
        let lazer = categorias::buscar_por_nome(&conn, "Lazer", None).unwrap();
        let outros =
            categorias::buscar_por_nome(&conn, "Outros", Some(TipoTransacao::Despesa)).unwrap();
        let salario = categorias::buscar_por_nome(&conn, "Salário", None).unwrap();
        let mut t = nova((2026, 12, 1), "Cinema", 4000, TipoTransacao::Despesa);
        t.categoria_id = Some(lazer.id);
        let id = inserir(&conn, &t, None).unwrap();

        assert!(categorias::excluir(&mut conn, lazer.id, None).is_err());
        assert!(
            categorias::excluir(&mut conn, lazer.id, Some(salario.id)).is_err(),
            "tipo diferente"
        );

        // Mesmo forçando pelo SQL, a chave estrangeira impede.
        assert!(
            conn.execute("DELETE FROM categorias WHERE id = ?1", [lazer.id])
                .is_err()
        );

        let r = categorias::excluir(&mut conn, lazer.id, Some(outros.id)).unwrap();
        assert_eq!(r.transacoes_movidas, 1);
        assert_eq!(
            buscar(&conn, id).unwrap().categoria.as_deref(),
            Some("Outros")
        );
    }

    #[test]
    fn define_categoria_manual() {
        let conn = abrir_em_memoria().unwrap();
        let saude = categorias::buscar_por_nome(&conn, "Saúde", None).unwrap();
        let id = inserir(
            &conn,
            &nova((2026, 12, 1), "Farmácia", 2500, TipoTransacao::Despesa),
            None,
        )
        .unwrap();
        definir_categoria(&conn, id, Some(saude.id), true).unwrap();
        let t = buscar(&conn, id).unwrap();
        assert!(t.categorizacao_manual);
        assert_eq!(t.categoria.as_deref(), Some("Saúde"));
        assert!(definir_categoria(&conn, 999, None, true).is_err());
    }
}
