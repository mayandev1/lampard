//! Identificação das colunas do arquivo (qual coluna é a data, o valor…).

use std::fmt;
use std::str::FromStr;

use crate::erro::{Erro, Resultado};
use crate::texto::{contem_palavra, normalizar};

/// Campo financeiro que o Lampard sabe importar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Campo {
    Data,
    Descricao,
    Valor,
    Tipo,
    Categoria,
    Conta,
    /// Coluna só com entradas (receitas), quando o extrato separa crédito e
    /// débito em vez de ter uma coluna de valor com sinal.
    Credito,
    /// Coluna só com saídas (despesas).
    Debito,
}

impl Campo {
    pub const TODOS: [Campo; 8] = [
        Campo::Data,
        Campo::Descricao,
        Campo::Valor,
        Campo::Credito,
        Campo::Debito,
        Campo::Tipo,
        Campo::Categoria,
        Campo::Conta,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Campo::Data => "data",
            Campo::Descricao => "descricao",
            Campo::Valor => "valor",
            Campo::Tipo => "tipo",
            Campo::Categoria => "categoria",
            Campo::Conta => "conta",
            Campo::Credito => "credito",
            Campo::Debito => "debito",
        }
    }

    /// Nomes de coluna reconhecidos (já normalizados), do mais ao menos específico.
    fn sinonimos(self) -> &'static [&'static str] {
        match self {
            Campo::Data => &[
                "data",
                "data lancamento",
                "data do lancamento",
                "data da transacao",
                "data movimento",
                "data mov",
                "dt",
                "date",
            ],
            Campo::Descricao => &[
                "descricao",
                "historico",
                "lancamento",
                "detalhes",
                "titulo",
                "estabelecimento",
                "memo",
                "description",
            ],
            Campo::Valor => &[
                "valor", "valor r$", "valor rs", "quantia", "montante", "amount", "value",
            ],
            Campo::Tipo => &[
                "tipo",
                "natureza",
                "d/c",
                "c/d",
                "credito/debito",
                "debito/credito",
                "type",
            ],
            Campo::Categoria => &["categoria", "category"],
            Campo::Conta => &["conta", "origem", "banco", "cartao", "account"],
            Campo::Credito => &[
                "credito",
                "creditos",
                "credito r$",
                "entrada",
                "entradas",
                "credit",
            ],
            Campo::Debito => &["debito", "debitos", "debito r$", "saida", "saidas", "debit"],
        }
    }

    /// Palavra que, contida no nome da coluna, indica o campo ("Valor da compra").
    fn palavra_principal(self) -> &'static str {
        match self {
            Campo::Data => "data",
            Campo::Descricao => "descricao",
            Campo::Valor => "valor",
            Campo::Tipo => "tipo",
            Campo::Categoria => "categoria",
            Campo::Conta => "conta",
            Campo::Credito => "credito",
            Campo::Debito => "debito",
        }
    }
}

impl fmt::Display for Campo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.nome())
    }
}

impl FromStr for Campo {
    type Err = Erro;

    fn from_str(texto: &str) -> Resultado<Self> {
        let procurado = normalizar(texto);
        Campo::TODOS
            .into_iter()
            .find(|c| c.nome() == procurado)
            .ok_or_else(|| {
                Erro::Validacao(format!(
                    "campo desconhecido: \"{texto}\" (use data, descricao, valor, credito, debito, tipo, categoria ou conta)"
                ))
            })
    }
}

/// Coluna (índice começando em 0) de cada campo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mapeamento {
    colunas: [Option<usize>; 8],
}

impl Mapeamento {
    pub fn coluna(&self, campo: Campo) -> Option<usize> {
        self.colunas[campo as usize]
    }

    pub fn definir(&mut self, campo: Campo, coluna: Option<usize>) {
        self.colunas[campo as usize] = coluna;
    }

