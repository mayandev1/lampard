//! Categorização automática por regras de palavra-chave.
//!
//! Para cada transação, procura as regras ativas do mesmo tipo (receita ou
//! despesa) cuja palavra-chave aparece na descrição como palavra inteira.
//! Se várias casarem, vence:
//!
//! 1. a de maior prioridade;
//! 2. em empate, a palavra-chave mais longa (mais específica);
//! 3. em empate, a regra mais antiga.
//!
//! Sem nenhuma regra, a transação vai para "Outros" do seu tipo.
//! Nenhum serviço externo ou inteligência artificial é usado.

use std::cmp::Reverse;

use rusqlite::{Connection, params};

use crate::banco::{categorias, regras};
use crate::erro::Resultado;
use crate::modelos::{Categoria, TipoTransacao};
use crate::texto::{contem_palavra, normalizar};

struct RegraPreparada {
    id: i64,
    palavra: String,
    prioridade: i64,
    categoria: Categoria,
}

/// Regras carregadas do banco, prontas para aplicar.
pub struct Categorizador {
    regras: Vec<RegraPreparada>,
    outros_receita: Option<Categoria>,
    outros_despesa: Option<Categoria>,
}

/// Resultado de uma recategorização em lote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoRecategorizacao {
    pub analisadas: usize,
    pub alteradas: usize,
}

impl Categorizador {
    /// Carrega as regras ativas do banco.
    pub fn carregar(conn: &Connection) -> Resultado<Self> {
        let mut preparadas: Vec<RegraPreparada> = regras::listar(conn)?
            .into_iter()
            .filter(|r| r.ativa)
            .map(|r| RegraPreparada {
                id: r.id,
                palavra: normalizar(&r.palavra_chave),
                prioridade: r.prioridade,
                categoria: Categoria {
                    id: r.categoria_id,
                    nome: r.categoria,
                    tipo: r.tipo,
                },
            })
            .collect();
        // Ordena uma vez; `sugerir` fica com a primeira que casar.
        preparadas.sort_by_key(|r| (Reverse(r.prioridade), Reverse(r.palavra.len()), r.id));

        let outros = |tipo| categorias::buscar_por_nome(conn, "Outros", Some(tipo)).ok();
        Ok(Self {
            regras: preparadas,
            outros_receita: outros(TipoTransacao::Receita),
            outros_despesa: outros(TipoTransacao::Despesa),
        })
    }

    /// Sugere a categoria para uma descrição.
    pub fn sugerir(&self, descricao: &str, tipo: TipoTransacao) -> Option<&Categoria> {
        let descricao = normalizar(descricao);
        self.regras
            .iter()
            .find(|r| r.categoria.tipo == tipo && contem_palavra(&descricao, &r.palavra))
            .map(|r| &r.categoria)
            .or(match tipo {
                TipoTransacao::Receita => self.outros_receita.as_ref(),
                TipoTransacao::Despesa => self.outros_despesa.as_ref(),
            })
    }
}

