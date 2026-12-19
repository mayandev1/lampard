//! Cálculos financeiros sobre listas de transações.
//!
//! Funções puras: recebem transações já carregadas e devolvem números. Não
//! acessam banco nem disco, o que as torna simples de testar. Todo cálculo
//! usa [`Decimal`]; nenhum valor passa por ponto flutuante.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::Serialize;

use crate::modelos::dinheiro::arredondar;
use crate::modelos::{Periodo, TipoTransacao, Transacao};

/// Totais, médias e destaques de um conjunto de transações.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resumo {
    pub total_receitas: Decimal,
    pub total_despesas: Decimal,
    /// Receitas menos despesas.
    pub saldo: Decimal,
    pub quantidade_receitas: usize,
    pub quantidade_despesas: usize,
    /// Média por transação.
    pub media_receitas: Decimal,
    pub media_despesas: Decimal,
    /// Quantidade de meses considerada nas médias mensais.
    pub meses: u32,
    pub media_mensal_receitas: Decimal,
    pub media_mensal_despesas: Decimal,
    pub maiores_receitas: Vec<Transacao>,
    pub maiores_despesas: Vec<Transacao>,
}

/// Total de uma categoria.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TotalCategoria {
    pub categoria: String,
    pub tipo: TipoTransacao,
    pub total: Decimal,
    pub quantidade: usize,
    /// Participação no total do tipo (receitas ou despesas), em %.
    pub percentual: Decimal,
}

/// Movimento de um mês.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mes {
    pub ano: i32,
    pub mes: u32,
    pub receitas: Decimal,
    pub despesas: Decimal,
    pub saldo: Decimal,
    /// Soma dos saldos desde o primeiro mês da série.
    pub saldo_acumulado: Decimal,
}

/// Diferença entre dois valores.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Variacao {
    pub anterior: Decimal,
    pub atual: Decimal,
    pub absoluta: Decimal,
    /// `None` quando o valor anterior é zero (variação indefinida).
    pub percentual: Option<Decimal>,
}

impl Variacao {
    pub fn entre(anterior: Decimal, atual: Decimal) -> Self {
        let percentual = (!anterior.is_zero())
            .then(|| arredondar((atual - anterior) / anterior.abs() * Decimal::ONE_HUNDRED));
        Self {
            anterior,
            atual,
            absoluta: atual - anterior,
            percentual,
        }
    }
}

/// Variação de uma categoria entre dois períodos.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VariacaoCategoria {
    pub categoria: String,
    pub tipo: TipoTransacao,
    pub variacao: Variacao,
}

/// Comparação entre dois períodos.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Comparacao {
    pub periodo_anterior: Periodo,
    pub periodo_atual: Periodo,
    pub receitas: Variacao,
    pub despesas: Variacao,
    pub saldo: Variacao,
    pub categorias: Vec<VariacaoCategoria>,
}

const SEM_CATEGORIA: &str = "Sem categoria";

/// Calcula o resumo. As médias mensais contam do mês da transação mais antiga
/// ao da mais recente, limitados ao `periodo`.
pub fn resumir(transacoes: &[Transacao], periodo: Option<Periodo>, destaques: usize) -> Resumo {
    let (receitas, despesas): (Vec<&Transacao>, Vec<&Transacao>) = transacoes
        .iter()
        .partition(|t| t.tipo == TipoTransacao::Receita);
    let soma = |lista: &[&Transacao]| lista.iter().map(|t| t.valor).sum::<Decimal>();
    let media = |total: Decimal, n: usize| {
        if n == 0 {
            Decimal::ZERO
        } else {
            arredondar(total / Decimal::from(n))
        }
    };
    let maiores = |lista: &[&Transacao]| {
        let mut ordenadas: Vec<Transacao> = lista.iter().map(|&t| t.clone()).collect();
        ordenadas.sort_by(|a, b| b.valor.cmp(&a.valor).then(a.data.cmp(&b.data)));
        ordenadas.truncate(destaques);
        ordenadas
    };

    let total_receitas = soma(&receitas);
    let total_despesas = soma(&despesas);
    let meses = contar_meses(transacoes, periodo);
    Resumo {
        total_receitas,
        total_despesas,
        saldo: total_receitas - total_despesas,
        quantidade_receitas: receitas.len(),
        quantidade_despesas: despesas.len(),
        media_receitas: media(total_receitas, receitas.len()),
        media_despesas: media(total_despesas, despesas.len()),
        meses,
        media_mensal_receitas: media(total_receitas, meses as usize),
        media_mensal_despesas: media(total_despesas, meses as usize),
        maiores_receitas: maiores(&receitas),
        maiores_despesas: maiores(&despesas),
    }
}