    /// O valor vem de colunas separadas de crédito e débito (e não há uma
    /// coluna de valor, que teria preferência).
    pub fn usa_credito_debito(&self) -> bool {
        self.coluna(Campo::Valor).is_none()
            && (self.coluna(Campo::Credito).is_some() || self.coluna(Campo::Debito).is_some())
    }

    /// Campos obrigatórios ainda sem coluna: data, descrição e o valor (uma
    /// coluna de valor, ou de crédito e/ou débito).
    pub fn faltando(&self) -> Vec<Campo> {
        let mut faltando: Vec<Campo> = [Campo::Data, Campo::Descricao]
            .into_iter()
            .filter(|&c| self.coluna(c).is_none())
            .collect();
        if self.coluna(Campo::Valor).is_none() && !self.usa_credito_debito() {
            faltando.push(Campo::Valor);
        }
        faltando
    }

    /// Quantos campos foram identificados (para escolher a linha que mais
    /// parece um cabeçalho).
    pub fn identificados(&self) -> usize {
        self.colunas.iter().flatten().count()
    }

    pub fn completo(&self) -> bool {
        self.faltando().is_empty()
    }

    /// Detecta as colunas pelos nomes do cabeçalho.
    ///
    /// Primeiro procura nomes idênticos aos sinônimos conhecidos; depois,
    /// nomes que contenham a palavra principal do campo ("Valor (R$)").
    /// Cada coluna é usada por no máximo um campo.
    pub fn detectar(cabecalhos: &[String]) -> Self {
        let nomes: Vec<String> = cabecalhos.iter().map(|c| limpar_cabecalho(c)).collect();
        let mut mapa = Self::default();
        let livre = |mapa: &Self, i: usize| !mapa.colunas.contains(&Some(i));

        for campo in Campo::TODOS {
            let encontrada = campo.sinonimos().iter().find_map(|sinonimo| {
                (0..nomes.len()).find(|&i| livre(&mapa, i) && nomes[i] == *sinonimo)
            });
            mapa.definir(campo, encontrada);
        }
        // Crédito e débito antes do valor: "Valor Crédito" é crédito.
        let ordem = [
            Campo::Data,
            Campo::Descricao,
            Campo::Credito,
            Campo::Debito,
            Campo::Valor,
            Campo::Tipo,
            Campo::Categoria,
            Campo::Conta,
        ];
        for campo in ordem {
            if mapa.coluna(campo).is_none() {
                let encontrada = (0..nomes.len()).find(|&i| {
                    livre(&mapa, i) && contem_palavra(&nomes[i], campo.palavra_principal())
                });
                mapa.definir(campo, encontrada);
            }
        }
        mapa
    }

    /// Aplica ajustes manuais no formato `campo=coluna`, onde a coluna é o
    /// nome do cabeçalho ou o número (começando em 1). `campo=` remove o campo.
    pub fn ajustar(&mut self, ajustes: &[String], cabecalhos: &[String]) -> Resultado<()> {
        for ajuste in ajustes {
            let (campo, coluna) = ajuste.split_once('=').ok_or_else(|| {
                Erro::Validacao(format!(
                    "ajuste de mapeamento inválido: \"{ajuste}\" (use campo=coluna, ex.: valor=\"Valor (R$)\")"
                ))
            })?;
            let campo: Campo = campo.parse()?;
            let coluna = coluna.trim();
            if coluna.is_empty() {
                self.definir(campo, None);
                continue;
            }
            let indice = match coluna.parse::<usize>() {
                Ok(n) if (1..=cabecalhos.len()).contains(&n) => n - 1,
                Ok(n) => {
                    return Err(Erro::Validacao(format!(
                        "coluna {n} não existe; o arquivo tem {} colunas",
                        cabecalhos.len()
                    )));
                }
                Err(_) => {
                    let procurado = normalizar(coluna);
                    cabecalhos
                        .iter()
                        .position(|c| normalizar(c) == procurado)
                        .ok_or_else(|| {
                            Erro::Validacao(format!(
                                "coluna \"{coluna}\" não encontrada; colunas do arquivo: {}",
                                cabecalhos.join(", ")
                            ))
                        })?
                }
            };
            // A coluna passa a pertencer só a este campo.
            for outro in Campo::TODOS {
                if self.coluna(outro) == Some(indice) {
                    self.definir(outro, None);
                }
            }
            self.definir(campo, Some(indice));
        }
        Ok(())
    }
}

