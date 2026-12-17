//! Estado da tela de Categorias e regras.
//!
//! Dois painéis: categorias à esquerda e, à direita, as regras da categoria
//! selecionada. Ações que apagam dados ou alteram muitas transações pedem
//! confirmação explícita com `s`.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rusqlite::Connection;

use super::app::{Aviso, Efeito};
use super::campo;
use crate::banco::categorias::{self, CategoriaComUso};
use crate::banco::regras::{self, Alteracao};
use crate::categorizacao;
use crate::erro::Resultado;
use crate::modelos::{Categoria, Regra, TipoTransacao};

/// Mesmo limite validado pelo banco para nomes de categoria.
const MAX_NOME: usize = 60;
const MAX_PALAVRA: usize = 60;
pub const PRIORIDADE_MIN: i64 = -99;
pub const PRIORIDADE_MAX: i64 = 99;
const PAGINA: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Painel {
    Categorias,
    Regras,
}

/// Ação que espera o `s` do usuário.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirmacao {
    ExcluirCategoria {
        id: i64,
        nome: String,
        /// Para onde vão transações e regras; `None` quando não há transações.
        destino: Option<Categoria>,
        transacoes: i64,
        regras: i64,
    },
    ExcluirRegra {
        id: i64,
        palavra: String,
    },
    /// Reaplicar as regras às transações não manuais.
    AplicarRegras,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modo {
    Normal,
    NovaCategoria {
        nome: String,
        tipo: TipoTransacao,
    },
    Renomear {
        id: i64,
        nome: String,
    },
    /// Regra nova (`id` = `None`) ou edição de uma existente.
    Regra {
        id: Option<i64>,
        palavra: String,
        prioridade: i64,
    },
    /// Categoria que receberá as transações da categoria a excluir.
    EscolherDestino {
        opcoes: Vec<Categoria>,
        selecionada: usize,
    },
    Confirmar(Confirmacao),
}

#[derive(Debug)]
pub struct TelaCategorias {
    /// Receitas primeiro, em ordem alfabética (ordem do banco).
    pub categorias: Vec<CategoriaComUso>,
    regras: Vec<Regra>,
    pub selecionada: usize,
    /// Posição dentro das regras da categoria selecionada.
    pub regra_selecionada: usize,
    pub painel: Painel,
    pub modo: Modo,
}

impl TelaCategorias {
    pub fn nova(conn: &Connection) -> Resultado<Self> {
        let mut tela = Self {
            categorias: Vec::new(),
            regras: Vec::new(),
            selecionada: 0,
            regra_selecionada: 0,
            painel: Painel::Categorias,
            modo: Modo::Normal,
        };
        tela.recarregar(conn)?;
        Ok(tela)
    }

    pub fn atual(&self) -> Option<&CategoriaComUso> {
        self.categorias.get(self.selecionada)
    }

