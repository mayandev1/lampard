//! Estado da tela de Transações: filtros, seleção, busca e recategorização.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rusqlite::Connection;

use super::app::{Aviso, Efeito, mes_vizinho};
use crate::banco::transacoes::Filtro;
use crate::banco::{categorias, transacoes};
use crate::erro::Resultado;
use crate::modelos::{Categoria, Periodo, TipoTransacao, Transacao};
use crate::processamento::{self, Resumo};

/// Quantas linhas PageUp/PageDown pulam.
const PAGINA: usize = 10;
/// Limite do texto de busca, para não crescer sem fim.
const MAX_BUSCA: usize = 60;

/// O que as teclas estão editando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modo {
    Normal,
    /// Digitando o texto de busca; a lista é filtrada a cada tecla.
    Buscando,
    /// Janela de escolha de categoria aberta para a transação selecionada.
    EscolhendoCategoria {
        opcoes: Vec<Categoria>,
        selecionada: usize,
    },
}

#[derive(Debug)]
pub struct TelaTransacoes {
    /// `None` = todo o período.
    pub periodo: Option<Periodo>,
    /// Último mês filtrado, para voltar a ele ao sair de "todo o período".
    ultimo_mes: Periodo,
    pub tipo: Option<TipoTransacao>,
    pub busca: String,
    /// Transações filtradas, da mais recente para a mais antiga.
    pub lista: Vec<Transacao>,
    /// Totais da lista filtrada (do módulo de processamento).
    pub resumo: Resumo,
    pub selecionada: usize,
    pub modo: Modo,
}

impl TelaTransacoes {
    /// Abre a tela filtrando pelo mês informado.
    pub fn nova(conn: &Connection, mes: Periodo) -> Resultado<Self> {
        let mut tela = Self {
            periodo: Some(mes),
            ultimo_mes: mes,
            tipo: None,
            busca: String::new(),
            lista: Vec::new(),
            resumo: processamento::resumir(&[], Some(mes), 0),
            selecionada: 0,
            modo: Modo::Normal,
        };
        tela.recarregar(conn)?;
        Ok(tela)
    }

    /// Transação destacada, se a lista não estiver vazia.
    pub fn atual(&self) -> Option<&Transacao> {
        self.lista.get(self.selecionada)
    }

    /// Relê a lista com os filtros atuais, mantendo a mesma transação
    /// selecionada quando ela continua na lista.
    pub fn recarregar(&mut self, conn: &Connection) -> Resultado<()> {
        let id_atual = self.atual().map(|t| t.id);
        let filtro = Filtro {
            periodo: self.periodo,
            tipo: self.tipo,
            busca: Some(self.busca.clone()).filter(|b| !b.trim().is_empty()),
            ..Default::default()
        };
        self.lista = transacoes::listar(conn, &filtro)?;
        self.resumo = processamento::resumir(&self.lista, self.periodo, 0);
        self.selecionada = id_atual
            .and_then(|id| self.lista.iter().position(|t| t.id == id))
            .unwrap_or(0);
        Ok(())
    }

    pub fn tratar_tecla(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        match self.modo {
            Modo::Normal => self.tecla_normal(conn, tecla),
            Modo::Buscando => self.tecla_busca(conn, tecla),
            Modo::EscolhendoCategoria { .. } => self.tecla_categoria(conn, tecla),
        }
    }

    fn tecla_normal(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        match tecla.code {
            KeyCode::Up | KeyCode::Char('k') => self.mover(-1),
            KeyCode::Down | KeyCode::Char('j') => self.mover(1),
            KeyCode::PageUp => self.mover(-(PAGINA as isize)),
            KeyCode::PageDown => self.mover(PAGINA as isize),
            KeyCode::Home => self.selecionada = 0,
            KeyCode::End => self.selecionada = self.lista.len().saturating_sub(1),
            KeyCode::Left | KeyCode::Char('h') => return self.mudar_mes(conn, false),
            KeyCode::Right | KeyCode::Char('l') => return self.mudar_mes(conn, true),
            KeyCode::Char('t') => {
                self.periodo = match self.periodo {
                    Some(_) => None,
                    None => Some(self.ultimo_mes),
                };
                return self.aplicar(conn);
            }
            KeyCode::Char('f') => {
                self.tipo = match self.tipo {
                    None => Some(TipoTransacao::Receita),
                    Some(TipoTransacao::Receita) => Some(TipoTransacao::Despesa),
                    Some(TipoTransacao::Despesa) => None,
                };
                return self.aplicar(conn);
            }
            KeyCode::Char('/') => self.modo = Modo::Buscando,
            KeyCode::Enter | KeyCode::Char('c') => return self.abrir_categorias(conn),
            KeyCode::Esc => return Efeito::Voltar,
            _ => return Efeito::NaoTratada,
        }
        Efeito::Nenhum
    }

