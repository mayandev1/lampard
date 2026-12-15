//! Estado da TUI e tratamento de teclas.
//!
//! Nada aqui desenha na tela: as telas só leem o [`App`]. Assim a navegação
//! pode ser testada sem um terminal de verdade.

use chrono::{Datelike, Local, Months, NaiveDate};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rusqlite::Connection;

use crate::banco::transacoes::{self, Filtro};
use crate::erro::Resultado;
use crate::modelos::{Periodo, TipoTransacao, Transacao};
use crate::processamento::{self, Resumo, TotalCategoria};

/// Itens do menu lateral, na ordem em que aparecem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemMenu {
    Dashboard,
    Importar,
    Transacoes,
    Categorias,
    Relatorios,
    Configuracoes,
    Sair,
}

impl ItemMenu {
    pub const TODOS: [Self; 7] = [
        Self::Dashboard,
        Self::Importar,
        Self::Transacoes,
        Self::Categorias,
        Self::Relatorios,
        Self::Configuracoes,
        Self::Sair,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Importar => "Importar",
            Self::Transacoes => "Transações",
            Self::Categorias => "Categorias",
            Self::Relatorios => "Relatórios",
            Self::Configuracoes => "Configurações",
            Self::Sair => "Sair",
        }
    }
}

/// Dados do dashboard para um mês.
#[derive(Debug)]
pub struct Dashboard {
    pub resumo: Resumo,
    /// Despesas por categoria, da maior para a menor.
    pub despesas_por_categoria: Vec<TotalCategoria>,
    /// Transações do mês, da mais recente para a mais antiga.
    pub transacoes: Vec<Transacao>,
}

/// Estado completo da TUI.
pub struct App {
    conn: Connection,
    /// Posição do item destacado em [`ItemMenu::TODOS`].
    pub selecionado: usize,
    /// Mês exibido no dashboard.
    pub periodo: Periodo,
    pub dashboard: Dashboard,
    /// O banco não tem nenhuma transação (primeiro uso).
    pub banco_vazio: bool,
    pub ajuda_aberta: bool,
    /// Aviso mostrado no rodapé até a próxima tecla.
    pub mensagem: Option<String>,
    pub sair: bool,
}

impl App {
    /// Carrega o estado inicial. O dashboard abre no mês da transação mais
    /// recente (mesma regra do relatório de comparação), para não começar
    /// num mês vazio; sem transações, abre no mês atual.
    pub fn novo(conn: Connection) -> Resultado<Self> {
        let ultima = transacoes::listar(
            &conn,
            &Filtro {
                limite: Some(1),
                ..Default::default()
            },
        )?;
        let referencia = ultima
            .first()
            .map(|t| t.data)
            .unwrap_or_else(|| Local::now().date_naive());
        let periodo = Periodo::mes(referencia.year(), referencia.month())?;
        let dashboard = carregar_dashboard(&conn, periodo)?;
        Ok(Self {
            conn,
            selecionado: 0,
            periodo,
            dashboard,
            banco_vazio: ultima.is_empty(),
            ajuda_aberta: false,
            mensagem: None,
            sair: false,
        })
    }

    /// Item do menu destacado.
    pub fn item(&self) -> ItemMenu {
        ItemMenu::TODOS[self.selecionado]
    }

    /// Atualiza o estado conforme a tecla pressionada.
    pub fn tratar_tecla(&mut self, tecla: KeyEvent) {
        self.mensagem = None;
        // No modo raw, Ctrl+C chega como tecla, não como sinal.
        if tecla.modifiers.contains(KeyModifiers::CONTROL) && tecla.code == KeyCode::Char('c') {
            self.sair = true;
            return;
        }
        if self.ajuda_aberta {
            match tecla.code {
                KeyCode::Char('q') => self.sair = true,
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?') => self.ajuda_aberta = false,
                _ => {}
            }
            return;
        }

        match tecla.code {
            KeyCode::Char('q') => self.sair = true,
            KeyCode::Char('?') => self.ajuda_aberta = true,
            KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => self.mover_selecao(-1),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => self.mover_selecao(1),
            KeyCode::Char(c @ '1'..='7') => {
                self.selecionado = c as usize - '1' as usize;
            }
            KeyCode::Enter if self.item() == ItemMenu::Sair => self.sair = true,
            KeyCode::Left | KeyCode::Char('h') if self.item() == ItemMenu::Dashboard => {
                self.mudar_mes(false);
            }
            KeyCode::Right | KeyCode::Char('l') if self.item() == ItemMenu::Dashboard => {
                self.mudar_mes(true);
            }
            _ => {}
        }
    }

    /// Move o destaque do menu, voltando ao início/fim nas pontas.
    fn mover_selecao(&mut self, passo: isize) {
        let total = ItemMenu::TODOS.len();
        self.selecionado = (self.selecionado + total).wrapping_add_signed(passo) % total;
    }