    /// Regras da categoria selecionada, por prioridade e palavra-chave.
    pub fn regras_da_atual(&self) -> Vec<&Regra> {
        match self.atual() {
            Some(c) => self
                .regras
                .iter()
                .filter(|r| r.categoria_id == c.categoria.id)
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn regra_atual(&self) -> Option<&Regra> {
        self.regras_da_atual().get(self.regra_selecionada).copied()
    }

    /// Relê categorias e regras, mantendo a seleção quando ela ainda existe.
    pub fn recarregar(&mut self, conn: &Connection) -> Resultado<()> {
        let categoria_id = self.atual().map(|c| c.categoria.id);
        let regra_id = self.regra_atual().map(|r| r.id);
        self.categorias = categorias::listar(conn)?;
        self.regras = regras::listar(conn)?;
        self.selecionar(categoria_id, regra_id);
        Ok(())
    }

    /// Seleciona pelos ids, se existirem; senão, só ajusta aos limites.
    fn selecionar(&mut self, categoria_id: Option<i64>, regra_id: Option<i64>) {
        if let Some(pos) =
            categoria_id.and_then(|id| self.categorias.iter().position(|c| c.categoria.id == id))
        {
            self.selecionada = pos;
        }
        self.selecionada = self
            .selecionada
            .min(self.categorias.len().saturating_sub(1));
        let (posicao, limite) = {
            let regras = self.regras_da_atual();
            (
                regra_id.and_then(|id| regras.iter().position(|r| r.id == id)),
                regras.len().saturating_sub(1),
            )
        };
        self.regra_selecionada = posicao.unwrap_or(self.regra_selecionada).min(limite);
    }

    pub fn tratar_tecla(&mut self, conn: &mut Connection, tecla: KeyEvent) -> Efeito {
        match self.modo {
            Modo::Normal => self.tecla_normal(conn, tecla),
            Modo::NovaCategoria { .. } | Modo::Renomear { .. } => {
                self.tecla_form_categoria(conn, tecla)
            }
            Modo::Regra { .. } => self.tecla_form_regra(conn, tecla),
            Modo::EscolherDestino { .. } => self.tecla_destino(tecla),
            Modo::Confirmar(_) => self.tecla_confirmar(conn, tecla),
        }
    }

    fn tecla_normal(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        match tecla.code {
            KeyCode::Tab | KeyCode::BackTab => {
                self.painel = match self.painel {
                    Painel::Categorias => Painel::Regras,
                    Painel::Regras => Painel::Categorias,
                };
            }
            KeyCode::Left | KeyCode::Char('h') => self.painel = Painel::Categorias,
            KeyCode::Right | KeyCode::Char('l') => self.painel = Painel::Regras,
            KeyCode::Up | KeyCode::Char('k') => self.mover(-1),
            KeyCode::Down | KeyCode::Char('j') => self.mover(1),
            KeyCode::PageUp => self.mover(-(PAGINA as isize)),
            KeyCode::PageDown => self.mover(PAGINA as isize),
            KeyCode::Home => self.mover(isize::MIN),
            KeyCode::End => self.mover(isize::MAX),
            KeyCode::Char('a') => self.modo = Modo::Confirmar(Confirmacao::AplicarRegras),
            KeyCode::Esc => return Efeito::Voltar,
            _ => {
                return match self.painel {
                    Painel::Categorias => self.acao_categoria(tecla),
                    Painel::Regras => self.acao_regra(conn, tecla),
                };
            }
        }
        Efeito::Nenhum
    }

    /// Move a seleção do painel ativo, sem passar das pontas.
    fn mover(&mut self, passo: isize) {
        match self.painel {
            Painel::Categorias => {
                let ultima = self.categorias.len().saturating_sub(1);
                let nova = self.selecionada.saturating_add_signed(passo).min(ultima);
                if nova != self.selecionada {
                    self.selecionada = nova;
                    self.regra_selecionada = 0;
                }
            }
            Painel::Regras => {
                let ultima = self.regras_da_atual().len().saturating_sub(1);
                self.regra_selecionada = self
                    .regra_selecionada
                    .saturating_add_signed(passo)
                    .min(ultima);
            }
        }
    }

    fn acao_categoria(&mut self, tecla: KeyEvent) -> Efeito {
        let atual = self.atual().cloned();
        match (tecla.code, atual) {
            (KeyCode::Char('n'), atual) => {
                let tipo = atual.map_or(TipoTransacao::Despesa, |c| c.categoria.tipo);
                self.modo = Modo::NovaCategoria {
                    nome: String::new(),
                    tipo,
                };
            }
            (KeyCode::Char('r'), Some(c)) => {
                self.modo = Modo::Renomear {
                    id: c.categoria.id,
                    nome: c.categoria.nome,
                };
            }
            (KeyCode::Char('x') | KeyCode::Delete, Some(c)) => return self.iniciar_exclusao(c),
            (KeyCode::Char('r' | 'x') | KeyCode::Delete, None) => {}
            _ => return Efeito::NaoTratada,
        }
        Efeito::Nenhum
    }

    /// Sem transações, pede só a confirmação. Com transações, primeiro pede a
    /// categoria (do mesmo tipo) que vai recebê-las, como na CLI.
    fn iniciar_exclusao(&mut self, c: CategoriaComUso) -> Efeito {
        if c.transacoes == 0 {
            self.modo = Modo::Confirmar(Confirmacao::ExcluirCategoria {
                id: c.categoria.id,
                nome: c.categoria.nome,
                destino: None,
                transacoes: 0,
                regras: c.regras,
            });
            return Efeito::Nenhum;
        }
        let opcoes: Vec<Categoria> = self
            .categorias
            .iter()
            .map(|o| o.categoria.clone())
            .filter(|o| o.tipo == c.categoria.tipo && o.id != c.categoria.id)
            .collect();
        if opcoes.is_empty() {
            return Efeito::Aviso(Aviso::Erro(format!(
                "crie outra categoria de {} para receber as transações de \"{}\" antes de excluí-la",
                c.categoria.tipo, c.categoria.nome
            )));
        }
        let selecionada = opcoes.iter().position(|o| o.nome == "Outros").unwrap_or(0);
        self.modo = Modo::EscolherDestino {
            opcoes,
            selecionada,
        };
        Efeito::Nenhum
    }

    fn acao_regra(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        let regra = self.regra_atual().cloned();
        match (tecla.code, regra) {
            (KeyCode::Char('n'), _) if self.atual().is_some() => {
                self.modo = Modo::Regra {
                    id: None,
                    palavra: String::new(),
                    prioridade: 0,
                };
            }
            (KeyCode::Char('e') | KeyCode::Enter, Some(r)) => {
                self.modo = Modo::Regra {
                    id: Some(r.id),
                    palavra: r.palavra_chave,
                    prioridade: r.prioridade,
                };
            }
            (KeyCode::Char(' '), Some(r)) => {
                let alteracao = Alteracao {
                    ativa: Some(!r.ativa),
                    ..Default::default()
                };
                if let Err(erro) = regras::editar(conn, r.id, &alteracao) {
                    return Efeito::Aviso(Aviso::Erro(format!(
                        "não foi possível alterar a regra: {erro}"
                    )));
                }
                let estado = if r.ativa { "desativada" } else { "ativada" };
                return self.concluir(
                    conn,
                    format!(
                        "Regra \"{}\" {estado}. Pressione a para reaplicar as regras.",
                        r.palavra_chave
                    ),
                );
            }
            (KeyCode::Char('x') | KeyCode::Delete, Some(r)) => {
                self.modo = Modo::Confirmar(Confirmacao::ExcluirRegra {
                    id: r.id,
                    palavra: r.palavra_chave,
                });
            }
            (KeyCode::Char('n' | 'e' | ' ' | 'x') | KeyCode::Enter | KeyCode::Delete, _) => {}
            _ => return Efeito::NaoTratada,
        }
        Efeito::Nenhum
    }

    fn tecla_form_categoria(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        match tecla.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Enter => return self.salvar_categoria(conn),
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab => {
                if let Modo::NovaCategoria { tipo, .. } = &mut self.modo {
                    *tipo = match tipo {
                        TipoTransacao::Receita => TipoTransacao::Despesa,
                        TipoTransacao::Despesa => TipoTransacao::Receita,
                    };
                }
            }
            _ => {
                if let Modo::NovaCategoria { nome, .. } | Modo::Renomear { nome, .. } =
                    &mut self.modo
                {
                    campo::editar(nome, &tecla, MAX_NOME);
                }
            }
        }
        Efeito::Nenhum
    }

    /// Em caso de erro (nome vazio, repetido…), o formulário continua aberto
    /// para correção e o motivo aparece no rodapé.
    fn salvar_categoria(&mut self, conn: &Connection) -> Efeito {
        let resultado = match &self.modo {
            Modo::NovaCategoria { nome, tipo } => categorias::criar(conn, nome, *tipo)
                .map(|id| (id, format!("Categoria \"{}\" criada.", nome.trim()))),
            Modo::Renomear { id, nome } => categorias::renomear(conn, *id, nome).map(|()| {
                (
                    *id,
                    format!("Categoria renomeada para \"{}\".", nome.trim()),
                )
            }),
            _ => return Efeito::Nenhum,
        };
        match resultado {
            Ok((id, texto)) => {
                self.modo = Modo::Normal;
                self.painel = Painel::Categorias;
                let efeito = self.concluir(conn, texto);
                self.selecionar(Some(id), None);
                efeito
            }
            Err(erro) => Efeito::Aviso(Aviso::Erro(erro.to_string())),
        }
    }

    fn tecla_form_regra(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        let Modo::Regra {
            palavra,
            prioridade,
            ..
        } = &mut self.modo
        else {
            return Efeito::Nenhum;
        };
        match tecla.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Enter => return self.salvar_regra(conn),
            KeyCode::Up => *prioridade = (*prioridade + 1).clamp(PRIORIDADE_MIN, PRIORIDADE_MAX),
            KeyCode::Down => *prioridade = (*prioridade - 1).clamp(PRIORIDADE_MIN, PRIORIDADE_MAX),
            _ => {
                campo::editar(palavra, &tecla, MAX_PALAVRA);
            }
        }
        Efeito::Nenhum
    }