    fn tecla_busca(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        let com_modificador = tecla
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match tecla.code {
            KeyCode::Enter => self.modo = Modo::Normal,
            KeyCode::Esc => {
                self.modo = Modo::Normal;
                if !self.busca.is_empty() {
                    self.busca.clear();
                    return self.aplicar(conn);
                }
            }
            KeyCode::Backspace => {
                if self.busca.pop().is_some() {
                    return self.aplicar(conn);
                }
            }
            KeyCode::Char(c) if !com_modificador && self.busca.chars().count() < MAX_BUSCA => {
                self.busca.push(c);
                return self.aplicar(conn);
            }
            _ => {}
        }
        Efeito::Nenhum
    }

    fn tecla_categoria(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        let Modo::EscolhendoCategoria {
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
                let Some(categoria) = opcoes.get(*selecionada).cloned() else {
                    self.modo = Modo::Normal;
                    return Efeito::Nenhum;
                };
                self.modo = Modo::Normal;
                return self.definir_categoria(conn, &categoria);
            }
            _ => {}
        }
        Efeito::Nenhum
    }

    fn mover(&mut self, passo: isize) {
        let ultima = self.lista.len().saturating_sub(1);
        self.selecionada = self.selecionada.saturating_add_signed(passo).min(ultima);
    }

    /// ←/→: mês anterior/seguinte. Em "todo o período", a primeira seta
    /// volta ao último mês filtrado.
    fn mudar_mes(&mut self, conn: &Connection, para_frente: bool) -> Efeito {
        let novo = match self.periodo {
            None => Ok(self.ultimo_mes),
            Some(atual) => mes_vizinho(atual, para_frente),
        };
        match novo {
            Ok(mes) => {
                self.periodo = Some(mes);
                self.ultimo_mes = mes;
                self.aplicar(conn)
            }
            Err(erro) => {
                Efeito::Aviso(Aviso::Erro(format!("não foi possível mudar o mês: {erro}")))
            }
        }
    }

    /// Recarrega após mudar um filtro, convertendo falhas em aviso.
    fn aplicar(&mut self, conn: &Connection) -> Efeito {
        match self.recarregar(conn) {
            Ok(()) => Efeito::Nenhum,
            Err(erro) => Efeito::Aviso(Aviso::Erro(format!(
                "não foi possível carregar as transações: {erro}"
            ))),
        }
    }

    /// Abre a janela com as categorias do mesmo tipo da transação
    /// (uma despesa só pode ir para uma categoria de despesa).
    fn abrir_categorias(&mut self, conn: &Connection) -> Efeito {
        let Some(transacao) = self.atual() else {
            return Efeito::Nenhum;
        };
        let (tipo, atual) = (transacao.tipo, transacao.categoria_id);
        let opcoes: Vec<Categoria> = match categorias::listar(conn) {
            Ok(lista) => lista
                .into_iter()
                .map(|c| c.categoria)
                .filter(|c| c.tipo == tipo)
                .collect(),
            Err(erro) => {
                return Efeito::Aviso(Aviso::Erro(format!(
                    "não foi possível listar as categorias: {erro}"
                )));
            }
        };
        if opcoes.is_empty() {
            return Efeito::Aviso(Aviso::Erro(format!(
                "não há categorias de {}; crie uma com `lampard categorias criar`",
                tipo.como_texto()
            )));
        }
        let selecionada = atual
            .and_then(|id| opcoes.iter().position(|c| c.id == id))
            .unwrap_or(0);
        self.modo = Modo::EscolhendoCategoria {
            opcoes,
            selecionada,
        };
        Efeito::Nenhum
    }

    /// Grava a categoria como escolha manual: a recategorização automática
    /// deixa de alterar essa transação.
    fn definir_categoria(&mut self, conn: &Connection, categoria: &Categoria) -> Efeito {
        let Some(transacao) = self.atual() else {
            return Efeito::Nenhum;
        };
        let descricao = transacao.descricao.clone();
        if let Err(erro) =
            transacoes::definir_categoria(conn, transacao.id, Some(categoria.id), true)
        {
            return Efeito::Aviso(Aviso::Erro(format!(
                "não foi possível alterar a categoria: {erro}"
            )));
        }
        if let Efeito::Aviso(aviso) = self.aplicar(conn) {
            return Efeito::Aviso(aviso);
        }
        Efeito::DadosAlterados(format!("“{descricao}” agora é {}.", categoria.nome))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::relatorios::testes::banco_com_dados;
    use crate::tui::app::testes::tecla;

    fn tela() -> (Connection, TelaTransacoes) {
        let conn = banco_com_dados();
        let tela = TelaTransacoes::nova(&conn, Periodo::mes(2026, 12).unwrap()).unwrap();
        (conn, tela)
    }

    fn digitar(conn: &Connection, tela: &mut TelaTransacoes, texto: &str) {
        for c in texto.chars() {
            tela.tratar_tecla(conn, tecla(KeyCode::Char(c)));
        }
    }

    fn descricoes(tela: &TelaTransacoes) -> Vec<&str> {
        tela.lista.iter().map(|t| t.descricao.as_str()).collect()
    }

    #[test]
    fn abre_no_mes_com_totais() {
        let (_conn, tela) = tela();
        assert_eq!(tela.lista.len(), 4);
        assert_eq!(tela.resumo.saldo.to_string(), "4670.00");
        assert_eq!(tela.atual().unwrap().descricao, "Freelance Site");
    }

    #[test]
    fn move_selecao_sem_passar_das_pontas() {
        let (conn, mut tela) = tela();
        tela.tratar_tecla(&conn, tecla(KeyCode::Up));
        assert_eq!(tela.selecionada, 0);
        tela.tratar_tecla(&conn, tecla(KeyCode::PageDown));
        assert_eq!(tela.selecionada, 3);
        tela.tratar_tecla(&conn, tecla(KeyCode::Home));
        tela.tratar_tecla(&conn, tecla(KeyCode::Char('j')));
        assert_eq!(tela.selecionada, 1);
        tela.tratar_tecla(&conn, tecla(KeyCode::End));
        assert_eq!(tela.atual().unwrap().descricao, "Salário Empresa Fictícia");
    }

    #[test]
    fn filtros_de_periodo_e_tipo() {
        let (conn, mut tela) = tela();
        tela.tratar_tecla(&conn, tecla(KeyCode::Left));
        assert_eq!(tela.periodo, Some(Periodo::mes(2026, 11).unwrap()));
        assert_eq!(tela.lista.len(), 2);

        tela.tratar_tecla(&conn, tecla(KeyCode::Char('t')));
        assert_eq!(tela.periodo, None, "todo o período");
        assert_eq!(tela.lista.len(), 6);

        tela.tratar_tecla(&conn, tecla(KeyCode::Char('f')));
        assert_eq!(tela.tipo, Some(TipoTransacao::Receita));
        assert!(tela.lista.iter().all(|t| t.tipo == TipoTransacao::Receita));
        tela.tratar_tecla(&conn, tecla(KeyCode::Char('f')));
        assert_eq!(tela.lista.len(), 3, "despesas");
        tela.tratar_tecla(&conn, tecla(KeyCode::Char('f')));
        assert_eq!(tela.tipo, None);

        tela.tratar_tecla(&conn, tecla(KeyCode::Right));
        assert_eq!(
            tela.periodo,
            Some(Periodo::mes(2026, 11).unwrap()),
            "volta ao último mês filtrado"
        );
    }

    #[test]
    fn busca_filtra_a_cada_tecla_e_esc_limpa() {
        let (conn, mut tela) = tela();
        tela.tratar_tecla(&conn, tecla(KeyCode::Char('/')));
        assert_eq!(tela.modo, Modo::Buscando);
        digitar(&conn, &mut tela, "UBER");
        assert_eq!(descricoes(&tela), ["Uber *Viagem"]);
        digitar(&conn, &mut tela, "q");
        assert!(tela.lista.is_empty(), "q é texto, não sair");
        tela.tratar_tecla(&conn, tecla(KeyCode::Backspace));
        assert_eq!(tela.lista.len(), 1);

        tela.tratar_tecla(&conn, tecla(KeyCode::Enter));
        assert_eq!(tela.modo, Modo::Normal);
        assert_eq!(tela.busca, "UBER", "Enter mantém a busca");

        tela.tratar_tecla(&conn, tecla(KeyCode::Char('/')));
        tela.tratar_tecla(&conn, tecla(KeyCode::Esc));
        assert!(tela.busca.is_empty());
        assert_eq!(tela.lista.len(), 4);
    }

    #[test]
    fn busca_com_caracteres_especiais_nao_quebra() {
        let (conn, mut tela) = tela();
        tela.tratar_tecla(&conn, tecla(KeyCode::Char('/')));
        digitar(&conn, &mut tela, "%_'\";--");
        assert!(tela.lista.is_empty());
        digitar(&conn, &mut tela, &"x".repeat(100));
        assert_eq!(tela.busca.chars().count(), MAX_BUSCA);
    }

    #[test]
    fn recategoriza_com_categorias_do_mesmo_tipo() {
        let (conn, mut tela) = tela();
        tela.tratar_tecla(&conn, tecla(KeyCode::Char('j'))); // Uber *Viagem
        assert_eq!(
            tela.atual().unwrap().categoria.as_deref(),
            Some("Transporte")
        );
        tela.tratar_tecla(&conn, tecla(KeyCode::Enter));
        let Modo::EscolhendoCategoria {
            opcoes,
            selecionada,
        } = &tela.modo
        else {
            panic!("janela de categorias não abriu");
        };
        assert!(opcoes.iter().all(|c| c.tipo == TipoTransacao::Despesa));
        assert_eq!(opcoes[*selecionada].nome, "Transporte", "começa na atual");
        let lazer = opcoes.iter().position(|c| c.nome == "Lazer").unwrap();

        // Leva o destaque até "Lazer" e confirma.
        let passos = lazer as isize - *selecionada as isize;
        let seta = if passos > 0 {
            KeyCode::Down
        } else {
            KeyCode::Up
        };
        for _ in 0..passos.unsigned_abs() {
            tela.tratar_tecla(&conn, tecla(seta));
        }
        let efeito = tela.tratar_tecla(&conn, tecla(KeyCode::Enter));
        assert_eq!(
            efeito,
            Efeito::DadosAlterados("“Uber *Viagem” agora é Lazer.".into())
        );
        assert_eq!(tela.modo, Modo::Normal);
        let atual = tela.atual().unwrap();
        assert_eq!(atual.descricao, "Uber *Viagem", "seleção mantida");
        assert_eq!(atual.categoria.as_deref(), Some("Lazer"));
        assert!(atual.categorizacao_manual);
    }

    #[test]
    fn esc_cancela_a_escolha_sem_gravar() {
        let (conn, mut tela) = tela();
        tela.tratar_tecla(&conn, tecla(KeyCode::Char('c')));
        tela.tratar_tecla(&conn, tecla(KeyCode::Down));
        tela.tratar_tecla(&conn, tecla(KeyCode::Esc));
        assert_eq!(tela.modo, Modo::Normal);
        assert!(!tela.atual().unwrap().categorizacao_manual);
    }

    #[test]
    fn lista_vazia_nao_abre_janela_nem_quebra() {
        let (conn, mut tela) = tela();
        tela.tratar_tecla(&conn, tecla(KeyCode::Right)); // janeiro/2027, vazio
        assert!(tela.lista.is_empty());
        for code in [KeyCode::Down, KeyCode::End, KeyCode::PageUp, KeyCode::Enter] {
            assert_eq!(tela.tratar_tecla(&conn, tecla(code)), Efeito::Nenhum);
        }
        assert_eq!(tela.modo, Modo::Normal);
    }

    #[test]
    fn teclas_globais_e_esc_voltam_para_o_app() {
        let (conn, mut tela) = tela();
        assert_eq!(
            tela.tratar_tecla(&conn, tecla(KeyCode::Char('q'))),
            Efeito::NaoTratada
        );
        assert_eq!(
            tela.tratar_tecla(&conn, tecla(KeyCode::Esc)),
            Efeito::Voltar
        );
    }
}