    /// Vai para o mês anterior ou seguinte. Se a leitura falhar, o mês atual
    /// é mantido e o erro aparece no rodapé.
    fn mudar_mes(&mut self, para_frente: bool) {
        let um_mes = Months::new(1);
        let inicio = self.periodo.inicio;
        let novo_inicio: Option<NaiveDate> = if para_frente {
            inicio.checked_add_months(um_mes)
        } else {
            inicio.checked_sub_months(um_mes)
        };
        let resultado = novo_inicio
            .ok_or_else(|| crate::Erro::Validacao("limite do calendário atingido".into()))
            .and_then(|d| Periodo::mes(d.year(), d.month()))
            .and_then(|p| Ok((p, carregar_dashboard(&self.conn, p)?)));
        match resultado {
            Ok((periodo, dashboard)) => {
                self.periodo = periodo;
                self.dashboard = dashboard;
            }
            Err(erro) => self.mensagem = Some(format!("não foi possível mudar o mês: {erro}")),
        }
    }
}

/// Lê as transações do mês e calcula o que o dashboard mostra, reaproveitando
/// o módulo de processamento (nenhum cálculo financeiro novo aqui).
fn carregar_dashboard(conn: &Connection, periodo: Periodo) -> Resultado<Dashboard> {
    let transacoes = transacoes::listar(
        conn,
        &Filtro {
            periodo: Some(periodo),
            ..Default::default()
        },
    )?;
    let resumo = processamento::resumir(&transacoes, Some(periodo), 0);
    let despesas_por_categoria = processamento::por_categoria(&transacoes)
        .into_iter()
        .filter(|c| c.tipo == TipoTransacao::Despesa)
        .collect();
    Ok(Dashboard {
        resumo,
        despesas_por_categoria,
        transacoes,
    })
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;
    use crate::banco::abrir_em_memoria;
    use crate::relatorios::testes::banco_com_dados;

    pub(crate) fn tecla(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    pub(crate) fn app_com_dados() -> App {
        App::novo(banco_com_dados()).unwrap()
    }

    #[test]
    fn abre_no_mes_da_transacao_mais_recente() {
        let app = app_com_dados();
        assert_eq!(app.periodo, Periodo::mes(2026, 12).unwrap());
        assert!(!app.banco_vazio);
        assert_eq!(app.item(), ItemMenu::Dashboard);
        let r = &app.dashboard.resumo;
        assert_eq!(r.total_receitas.to_string(), "6200.00");
        assert_eq!(r.total_despesas.to_string(), "1530.00");
        assert_eq!(app.dashboard.transacoes.len(), 4);
        assert_eq!(
            app.dashboard.transacoes[0].descricao, "Freelance Site",
            "mais recente primeiro"
        );
        assert!(
            app.dashboard
                .despesas_por_categoria
                .iter()
                .all(|c| c.tipo == TipoTransacao::Despesa)
        );
    }

    #[test]
    fn banco_vazio_abre_sem_erro() {
        let app = App::novo(abrir_em_memoria().unwrap()).unwrap();
        assert!(app.banco_vazio);
        assert!(app.dashboard.transacoes.is_empty());
    }

    #[test]
    fn navega_pelo_menu_com_voltas_nas_pontas() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Up));
        assert_eq!(app.item(), ItemMenu::Sair);
        app.tratar_tecla(tecla(KeyCode::Down));
        assert_eq!(app.item(), ItemMenu::Dashboard);
        app.tratar_tecla(tecla(KeyCode::Tab));
        app.tratar_tecla(tecla(KeyCode::Char('j')));
        assert_eq!(app.item(), ItemMenu::Transacoes);
        app.tratar_tecla(tecla(KeyCode::Char('5')));
        assert_eq!(app.item(), ItemMenu::Relatorios);
        app.tratar_tecla(tecla(KeyCode::Char('9')));
        assert_eq!(app.item(), ItemMenu::Relatorios, "número fora do menu");
        assert!(!app.sair);
    }

    #[test]
    fn formas_de_sair() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Enter));
        assert!(!app.sair, "Enter no Dashboard não sai");
        app.tratar_tecla(tecla(KeyCode::Char('7')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        assert!(app.sair);

        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('q')));
        assert!(app.sair);

        let mut app = app_com_dados();
        app.tratar_tecla(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.sair);

        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Esc));
        assert!(!app.sair, "Esc sozinho não fecha o programa");
    }

    #[test]
    fn muda_de_mes_e_recarrega() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Left));
        assert_eq!(app.periodo, Periodo::mes(2026, 11).unwrap());
        assert_eq!(app.dashboard.resumo.total_receitas.to_string(), "5000.00");
        assert_eq!(app.dashboard.resumo.total_despesas.to_string(), "400.00");

        app.tratar_tecla(tecla(KeyCode::Char('l')));
        app.tratar_tecla(tecla(KeyCode::Right));
        assert_eq!(app.periodo, Periodo::mes(2027, 1).unwrap(), "vira o ano");
        assert!(app.dashboard.transacoes.is_empty());
        assert!(app.mensagem.is_none());
    }

    #[test]
    fn setas_laterais_so_mudam_o_mes_no_dashboard() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('3')));
        app.tratar_tecla(tecla(KeyCode::Left));
        assert_eq!(app.periodo, Periodo::mes(2026, 12).unwrap());
    }

    #[test]
    fn ajuda_abre_fecha_e_bloqueia_navegacao() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('?')));
        assert!(app.ajuda_aberta);
        app.tratar_tecla(tecla(KeyCode::Down));
        assert_eq!(
            app.item(),
            ItemMenu::Dashboard,
            "ajuda aberta ignora o menu"
        );
        app.tratar_tecla(tecla(KeyCode::Esc));
        assert!(!app.ajuda_aberta);
        assert!(!app.sair);
    }
}