    fn salvar_regra(&mut self, conn: &Connection) -> Efeito {
        let Modo::Regra {
            id,
            palavra,
            prioridade,
        } = self.modo.clone()
        else {
            return Efeito::Nenhum;
        };
        let Some(categoria) = self.atual().map(|c| c.categoria.clone()) else {
            return Efeito::Nenhum;
        };
        let resultado = match id {
            None => regras::criar(conn, categoria.id, &palavra, prioridade).map(|novo| {
                (
                    novo,
                    format!(
                        "Regra \"{}\" criada em {}. Pressione a para aplicá-la às transações.",
                        palavra.trim(),
                        categoria.nome
                    ),
                )
            }),
            Some(id) => {
                let alteracao = Alteracao {
                    palavra_chave: Some(palavra.clone()),
                    prioridade: Some(prioridade),
                    ..Default::default()
                };
                regras::editar(conn, id, &alteracao).map(|()| {
                    (
                        id,
                        "Regra atualizada. Pressione a para reaplicar as regras.".to_string(),
                    )
                })
            }
        };
        match resultado {
            Ok((id, texto)) => {
                self.modo = Modo::Normal;
                self.painel = Painel::Regras;
                let efeito = self.concluir(conn, texto);
                self.selecionar(Some(categoria.id), Some(id));
                efeito
            }
            Err(erro) => Efeito::Aviso(Aviso::Erro(erro.to_string())),
        }
    }