/// Totais por categoria, receitas primeiro e, dentro de cada tipo, do maior
/// para o menor total.
pub fn por_categoria(transacoes: &[Transacao]) -> Vec<TotalCategoria> {
    let mut grupos: BTreeMap<(TipoTransacao, String), (Decimal, usize)> = BTreeMap::new();
    let mut por_tipo: BTreeMap<TipoTransacao, Decimal> = BTreeMap::new();
    for t in transacoes {
        let nome = t.categoria.clone().unwrap_or_else(|| SEM_CATEGORIA.into());
        let grupo = grupos.entry((t.tipo, nome)).or_default();
        grupo.0 += t.valor;
        grupo.1 += 1;
        *por_tipo.entry(t.tipo).or_default() += t.valor;
    }

    let mut totais: Vec<TotalCategoria> = grupos
        .into_iter()
        .map(|((tipo, categoria), (total, quantidade))| {
            let do_tipo = por_tipo[&tipo];
            TotalCategoria {
                percentual: if do_tipo.is_zero() {
                    Decimal::ZERO
                } else {
                    arredondar(total / do_tipo * Decimal::ONE_HUNDRED)
                },
                categoria,
                tipo,
                total,
                quantidade,
            }
        })
        .collect();
    totais.sort_by(|a, b| a.tipo.cmp(&b.tipo).then(b.total.cmp(&a.total)));
    totais
}

/// Evolução mês a mês, do primeiro ao último mês com dados dentro do
/// `periodo`. Meses sem movimento no meio aparecem com zero, para que a série
/// não tenha buracos.
pub fn evolucao_mensal(transacoes: &[Transacao], periodo: Option<Periodo>) -> Vec<Mes> {
    let Some((inicio, fim)) = limites(transacoes, periodo) else {
        return Vec::new();
    };
    let mut movimentos: BTreeMap<(i32, u32), (Decimal, Decimal)> = BTreeMap::new();
    for t in transacoes {
        let mov = movimentos
            .entry((t.data.year(), t.data.month()))
            .or_default();
        match t.tipo {
            TipoTransacao::Receita => mov.0 += t.valor,
            TipoTransacao::Despesa => mov.1 += t.valor,
        }
    }

    let mut meses = Vec::new();
    let mut acumulado = Decimal::ZERO;
    let (mut ano, mut mes) = (inicio.year(), inicio.month());
    while (ano, mes) <= (fim.year(), fim.month()) {
        let (receitas, despesas) = movimentos.get(&(ano, mes)).copied().unwrap_or_default();
        let saldo = receitas - despesas;
        acumulado += saldo;
        meses.push(Mes {
            ano,
            mes,
            receitas,
            despesas,
            saldo,
            saldo_acumulado: acumulado,
        });
        (ano, mes) = if mes == 12 {
            (ano + 1, 1)
        } else {
            (ano, mes + 1)
        };
    }
    meses
}

/// Compara dois períodos: totais, saldo e cada categoria.
pub fn comparar(
    anteriores: &[Transacao],
    periodo_anterior: Periodo,
    atuais: &[Transacao],
    periodo_atual: Periodo,
) -> Comparacao {
    let a = resumir(anteriores, Some(periodo_anterior), 0);
    let b = resumir(atuais, Some(periodo_atual), 0);

    let mut categorias: BTreeMap<(TipoTransacao, String), (Decimal, Decimal)> = BTreeMap::new();
    for c in por_categoria(anteriores) {
        categorias.entry((c.tipo, c.categoria)).or_default().0 = c.total;
    }
    for c in por_categoria(atuais) {
        categorias.entry((c.tipo, c.categoria)).or_default().1 = c.total;
    }
    let mut categorias: Vec<VariacaoCategoria> = categorias
        .into_iter()
        .map(|((tipo, categoria), (antes, depois))| VariacaoCategoria {
            categoria,
            tipo,
            variacao: Variacao::entre(antes, depois),
        })
        .collect();
    // Maiores mudanças primeiro.
    categorias.sort_by(|x, y| {
        x.tipo
            .cmp(&y.tipo)
            .then(y.variacao.absoluta.abs().cmp(&x.variacao.absoluta.abs()))
    });

    Comparacao {
        periodo_anterior,
        periodo_atual,
        receitas: Variacao::entre(a.total_receitas, b.total_receitas),
        despesas: Variacao::entre(a.total_despesas, b.total_despesas),
        saldo: Variacao::entre(a.saldo, b.saldo),
        categorias,
    }
}