/// Reaplica as regras às transações já gravadas.
///
/// Transações categorizadas manualmente são preservadas, a menos que
/// `incluir_manuais` seja verdadeiro (nesse caso voltam a ser automáticas).
pub fn recategorizar(
    conn: &mut Connection,
    incluir_manuais: bool,
) -> Resultado<ResultadoRecategorizacao> {
    let categorizador = Categorizador::carregar(conn)?;
    let tx = conn.transaction()?;
    let pendentes: Vec<(i64, String, TipoTransacao, Option<i64>, bool)> = {
        let mut consulta = tx.prepare(
            "SELECT id, descricao, tipo, categoria_id, categorizacao_manual FROM transacoes",
        )?;
        let linhas = consulta.query_map([], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?))
        })?;
        linhas.collect::<Result<_, _>>()?
    };

    let mut resultado = ResultadoRecategorizacao {
        analisadas: 0,
        alteradas: 0,
    };
    for (id, descricao, tipo, atual, manual) in pendentes {
        if manual && !incluir_manuais {
            continue;
        }
        resultado.analisadas += 1;
        let nova = categorizador.sugerir(&descricao, tipo).map(|c| c.id);
        if nova != atual || manual {
            tx.execute(
                "UPDATE transacoes SET categoria_id = ?1, categorizacao_manual = 0 WHERE id = ?2",
                params![nova, id],
            )?;
            if nova != atual {
                resultado.alteradas += 1;
            }
        }
    }
    tx.commit()?;
    Ok(resultado)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::{abrir_em_memoria, transacoes};
    use crate::modelos::NovaTransacao;
    use chrono::NaiveDate;
    use rust_decimal::Decimal;

    fn nome(c: &Categorizador, descricao: &str, tipo: TipoTransacao) -> String {
        c.sugerir(descricao, tipo)
            .map(|c| c.nome.clone())
            .unwrap_or_default()
    }

    #[test]
    fn aplica_regras_padrao() {
        let conn = abrir_em_memoria().unwrap();
        let c = Categorizador::carregar(&conn).unwrap();
        let d = TipoTransacao::Despesa;
        assert_eq!(nome(&c, "PADARIA PÃO QUENTE LTDA", d), "Alimentação");
        assert_eq!(nome(&c, "Uber *Trip 1234", d), "Transporte");
        assert_eq!(nome(&c, "Farmacia Sao Joao", d), "Saúde");
        assert_eq!(
            nome(&c, "Compra MERCADO LIVRE", d),
            "Compras",
            "mais específica vence"
        );
        assert_eq!(nome(&c, "Supermercado Bom Preço", d), "Alimentação");
        assert_eq!(nome(&c, "Pagamento IPVA 2026", d), "Impostos");
        assert_eq!(
            nome(&c, "Gastos diversos", d),
            "Outros",
            "gas não casa com gastos"
        );
        assert_eq!(
            nome(&c, "Salário Empresa Exemplo", TipoTransacao::Receita),
            "Salário"
        );
        assert_eq!(
            nome(&c, "Rendimento CDB", TipoTransacao::Receita),
            "Investimentos"
        );
    }

    #[test]
    fn tipo_da_transacao_e_respeitado() {
        let conn = abrir_em_memoria().unwrap();
        let c = Categorizador::carregar(&conn).unwrap();
        // "venda" é regra de receita; numa despesa não deve casar.
        assert_eq!(nome(&c, "Taxa de venda", TipoTransacao::Despesa), "Outros");
        assert_eq!(
            nome(&c, "Venda de bicicleta", TipoTransacao::Receita),
            "Vendas"
        );
    }

    #[test]
    fn prioridade_vence_tamanho_e_regras_inativas_sao_ignoradas() {
        let conn = abrir_em_memoria().unwrap();
        let lazer = categorias::buscar_por_nome(&conn, "Lazer", None).unwrap();
        let id = regras::criar(&conn, lazer.id, "padaria", 10).unwrap();
        let c = Categorizador::carregar(&conn).unwrap();
        assert_eq!(nome(&c, "Padaria", TipoTransacao::Despesa), "Lazer");

        regras::editar(
            &conn,
            id,
            &regras::Alteracao {
                ativa: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        let c = Categorizador::carregar(&conn).unwrap();
        assert_eq!(nome(&c, "Padaria", TipoTransacao::Despesa), "Alimentação");
    }

    #[test]
    fn recategorizar_preserva_escolhas_manuais() {
        let mut conn = abrir_em_memoria().unwrap();
        let lazer = categorias::buscar_por_nome(&conn, "Lazer", None).unwrap();
        let nova = |descricao: &str| NovaTransacao {
            data: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            descricao: descricao.into(),
            valor: Decimal::new(1000, 2),
            tipo: TipoTransacao::Despesa,
            categoria_id: None,
            conta: None,
            categorizacao_manual: false,
        };
        let auto = transacoes::inserir(&conn, &nova("Padaria"), None).unwrap();
        let manual = transacoes::inserir(&conn, &nova("Farmácia"), None).unwrap();
        transacoes::definir_categoria(&conn, manual, Some(lazer.id), true).unwrap();

        let r = recategorizar(&mut conn, false).unwrap();
        assert_eq!(
            r,
            ResultadoRecategorizacao {
                analisadas: 1,
                alteradas: 1
            }
        );
        assert_eq!(
            transacoes::buscar(&conn, auto)
                .unwrap()
                .categoria
                .as_deref(),
            Some("Alimentação")
        );
        assert_eq!(
            transacoes::buscar(&conn, manual)
                .unwrap()
                .categoria
                .as_deref(),
            Some("Lazer")
        );

        let r = recategorizar(&mut conn, true).unwrap();
        assert_eq!(r.alteradas, 1);
        let t = transacoes::buscar(&conn, manual).unwrap();
        assert_eq!(t.categoria.as_deref(), Some("Saúde"));
        assert!(!t.categorizacao_manual);
    }
}