    fn tecla_destino(&mut self, tecla: KeyEvent) -> Efeito {
        let Modo::EscolherDestino {
            opcoes,
            selecionada,
        } = &mut self.modo
        else {
            return Efeito::Nenhum;
        };
        match tecla.code {
            KeyCode::Up | KeyCode::Char('k') => *selecionada = selecionada.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                *selecionada = (*selecionada + 1).min(opcoes.len().saturating_sub(1));
            }
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Enter => {
                let destino = opcoes.get(*selecionada).cloned();
                self.modo = Modo::Normal;
                if let (Some(destino), Some(c)) = (destino, self.atual().cloned()) {
                    self.modo = Modo::Confirmar(Confirmacao::ExcluirCategoria {
                        id: c.categoria.id,
                        nome: c.categoria.nome,
                        destino: Some(destino),
                        transacoes: c.transacoes,
                        regras: c.regras,
                    });
                }
            }
            _ => {}
        }
        Efeito::Nenhum
    }

    fn tecla_confirmar(&mut self, conn: &mut Connection, tecla: KeyEvent) -> Efeito {
        match tecla.code {
            KeyCode::Char('s' | 'S') => {
                let Modo::Confirmar(confirmacao) = std::mem::replace(&mut self.modo, Modo::Normal)
                else {
                    return Efeito::Nenhum;
                };
                self.executar(conn, confirmacao)
            }
            KeyCode::Esc | KeyCode::Char('n' | 'N') => {
                self.modo = Modo::Normal;
                Efeito::Nenhum
            }
            _ => Efeito::Nenhum,
        }
    }

    fn executar(&mut self, conn: &mut Connection, confirmacao: Confirmacao) -> Efeito {
        let texto = match confirmacao {
            Confirmacao::ExcluirCategoria {
                id, nome, destino, ..
            } => match categorias::excluir(conn, id, destino.as_ref().map(|d| d.id)) {
                Ok(r) => match destino {
                    Some(d) => format!(
                        "Categoria \"{nome}\" excluída; {} e {} movidas para \"{}\".",
                        contar(r.transacoes_movidas, "transação", "transações"),
                        contar(r.regras_movidas, "regra", "regras"),
                        d.nome
                    ),
                    None if r.regras_removidas > 0 => format!(
                        "Categoria \"{nome}\" excluída com {} removidas.",
                        contar(r.regras_removidas, "regra", "regras")
                    ),
                    None => format!("Categoria \"{nome}\" excluída."),
                },
                Err(erro) => return erro_ao("excluir a categoria", erro),
            },
            Confirmacao::ExcluirRegra { id, palavra } => match regras::excluir(conn, id) {
                Ok(()) => format!("Regra \"{palavra}\" excluída."),
                Err(erro) => return erro_ao("excluir a regra", erro),
            },
            Confirmacao::AplicarRegras => match categorizacao::recategorizar(conn, false) {
                Ok(r) => format!(
                    "Regras aplicadas: {} de {} mudaram de categoria; as manuais foram preservadas.",
                    contar(r.alteradas, "transação", "transações"),
                    r.analisadas
                ),
                Err(erro) => return erro_ao("aplicar as regras", erro),
            },
        };
        self.concluir(conn, texto)
    }

    /// Recarrega a tela depois de gravar e informa o app para atualizar as
    /// demais telas.
    fn concluir(&mut self, conn: &Connection, texto: String) -> Efeito {
        match self.recarregar(conn) {
            Ok(()) => Efeito::DadosAlterados(texto),
            Err(erro) => Efeito::Aviso(Aviso::Erro(format!(
                "{texto} Porém a tela não pôde ser atualizada: {erro}"
            ))),
        }
    }
}

