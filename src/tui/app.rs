//! Estado da TUI e tratamento de teclas.
//!
//! Nada aqui desenha na tela: as telas só leem o [`App`]. Assim a navegação
//! pode ser testada sem um terminal de verdade.
//!
//! O foco fica no menu ou no conteúdo. No menu, as setas trocam de tela;
//! Enter entra numa tela que tem lista própria (ex.: Transações) e Esc volta.

use chrono::{Datelike, Local, Months};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rusqlite::Connection;

use super::categorias::TelaCategorias;
use super::configuracoes::TelaConfiguracoes;
use super::importar::TelaImportar;
use super::relatorios::TelaRelatorios;
use super::transacoes::TelaTransacoes;
use crate::banco::{
    self,
    transacoes::{self, Filtro},
};
use crate::erro::{Erro, Resultado};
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

    /// Telas com conteúdo navegável, que recebem o foco com Enter.
    pub fn tem_conteudo(self) -> bool {
        !matches!(self, Self::Dashboard | Self::Sair)
    }
}

/// Onde as teclas são aplicadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foco {
    Menu,
    Conteudo,
}

/// Aviso no rodapé, mostrado até a próxima tecla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aviso {
    Info(String),
    Erro(String),
}

/// Resultado de uma tecla tratada por uma tela.
#[derive(Debug, PartialEq, Eq)]
pub enum Efeito {
    /// A tela tratou a tecla; nada mais a fazer.
    Nenhum,
    /// A tela não usa essa tecla; vale o atalho global (q, ?, 1-7).
    NaoTratada,
    /// Devolver o foco ao menu.
    Voltar,
    Aviso(Aviso),
    /// Algo foi gravado no banco: as outras telas precisam ser recarregadas.
    DadosAlterados(String),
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
    pub foco: Foco,
    /// Mês exibido no dashboard.
    pub periodo: Periodo,
    pub dashboard: Dashboard,
    pub transacoes: TelaTransacoes,
    pub categorias: TelaCategorias,
    pub relatorios: TelaRelatorios,
    pub importar: TelaImportar,
    pub configuracoes: TelaConfiguracoes,
    /// O banco não tem nenhuma transação (primeiro uso).
    pub banco_vazio: bool,
    pub ajuda_aberta: bool,
    pub aviso: Option<Aviso>,
    /// Último `PRAGMA data_version` visto, para notar gravações feitas por
    /// outro processo (ex.: `lampard importar` em outro terminal).
    versao_dados: i64,
    pub sair: bool,
}

impl App {
    /// Carrega o estado inicial. Dashboard e Transações abrem no mês da
    /// transação mais recente (mesma regra do relatório de comparação), para
    /// não começar num mês vazio; sem transações, no mês atual.
    pub fn novo(conn: Connection) -> Resultado<Self> {
        let ultimo_mes = mes_mais_recente(&conn)?;
        let periodo = match ultimo_mes {
            Some(mes) => mes,
            None => {
                let hoje = Local::now().date_naive();
                Periodo::mes(hoje.year(), hoje.month())?
            }
        };
        let dashboard = carregar_dashboard(&conn, periodo)?;
        let transacoes = TelaTransacoes::nova(&conn, periodo)?;
        let categorias = TelaCategorias::nova(&conn)?;
        let relatorios = TelaRelatorios::nova(&conn, periodo);
        let importar = TelaImportar::nova(&conn)?;
        let configuracoes = TelaConfiguracoes::nova(&conn)?;
        let versao_dados = banco::versao_dados(&conn)?;
        Ok(Self {
            conn,
            selecionado: 0,
            foco: Foco::Menu,
            periodo,
            dashboard,
            transacoes,
            categorias,
            relatorios,
            importar,
            configuracoes,
            banco_vazio: ultimo_mes.is_none(),
            ajuda_aberta: false,
            aviso: None,
            versao_dados,
            sair: false,
        })
    }

    /// Item do menu destacado.
    pub fn item(&self) -> ItemMenu {
        ItemMenu::TODOS[self.selecionado]
    }