/// Normaliza o nome da coluna e remove pontuação, exceto `/` ("D/C").
fn limpar_cabecalho(texto: &str) -> String {
    let sem_pontuacao: String = normalizar(texto)
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '/' || c == '$' {
                c
            } else {
                ' '
            }
        })
        .collect();
    sem_pontuacao
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cab(nomes: &[&str]) -> Vec<String> {
        nomes.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn detecta_cabecalhos_comuns() {
        let c = cab(&["Data Lançamento", "Histórico", "Valor (R$)", "D/C", "Conta"]);
        let m = Mapeamento::detectar(&c);
        assert_eq!(m.coluna(Campo::Data), Some(0));
        assert_eq!(m.coluna(Campo::Descricao), Some(1));
        assert_eq!(m.coluna(Campo::Valor), Some(2));
        assert_eq!(m.coluna(Campo::Tipo), Some(3));
        assert_eq!(m.coluna(Campo::Conta), Some(4));
        assert_eq!(m.coluna(Campo::Categoria), None);
        assert!(m.completo());
    }

    #[test]
    fn detecta_colunas_de_credito_e_debito() {
        let c = cab(&[
            "Data",
            "Histórico",
            "Docto.",
            "Crédito (R$)",
            "Débito (R$)",
            "Saldo (R$)",
        ]);
        let m = Mapeamento::detectar(&c);
        assert_eq!(m.coluna(Campo::Credito), Some(3));
        assert_eq!(m.coluna(Campo::Debito), Some(4));
        assert_eq!(m.coluna(Campo::Valor), None, "saldo nunca é valor");
        assert!(m.usa_credito_debito() && m.completo());

        let m = Mapeamento::detectar(&cab(&[
            "Data",
            "Descrição",
            "Valor Crédito",
            "Valor Débito",
        ]));
        assert_eq!(m.coluna(Campo::Credito), Some(2));
        assert_eq!(m.coluna(Campo::Debito), Some(3));
        assert_eq!(m.coluna(Campo::Valor), None);

        // "Crédito/Débito" é a coluna de tipo (C ou D), não de valor.
        let m = Mapeamento::detectar(&cab(&["Data", "Descrição", "Valor", "Crédito/Débito"]));
        assert_eq!(m.coluna(Campo::Tipo), Some(3));
        assert!(!m.usa_credito_debito());
    }

    #[test]
    fn detecta_cabecalhos_em_ingles() {
        let m = Mapeamento::detectar(&cab(&["date", "description", "amount"]));
        assert!(m.completo());
    }

    #[test]
    fn informa_campos_faltando() {
        let m = Mapeamento::detectar(&cab(&["Quando", "O quê", "Valor"]));
        assert_eq!(m.faltando(), vec![Campo::Data, Campo::Descricao]);
    }

    #[test]
    fn ajustes_manuais_por_nome_e_numero() {
        let c = cab(&["Quando", "O quê", "Valor", "Obs"]);
        let mut m = Mapeamento::detectar(&c);
        m.ajustar(
            &["data=Quando".into(), "descricao=2".into(), "valor=".into()],
            &c,
        )
        .unwrap();
        assert_eq!(m.coluna(Campo::Data), Some(0));
        assert_eq!(m.coluna(Campo::Descricao), Some(1));
        assert_eq!(m.coluna(Campo::Valor), None);

        assert!(m.ajustar(&["valor=9".into()], &c).is_err());
        assert!(m.ajustar(&["valor=Inexistente".into()], &c).is_err());
        assert!(m.ajustar(&["preco=Valor".into()], &c).is_err());
        assert!(m.ajustar(&["sem-igual".into()], &c).is_err());
    }
}