fn erro_ao(acao: &str, erro: crate::Erro) -> Efeito {
    Efeito::Aviso(Aviso::Erro(format!("não foi possível {acao}: {erro}")))
}

/// "1 regra", "3 regras".
pub fn contar(n: usize, singular: &str, plural: &str) -> String {
    if n == 1 {
        format!("1 {singular}")
    } else {
        format!("{n} {plural}")
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::transacoes::{self, Filtro};
    use crate::relatorios::testes::banco_com_dados;
    use crate::tui::app::testes::tecla;

    fn tela() -> (Connection, TelaCategorias) {
        let conn = banco_com_dados();
        let tela = TelaCategorias::nova(&conn).unwrap();
        (conn, tela)
    }

    fn enviar(conn: &mut Connection, tela: &mut TelaCategorias, codes: &[KeyCode]) -> Efeito {
        let mut efeito = Efeito::Nenhum;
        for code in codes {
            efeito = tela.tratar_tecla(conn, tecla(*code));
        }
        efeito
    }

    fn digitar(conn: &mut Connection, tela: &mut TelaCategorias, texto: &str) {
        for c in texto.chars() {
            tela.tratar_tecla(conn, tecla(KeyCode::Char(c)));
        }
    }

    fn ir_para(tela: &mut TelaCategorias, nome: &str, tipo: TipoTransacao) {
        tela.selecionada = tela
            .categorias
            .iter()
            .position(|c| c.categoria.nome == nome && c.categoria.tipo == tipo)
            .unwrap();
        tela.regra_selecionada = 0;
    }

    fn nome_atual(tela: &TelaCategorias) -> &str {
        &tela.atual().unwrap().categoria.nome
    }

    fn categoria_da_transacao(conn: &Connection, descricao: &str) -> Option<String> {
        transacoes::listar(conn, &Filtro::default())
            .unwrap()
            .into_iter()
            .find(|t| t.descricao == descricao)
            .unwrap()
            .categoria
    }

    #[test]
    fn lista_categorias_com_uso_e_regras_da_selecionada() {
        let (_conn, mut tela) = tela();
        assert_eq!(tela.categorias.len(), 15);
        assert_eq!(
            tela.atual().unwrap().categoria.tipo,
            TipoTransacao::Receita,
            "receitas primeiro"
        );
        ir_para(&mut tela, "Moradia", TipoTransacao::Despesa);
        assert_eq!(tela.atual().unwrap().transacoes, 1);
        assert!(
            tela.regras_da_atual()
                .iter()
                .any(|r| r.palavra_chave == "aluguel")
        );
    }

    #[test]
    fn navega_entre_paineis_e_listas() {
        let (mut conn, mut tela) = tela();
        enviar(&mut conn, &mut tela, &[KeyCode::Down, KeyCode::Down]);
        assert_eq!(tela.selecionada, 2);
        enviar(&mut conn, &mut tela, &[KeyCode::Tab]);
        assert_eq!(tela.painel, Painel::Regras);
        ir_para(&mut tela, "Alimentação", TipoTransacao::Despesa);
        let categoria = tela.selecionada;
        let total = tela.regras_da_atual().len();
        enviar(&mut conn, &mut tela, &[KeyCode::End]);
        assert_eq!(tela.regra_selecionada, total - 1);
        assert_eq!(tela.selecionada, categoria, "categoria não muda");
        enviar(&mut conn, &mut tela, &[KeyCode::Left, KeyCode::Down]);
        assert_eq!(tela.painel, Painel::Categorias);
        assert_eq!(
            tela.regra_selecionada, 0,
            "outra categoria, regras do início"
        );
        assert_eq!(
            enviar(&mut conn, &mut tela, &[KeyCode::Esc]),
            Efeito::Voltar
        );
        assert_eq!(
            enviar(&mut conn, &mut tela, &[KeyCode::Char('q')]),
            Efeito::NaoTratada
        );
    }

    #[test]
    fn cria_categoria_escolhendo_o_tipo() {
        let (mut conn, mut tela) = tela();
        ir_para(&mut tela, "Lazer", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Char('n')]);
        digitar(&mut conn, &mut tela, "Pets q");
        enviar(
            &mut conn,
            &mut tela,
            &[KeyCode::Backspace, KeyCode::Backspace],
        );
        assert_eq!(
            tela.modo,
            Modo::NovaCategoria {
                nome: "Pets".into(),
                tipo: TipoTransacao::Despesa
            },
            "começa no tipo da selecionada; q é texto"
        );
        enviar(&mut conn, &mut tela, &[KeyCode::Right]);
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert_eq!(
            efeito,
            Efeito::DadosAlterados("Categoria \"Pets\" criada.".into())
        );
        assert_eq!(tela.modo, Modo::Normal);
        assert_eq!(nome_atual(&tela), "Pets", "a nova fica selecionada");
        assert_eq!(tela.atual().unwrap().categoria.tipo, TipoTransacao::Receita);
    }

    #[test]
    fn erro_de_validacao_mantem_o_formulario_aberto() {
        let (mut conn, mut tela) = tela();
        ir_para(&mut tela, "Lazer", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Char('n')]);
        digitar(&mut conn, &mut tela, "lazer");
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert!(
            matches!(efeito, Efeito::Aviso(Aviso::Erro(_))),
            "{efeito:?}"
        );
        assert!(matches!(tela.modo, Modo::NovaCategoria { .. }));

        enviar(&mut conn, &mut tela, &[KeyCode::Esc]);
        assert_eq!(tela.modo, Modo::Normal);
        assert_eq!(tela.categorias.len(), 15, "nada foi criado");
    }

    #[test]
    fn renomeia_partindo_do_nome_atual() {
        let (mut conn, mut tela) = tela();
        ir_para(&mut tela, "Lazer", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Char('r')]);
        assert_eq!(
            tela.modo,
            Modo::Renomear {
                id: tela.atual().unwrap().categoria.id,
                nome: "Lazer".into()
            }
        );
        digitar(&mut conn, &mut tela, " e cultura");
        enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert_eq!(nome_atual(&tela), "Lazer e cultura");
    }

    #[test]
    fn exclui_categoria_sem_transacoes_so_com_s() {
        let (mut conn, mut tela) = tela();
        ir_para(&mut tela, "Educação", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Char('x')]);
        assert!(matches!(
            tela.modo,
            Modo::Confirmar(Confirmacao::ExcluirCategoria { destino: None, .. })
        ));
        enviar(&mut conn, &mut tela, &[KeyCode::Enter, KeyCode::Char('n')]);
        assert_eq!(tela.modo, Modo::Normal, "Enter não confirma; n cancela");
        assert_eq!(tela.categorias.len(), 15);

        enviar(&mut conn, &mut tela, &[KeyCode::Delete]);
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Char('s')]);
        assert!(
            matches!(&efeito, Efeito::DadosAlterados(t) if t.contains("excluída com")),
            "{efeito:?}"
        );
        assert_eq!(tela.categorias.len(), 14);
        assert!(
            tela.categorias
                .iter()
                .all(|c| c.categoria.nome != "Educação")
        );
    }

    #[test]
    fn exclui_categoria_com_transacoes_movendo_para_outra() {
        let (mut conn, mut tela) = tela();
        ir_para(&mut tela, "Moradia", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Char('x')]);
        let Modo::EscolherDestino {
            opcoes,
            selecionada,
        } = &tela.modo
        else {
            panic!("deveria pedir o destino: {:?}", tela.modo);
        };
        assert!(
            opcoes
                .iter()
                .all(|o| o.tipo == TipoTransacao::Despesa && o.nome != "Moradia")
        );
        assert_eq!(opcoes[*selecionada].nome, "Outros", "sugere Outros");

        enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert!(matches!(
            &tela.modo,
            Modo::Confirmar(Confirmacao::ExcluirCategoria { destino: Some(d), transacoes: 1, .. })
                if d.nome == "Outros"
        ));
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Char('S')]);
        assert!(
            matches!(&efeito, Efeito::DadosAlterados(t) if t.contains("1 transação")),
            "{efeito:?}"
        );
        assert_eq!(
            categoria_da_transacao(&conn, "Aluguel Apartamento").as_deref(),
            Some("Outros")
        );
    }

    #[test]
    fn esc_no_destino_cancela_a_exclusao() {
        let (mut conn, mut tela) = tela();
        ir_para(&mut tela, "Moradia", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Char('x'), KeyCode::Esc]);
        assert_eq!(tela.modo, Modo::Normal);
        assert_eq!(nome_atual(&tela), "Moradia");
    }

    #[test]
    fn cria_edita_desativa_e_exclui_regra() {
        let (mut conn, mut tela) = tela();
        ir_para(&mut tela, "Saúde", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Tab, KeyCode::Char('n')]);
        digitar(&mut conn, &mut tela, "academia");
        enviar(
            &mut conn,
            &mut tela,
            &[KeyCode::Up, KeyCode::Up, KeyCode::Up, KeyCode::Down],
        );
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert!(matches!(&efeito, Efeito::DadosAlterados(t) if t.contains("criada em Saúde")));
        let regra = tela.regra_atual().unwrap().clone();
        assert_eq!(
            (regra.palavra_chave.as_str(), regra.prioridade),
            ("academia", 2)
        );

        enviar(&mut conn, &mut tela, &[KeyCode::Char('e')]);
        digitar(&mut conn, &mut tela, "s");
        enviar(&mut conn, &mut tela, &[KeyCode::Down, KeyCode::Enter]);
        let regra = tela.regra_atual().unwrap().clone();
        assert_eq!(
            (regra.palavra_chave.as_str(), regra.prioridade),
            ("academias", 1)
        );

        enviar(&mut conn, &mut tela, &[KeyCode::Char(' ')]);
        assert!(!tela.regra_atual().unwrap().ativa);
        enviar(&mut conn, &mut tela, &[KeyCode::Char(' ')]);
        assert!(tela.regra_atual().unwrap().ativa);

        let antes = tela.regras_da_atual().len();
        enviar(
            &mut conn,
            &mut tela,
            &[KeyCode::Char('x'), KeyCode::Char('s')],
        );
        assert_eq!(tela.regras_da_atual().len(), antes - 1);
        assert!(
            tela.regras_da_atual()
                .iter()
                .all(|r| r.palavra_chave != "academias")
        );
    }

    #[test]
    fn prioridade_tem_limites_e_palavra_vazia_e_recusada() {
        let (mut conn, mut tela) = tela();
        ir_para(&mut tela, "Saúde", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Tab, KeyCode::Char('n')]);
        for _ in 0..150 {
            enviar(&mut conn, &mut tela, &[KeyCode::Down]);
        }
        assert!(matches!(
            tela.modo,
            Modo::Regra {
                prioridade: PRIORIDADE_MIN,
                ..
            }
        ));
        digitar(&mut conn, &mut tela, "   ");
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert!(matches!(efeito, Efeito::Aviso(Aviso::Erro(_))));
        assert!(matches!(tela.modo, Modo::Regra { .. }), "continua aberto");
    }

    #[test]
    fn aplicar_regras_recategoriza_e_preserva_manuais() {
        let (mut conn, mut tela) = tela();
        // Regra mais prioritária que "uber" (prioridade 1) para "viagem".
        ir_para(&mut tela, "Lazer", TipoTransacao::Despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Tab, KeyCode::Char('n')]);
        digitar(&mut conn, &mut tela, "viagem");
        for _ in 0..5 {
            enviar(&mut conn, &mut tela, &[KeyCode::Up]);
        }
        enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert_eq!(
            categoria_da_transacao(&conn, "Uber *Viagem").as_deref(),
            Some("Transporte"),
            "criar a regra não altera transações"
        );

        enviar(&mut conn, &mut tela, &[KeyCode::Char('a')]);
        assert_eq!(tela.modo, Modo::Confirmar(Confirmacao::AplicarRegras));
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Char('s')]);
        assert!(
            matches!(&efeito, Efeito::DadosAlterados(t) if t.starts_with("Regras aplicadas: 1 transação de 6")),
            "{efeito:?}"
        );
        assert_eq!(
            categoria_da_transacao(&conn, "Uber *Viagem").as_deref(),
            Some("Lazer")
        );
    }

    #[test]
    fn contar_no_singular_e_plural() {
        assert_eq!(contar(1, "regra", "regras"), "1 regra");
        assert_eq!(contar(0, "regra", "regras"), "0 regras");
        assert_eq!(contar(3, "regra", "regras"), "3 regras");
    }
}