/// Intervalo coberto pelas médias e pela evolução: do mês da transação mais
/// antiga ao da mais recente, dentro do `periodo`. Meses antes do primeiro
/// dado ou depois do último (ainda não importados) não contam como zero.
/// Sem transações, vale o período pedido.
fn limites(transacoes: &[Transacao], periodo: Option<Periodo>) -> Option<(NaiveDate, NaiveDate)> {
    let datas = transacoes.iter().map(|t| t.data);
    let dados = datas.clone().min().zip(datas.max());
    match (periodo, dados) {
        (Some(p), Some((inicio, fim))) => Some((inicio.max(p.inicio), fim.min(p.fim))),
        (Some(p), None) => Some((p.inicio, p.fim)),
        (None, dados) => dados,
    }
}

fn contar_meses(transacoes: &[Transacao], periodo: Option<Periodo>) -> u32 {
    limites(transacoes, periodo).map_or(0, |(inicio, fim)| {
        let meses =
            (fim.year() - inicio.year()) * 12 + fim.month() as i32 - inicio.month() as i32 + 1;
        meses.max(1) as u32
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::str::FromStr;

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    fn t(data: &str, valor: &str, tipo: TipoTransacao, categoria: &str) -> Transacao {
        Transacao {
            id: 0,
            data: NaiveDate::from_str(data).unwrap(),
            descricao: format!("{categoria} {valor}"),
            valor: d(valor),
            tipo,
            categoria_id: None,
            categoria: (!categoria.is_empty()).then(|| categoria.to_string()),
            conta: None,
            importacao_id: None,
            categorizacao_manual: false,
        }
    }

    use TipoTransacao::{Despesa, Receita};

    fn exemplo() -> Vec<Transacao> {
        vec![
            t("2026-10-01", "5000.00", Receita, "Salário"),
            t("2026-10-05", "0.10", Despesa, "Alimentação"),
            t("2026-10-06", "0.20", Despesa, "Alimentação"),
            t("2026-10-20", "1450.00", Despesa, "Moradia"),
            t("2026-12-01", "5000.00", Receita, "Salário"),
            t("2026-12-15", "1800.00", Receita, "Freelance"),
            t("2026-12-20", "99.90", Despesa, ""),
        ]
    }

    #[test]
    fn resumo_com_somas_exatas() {
        let r = resumir(&exemplo(), None, 2);
        assert_eq!(r.total_receitas, d("11800.00"));
        assert_eq!(r.total_despesas, d("1550.20"));
        assert_eq!(r.saldo, d("10249.80"));
        assert_eq!((r.quantidade_receitas, r.quantidade_despesas), (3, 4));
        assert_eq!(r.media_receitas, d("3933.33"));
        assert_eq!(r.media_despesas, d("387.55"));
        assert_eq!(
            r.meses, 3,
            "outubro a dezembro, mesmo sem movimento em novembro"
        );
        assert_eq!(r.media_mensal_receitas, d("3933.33"));
        assert_eq!(r.maiores_despesas.len(), 2);
        assert_eq!(r.maiores_despesas[0].valor, d("1450.00"));
        assert_eq!(
            r.maiores_receitas[0].data.to_string(),
            "2026-10-01",
            "empate: mais antiga primeiro"
        );
    }

    #[test]
    fn soma_de_centavos_nao_acumula_erro() {
        let muitas: Vec<Transacao> = (0..10_000)
            .map(|_| t("2026-01-01", "0.01", Despesa, "x"))
            .collect();
        assert_eq!(resumir(&muitas, None, 0).total_despesas, d("100.00"));
    }

    #[test]
    fn media_mensal_do_ano_conta_so_meses_com_dados() {
        let r = resumir(&exemplo(), Some(Periodo::ano(2026).unwrap()), 0);
        assert_eq!(r.meses, 3, "outubro a dezembro, não 12");
        assert_eq!(r.media_mensal_receitas, d("3933.33"));
    }

    #[test]
    fn resumo_vazio() {
        let r = resumir(&[], Some(Periodo::mes(2026, 12).unwrap()), 5);
        assert_eq!(r.saldo, Decimal::ZERO);
        assert_eq!(r.media_despesas, Decimal::ZERO);
        assert_eq!(r.meses, 1);
    }

    #[test]
    fn totais_por_categoria_com_percentual() {
        let c = por_categoria(&exemplo());
        let nomes: Vec<&str> = c.iter().map(|c| c.categoria.as_str()).collect();
        assert_eq!(
            nomes,
            [
                "Salário",
                "Freelance",
                "Moradia",
                "Sem categoria",
                "Alimentação"
            ]
        );
        assert_eq!(c[0].percentual, d("84.75"));
        assert_eq!(c[4].total, d("0.30"));
        assert_eq!(c[4].quantidade, 2);
        let soma_despesas: Decimal = c
            .iter()
            .filter(|c| c.tipo == Despesa)
            .map(|c| c.percentual)
            .sum();
        assert!(
            (soma_despesas - d("100")).abs() <= d("0.02"),
            "arredondamento"
        );
    }

    #[test]
    fn evolucao_preenche_meses_vazios() {
        let m = evolucao_mensal(&exemplo(), None);
        assert_eq!(m.len(), 3);
        assert_eq!((m[1].ano, m[1].mes, m[1].saldo), (2026, 11, Decimal::ZERO));
        assert_eq!(m[0].saldo, d("3549.70"));
        assert_eq!(m[2].saldo_acumulado, d("10249.80"));

        // No ano, a série começa e termina nos meses com dados: janeiro a
        // setembro sem nenhum lançamento não viram linhas zeradas.
        let ano = evolucao_mensal(&exemplo(), Some(Periodo::ano(2026).unwrap()));
        let meses: Vec<u32> = ano.iter().map(|m| m.mes).collect();
        assert_eq!(meses, [10, 11, 12]);
        assert_eq!(
            evolucao_mensal(&[], Some(Periodo::ano(2026).unwrap())).len(),
            12,
            "sem dados, mostra o período pedido"
        );
        assert!(evolucao_mensal(&[], None).is_empty());
    }

    #[test]
    fn evolucao_atravessa_virada_de_ano() {
        let lista = vec![
            t("2026-12-10", "1", Receita, ""),
            t("2027-02-10", "1", Receita, ""),
        ];
        let m = evolucao_mensal(&lista, None);
        let meses: Vec<(i32, u32)> = m.iter().map(|m| (m.ano, m.mes)).collect();
        assert_eq!(meses, [(2026, 12), (2027, 1), (2027, 2)]);
    }

    #[test]
    fn compara_periodos() {
        let todas = exemplo();
        let outubro: Vec<Transacao> = todas
            .iter()
            .filter(|t| t.data.month() == 10)
            .cloned()
            .collect();
        let dezembro: Vec<Transacao> = todas
            .iter()
            .filter(|t| t.data.month() == 12)
            .cloned()
            .collect();
        let c = comparar(
            &outubro,
            Periodo::mes(2026, 10).unwrap(),
            &dezembro,
            Periodo::mes(2026, 12).unwrap(),
        );
        assert_eq!(c.receitas.absoluta, d("1800.00"));
        assert_eq!(c.receitas.percentual, Some(d("36.00")));
        assert_eq!(c.despesas.percentual, Some(d("-93.11")));

        let freelance = c
            .categorias
            .iter()
            .find(|c| c.categoria == "Freelance")
            .unwrap();
        assert_eq!(freelance.variacao.percentual, None, "não existia antes");
        let moradia = c
            .categorias
            .iter()
            .find(|c| c.categoria == "Moradia")
            .unwrap();
        assert_eq!(moradia.variacao.percentual, Some(d("-100.00")));
    }
}