    /// Atualiza o estado conforme a tecla pressionada.
    pub fn tratar_tecla(&mut self, tecla: KeyEvent) {
        self.aviso = None;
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

        if self.foco == Foco::Conteudo {
            let efeito = match self.item() {
                ItemMenu::Transacoes => self.transacoes.tratar_tecla(&self.conn, tecla),
                ItemMenu::Categorias => self.categorias.tratar_tecla(&mut self.conn, tecla),
                ItemMenu::Relatorios => self.relatorios.tratar_tecla(&self.conn, tecla),
                ItemMenu::Importar => self.importar.tratar_tecla(&mut self.conn, tecla),
                ItemMenu::Configuracoes => self.configuracoes.tratar_tecla(&self.conn, tecla),
                _ => Efeito::Voltar,
            };
            match efeito {
                Efeito::Nenhum => return,
                Efeito::NaoTratada => {}
                Efeito::Voltar => {
                    self.foco = Foco::Menu;
                    return;
                }
                Efeito::Aviso(aviso) => {
                    self.aviso = Some(aviso);
                    return;
                }
                Efeito::DadosAlterados(texto) => {
                    self.aviso = Some(Aviso::Info(texto));
                    self.recarregar_tudo();
                    return;
                }
            }
        }

        match tecla.code {
            KeyCode::Char('q') => self.sair = true,
            KeyCode::Char('?') => self.ajuda_aberta = true,
            KeyCode::Char(c @ '1'..='7') => {
                self.selecionado = c as usize - '1' as usize;
                self.foco = Foco::Menu;
            }
            _ if self.foco == Foco::Conteudo => {}
            KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => self.mover_selecao(-1),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => self.mover_selecao(1),
            KeyCode::Enter if self.item() == ItemMenu::Sair => self.sair = true,
            KeyCode::Enter if self.item().tem_conteudo() => self.foco = Foco::Conteudo,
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
        let resultado = mes_vizinho(self.periodo, para_frente)
            .and_then(|p| Ok((p, carregar_dashboard(&self.conn, p)?)));
        match resultado {
            Ok((periodo, dashboard)) => {
                self.periodo = periodo;
                self.dashboard = dashboard;
            }
            Err(erro) => {
                self.aviso = Some(Aviso::Erro(format!("não foi possível mudar o mês: {erro}")));
            }
        }
    }

    /// Depois de gravar algo, atualiza todas as telas: uma mudança feita
    /// numa delas (ex.: renomear categoria) aparece nas outras.
    fn recarregar_tudo(&mut self) {
        let resultado = self
            .sair_do_banco_vazio()
            .and_then(|()| carregar_dashboard(&self.conn, self.periodo))
            .map(|d| self.dashboard = d)
            .and_then(|()| self.transacoes.recarregar(&self.conn))
            .and_then(|()| self.categorias.recarregar(&self.conn))
            .and_then(|()| self.importar.recarregar(&self.conn))
            .and_then(|()| self.configuracoes.recarregar(&self.conn));
        self.relatorios.gerar(&self.conn);
        if let Err(erro) = resultado {
            self.aviso = Some(Aviso::Erro(format!(
                "não foi possível atualizar as telas: {erro}"
            )));
        }
    }

    /// Recarrega as telas se outro processo gravou no banco desde a última
    /// verificação. Com uma janela aberta (formulário, escolha, confirmação,
    /// prévia), espera ela fechar, para não trocar os dados no meio de uma
    /// ação. Devolve `true` se a tela precisa ser redesenhada.
    pub fn verificar_mudancas_externas(&mut self) -> bool {
        if self.janela_aberta() {
            return false;
        }
        match banco::versao_dados(&self.conn) {
            Ok(versao) if versao == self.versao_dados => false,
            Ok(versao) => {
                self.versao_dados = versao;
                self.aviso = Some(Aviso::Info("Dados atualizados por outro processo.".into()));
                // Em caso de erro, o aviso acima é trocado pelo erro.
                self.recarregar_tudo();
                true
            }
            Err(erro) => {
                let texto = format!("não foi possível verificar o banco: {erro}");
                let mudou = self.aviso.as_ref() != Some(&Aviso::Erro(texto.clone()));
                self.aviso = Some(Aviso::Erro(texto));
                mudou
            }
        }
    }

    /// Alguma tela está no meio de uma ação (fora do modo normal).
    fn janela_aberta(&self) -> bool {
        use super::{categorias, configuracoes, importar, relatorios, transacoes};
        self.transacoes.modo != transacoes::Modo::Normal
            || self.categorias.modo != categorias::Modo::Normal
            || self.relatorios.modo != relatorios::Modo::Normal
            || self.importar.modo != importar::Modo::Normal
            || self.configuracoes.modo != configuracoes::Modo::Normal
    }

    /// Na primeira importação, as telas abertas no mês atual (vazio) passam
    /// para o mês da transação mais recente, como ao abrir a TUI.
    fn sair_do_banco_vazio(&mut self) -> Resultado<()> {
        if !self.banco_vazio {
            return Ok(());
        }
        let Some(mes) = mes_mais_recente(&self.conn)? else {
            return Ok(());
        };
        self.banco_vazio = false;
        self.periodo = mes;
        self.transacoes = TelaTransacoes::nova(&self.conn, mes)?;
        self.relatorios = TelaRelatorios::nova(&self.conn, mes);
        Ok(())
    }
}

/// Mês da transação mais recente; `None` se o banco não tem transações.
fn mes_mais_recente(conn: &Connection) -> Resultado<Option<Periodo>> {
    let ultima = transacoes::listar(
        conn,
        &Filtro {
            limite: Some(1),
            ..Default::default()
        },
    )?;
    ultima
        .first()
        .map(|t| Periodo::mes(t.data.year(), t.data.month()))
        .transpose()
}

/// Mês anterior ou seguinte a `periodo` (que deve ser um mês inteiro).
pub(super) fn mes_vizinho(periodo: Periodo, para_frente: bool) -> Resultado<Periodo> {
    let um_mes = Months::new(1);
    let inicio = if para_frente {
        periodo.inicio.checked_add_months(um_mes)
    } else {
        periodo.inicio.checked_sub_months(um_mes)
    }
    .ok_or_else(|| Erro::Validacao("limite do calendário atingido".into()))?;
    Periodo::mes(inicio.year(), inicio.month())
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
        assert!(app.aviso.is_none());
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

    #[test]
    fn foco_entra_e_sai_da_tela_de_transacoes() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Enter));
        assert_eq!(app.foco, Foco::Menu, "Dashboard não recebe foco");

        app.tratar_tecla(tecla(KeyCode::Char('3')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        assert_eq!(app.foco, Foco::Conteudo);

        // No conteúdo, ↓ e Tab não mexem no menu.
        app.tratar_tecla(tecla(KeyCode::Down));
        app.tratar_tecla(tecla(KeyCode::Tab));
        assert_eq!(app.item(), ItemMenu::Transacoes);
        assert_eq!(app.transacoes.selecionada, 1);

        app.tratar_tecla(tecla(KeyCode::Esc));
        assert_eq!(app.foco, Foco::Menu);
        app.tratar_tecla(tecla(KeyCode::Down));
        assert_eq!(app.item(), ItemMenu::Categorias);
    }

    #[test]
    fn atalhos_globais_valem_no_conteudo_mas_nao_na_busca() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('3')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        app.tratar_tecla(tecla(KeyCode::Char('1')));
        assert_eq!((app.item(), app.foco), (ItemMenu::Dashboard, Foco::Menu));

        app.tratar_tecla(tecla(KeyCode::Char('3')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        app.tratar_tecla(tecla(KeyCode::Char('/')));
        for c in "q?1".chars() {
            app.tratar_tecla(tecla(KeyCode::Char(c)));
        }
        assert!(!app.sair && !app.ajuda_aberta);
        assert_eq!(app.transacoes.busca, "q?1");
        app.tratar_tecla(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.sair, "Ctrl+C sai mesmo durante a busca");
    }

    #[test]
    fn recategorizar_atualiza_o_dashboard() {
        let mut app = app_com_dados();
        let antes = app.dashboard.despesas_por_categoria.len();
        app.tratar_tecla(tecla(KeyCode::Char('3')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        app.tratar_tecla(tecla(KeyCode::Down)); // Uber *Viagem (Transporte)
        app.tratar_tecla(tecla(KeyCode::Enter));
        app.tratar_tecla(tecla(KeyCode::Up)); // Serviços
        app.tratar_tecla(tecla(KeyCode::Enter));

        assert!(matches!(&app.aviso, Some(Aviso::Info(t)) if t.contains("Serviços")));
        assert_eq!(app.foco, Foco::Conteudo, "continua na lista");
        let nomes: Vec<&str> = app
            .dashboard
            .despesas_por_categoria
            .iter()
            .map(|c| c.categoria.as_str())
            .collect();
        assert_eq!(nomes.len(), antes);
        assert!(nomes.contains(&"Serviços") && !nomes.contains(&"Transporte"));
    }

    /// TUI e "CLI" abertas no mesmo arquivo, como em dois terminais.
    fn app_e_outra_conexao() -> (crate::testes_util::PastaTemporaria, App, Connection) {
        let pasta = crate::testes_util::PastaTemporaria::nova();
        let caminho = pasta.caminho().join("lampard.db");
        let app = App::novo(banco::abrir(&caminho).unwrap()).unwrap();
        let outra = banco::abrir(&caminho).unwrap();
        (pasta, app, outra)
    }

    #[test]
    fn gravacao_de_outro_processo_recarrega_as_telas() {
        let (_pasta, mut app, outra) = app_e_outra_conexao();
        assert!(!app.verificar_mudancas_externas(), "nada mudou");
        let antes = app.categorias.categorias.len();

        banco::categorias::criar(&outra, "Pets", TipoTransacao::Despesa).unwrap();
        assert!(app.verificar_mudancas_externas());
        assert_eq!(app.categorias.categorias.len(), antes + 1);
        assert!(matches!(&app.aviso, Some(Aviso::Info(t)) if t.contains("outro processo")));
        assert!(!app.verificar_mudancas_externas(), "só avisa uma vez");
    }

    #[test]
    fn gravacao_da_propria_tui_nao_conta_como_externa() {
        let (_pasta, mut app, _outra) = app_e_outra_conexao();
        app.tratar_tecla(tecla(KeyCode::Char('4')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        app.tratar_tecla(tecla(KeyCode::Char('n')));
        for c in "Pets".chars() {
            app.tratar_tecla(tecla(KeyCode::Char(c)));
        }
        app.tratar_tecla(tecla(KeyCode::Enter));
        assert!(
            matches!(&app.aviso, Some(Aviso::Info(t)) if t.contains("Pets")),
            "{:?}",
            app.aviso
        );
        assert!(!app.verificar_mudancas_externas());
    }

    #[test]
    fn janela_aberta_adia_a_atualizacao() {
        let (_pasta, mut app, outra) = app_e_outra_conexao();
        // Abre o formulário de nova categoria e começa a digitar.
        app.tratar_tecla(tecla(KeyCode::Char('4')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        app.tratar_tecla(tecla(KeyCode::Char('n')));
        app.tratar_tecla(tecla(KeyCode::Char('X')));
        let antes = app.categorias.categorias.len();

        banco::categorias::criar(&outra, "Pets", TipoTransacao::Despesa).unwrap();
        assert!(!app.verificar_mudancas_externas(), "formulário aberto");
        assert_eq!(app.categorias.categorias.len(), antes);

        app.tratar_tecla(tecla(KeyCode::Esc));
        assert!(app.verificar_mudancas_externas(), "atualiza ao fechar");
        assert_eq!(app.categorias.categorias.len(), antes + 1);
    }

    #[test]
    fn importacao_por_fora_num_banco_vazio_leva_ao_mes_importado() {
        let (_pasta, mut app, mut outra) = app_e_outra_conexao();
        assert!(app.banco_vazio);
        let previa = crate::importadores::interpretar_csv_em_memoria(
            &outra,
            "Data;Descrição;Valor\n10/03/2025;Mercado;-50,00\n",
            &Default::default(),
        )
        .unwrap();
        crate::importadores::confirmar(&mut outra, &previa, false).unwrap();

        assert!(app.verificar_mudancas_externas());
        assert!(!app.banco_vazio);
        assert_eq!(app.periodo, Periodo::mes(2025, 3).unwrap());
        assert_eq!(app.dashboard.transacoes.len(), 1);
        assert_eq!(app.importar.historico.len(), 1);
    }

    #[test]
    fn gravacao_em_uma_tela_atualiza_o_relatorio() {
        let mut app = app_com_dados();
        let texto = |app: &App| {
            app.relatorios
                .linhas
                .iter()
                .map(|l| l.texto.clone())
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert!(texto(&app).contains("Moradia"));

        // Renomeia "Moradia" para "Casa" na tela de Categorias.
        app.tratar_tecla(tecla(KeyCode::Char('4')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        let tela = &mut app.categorias;
        tela.selecionada = tela
            .categorias
            .iter()
            .position(|c| c.categoria.nome == "Moradia")
            .unwrap();
        app.tratar_tecla(tecla(KeyCode::Char('r')));
        for _ in 0.."Moradia".len() {
            app.tratar_tecla(tecla(KeyCode::Backspace));
        }
        for c in "Casa".chars() {
            app.tratar_tecla(tecla(KeyCode::Char(c)));
        }
        app.tratar_tecla(tecla(KeyCode::Enter));

        assert!(texto(&app).contains("Casa"), "{}", texto(&app));
        assert!(!texto(&app).contains("Moradia"));
    }
}
