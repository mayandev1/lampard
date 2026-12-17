//! Desenho das telas. Funções puras: recebem o [`App`] e só leem.

mod categorias;
mod dashboard;
mod janelas;
mod relatorios;
mod transacoes;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use super::app::{App, Aviso, Foco, ItemMenu};
use super::categorias::{Modo as ModoCategorias, Painel};
use super::estilo;
use super::relatorios::Modo as ModoRelatorios;
use super::transacoes::Modo;

/// Abaixo deste tamanho o layout não cabe; mostra-se um aviso.
pub const LARGURA_MINIMA: u16 = 64;
pub const ALTURA_MINIMA: u16 = 18;
const LARGURA_MENU: u16 = 20;

/// Desenha a tela inteira.
pub fn desenhar(frame: &mut Frame, app: &App) {
    let area = frame.area();
    if area.width < LARGURA_MINIMA || area.height < ALTURA_MINIMA {
        desenhar_terminal_pequeno(frame, area);
        return;
    }

    let [corpo, rodape] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    let [menu, conteudo] =
        Layout::horizontal([Constraint::Length(LARGURA_MENU), Constraint::Fill(1)]).areas(corpo);

    desenhar_menu(frame, menu, app);
    match app.item() {
        ItemMenu::Dashboard => dashboard::desenhar(frame, conteudo, app),
        ItemMenu::Transacoes => transacoes::desenhar(frame, conteudo, app),
        ItemMenu::Categorias => categorias::desenhar(frame, conteudo, app),
        ItemMenu::Relatorios => relatorios::desenhar(frame, conteudo, app),
        ItemMenu::Sair => desenhar_texto(
            frame,
            conteudo,
            "Sair",
            vec![Line::from("Pressione Enter para sair do Lampard.")],
        ),
        item => desenhar_em_construcao(frame, conteudo, item),
    }
    desenhar_rodape(frame, rodape, app);
    if app.ajuda_aberta {
        desenhar_ajuda(frame, area, app.item());
    }
}

fn desenhar_menu(frame: &mut Frame, area: Rect, app: &App) {
    let focado = app.foco == Foco::Menu;
    let linhas: Vec<Line> = ItemMenu::TODOS
        .iter()
        .enumerate()
        .map(|(i, item)| {
            if i == app.selecionado {
                // Com o foco no conteúdo, o item atual fica só em negrito.
                let estilo_item = if focado {
                    estilo::SELECIONADO
                } else {
                    estilo::TITULO
                };
                Line::styled(format!("▶ {} {}", i + 1, item.nome()), estilo_item)
            } else {
                Line::from(format!("  {} {}", i + 1, item.nome()))
            }
        })
        .collect();
    let bloco = Block::bordered()
        .border_style(estilo::borda(focado))
        .title(Span::styled(" Lampard ", estilo::TITULO));
    frame.render_widget(Paragraph::new(linhas).block(bloco), area);
}

fn desenhar_rodape(frame: &mut Frame, area: Rect, app: &App) {
    let linha = match &app.aviso {
        Some(Aviso::Erro(texto)) => Line::styled(format!(" {texto}"), estilo::ERRO),
        Some(Aviso::Info(texto)) => Line::styled(format!(" {texto}"), estilo::INFO),
        None => Line::styled(format!(" {}", atalhos(app).join(" · ")), estilo::SUAVE),
    };
    frame.render_widget(linha, area);
}

/// Atalhos do rodapé, conforme a tela e o foco.
fn atalhos(app: &App) -> Vec<&'static str> {
    if app.ajuda_aberta {
        return vec!["? ou Esc fechar a ajuda"];
    }
    if app.foco == Foco::Conteudo && app.item() == ItemMenu::Transacoes {
        return match app.transacoes.modo {
            Modo::Normal => vec![
                "↑↓ mover",
                "←→ mês",
                "t período",
                "f tipo",
                "/ buscar",
                "Enter categoria",
                "Esc menu",
            ],
            Modo::Buscando => vec!["digite para filtrar", "Enter concluir", "Esc limpar"],
            Modo::EscolhendoCategoria { .. } => {
                vec!["↑↓ escolher", "Enter confirmar", "Esc cancelar"]
            }
        };
    }
    if app.foco == Foco::Conteudo && app.item() == ItemMenu::Categorias {
        let tela = &app.categorias;
        return match (&tela.modo, tela.painel) {
            (ModoCategorias::Normal, Painel::Categorias) => vec![
                "↑↓ mover",
                "Tab regras",
                "n nova",
                "r renomear",
                "x excluir",
                "a aplicar regras",
                "Esc menu",
            ],
            (ModoCategorias::Normal, Painel::Regras) => vec![
                "↑↓ mover",
                "Tab categorias",
                "n nova",
                "e editar",
                "espaço ativar",
                "x excluir",
                "a aplicar",
                "Esc menu",
            ],
            (ModoCategorias::NovaCategoria { .. }, _) => {
                vec!["digite o nome", "←→ tipo", "Enter salvar", "Esc cancelar"]
            }
            (ModoCategorias::Renomear { .. }, _) => {
                vec!["digite o nome", "Enter salvar", "Esc cancelar"]
            }
            (ModoCategorias::Regra { .. }, _) => vec![
                "digite a palavra-chave",
                "↑↓ prioridade",
                "Enter salvar",
                "Esc cancelar",
            ],
            (ModoCategorias::EscolherDestino { .. }, _) => {
                vec!["↑↓ escolher", "Enter continuar", "Esc cancelar"]
            }
            (ModoCategorias::Confirmar(_), _) => vec!["s confirmar", "n ou Esc cancelar"],
        };
    }
    if app.foco == Foco::Conteudo && app.item() == ItemMenu::Relatorios {
        return match app.relatorios.modo {
            ModoRelatorios::Normal => vec![
                "↑↓ rolar",
                "Tab relatório",
                "←→ período",
                "p mês/ano/tudo",
                "d detalhes",
                "e exportar",
                "Esc menu",
            ],
            ModoRelatorios::Exportar { .. } => vec![
                "digite o caminho",
                "←→ formato",
                "Enter exportar",
                "Esc cancelar",
            ],
            ModoRelatorios::ConfirmarSobrescrever { .. } => {
                vec!["s substituir", "n ou Esc voltar"]
            }
        };
    }
    let mut lista = vec!["↑↓ menu", "1-7 ir"];
    match app.item() {
        ItemMenu::Dashboard => lista.push("←→ mês"),
        ItemMenu::Transacoes | ItemMenu::Categorias | ItemMenu::Relatorios => {
            lista.push("Enter abrir");
        }
        ItemMenu::Sair => lista.push("Enter sair"),
        _ => {}
    }
    lista.extend(["? ajuda", "q sair"]);
    lista
}

/// Bloco com título e um texto com quebra de linha.
fn desenhar_texto(frame: &mut Frame, area: Rect, titulo: &str, linhas: Vec<Line>) {
    let bloco = Block::bordered().title(Span::styled(format!(" {titulo} "), estilo::TITULO));
    frame.render_widget(
        Paragraph::new(linhas)
            .block(bloco)
            .wrap(Wrap { trim: false }),
        area,
    );
}

/// Telas das próximas entregas: indica o comando equivalente da CLI.
fn desenhar_em_construcao(frame: &mut Frame, area: Rect, item: ItemMenu) {
    let comando = match item {
        ItemMenu::Importar => "lampard importar ARQUIVO",
        _ => "lampard banco info",
    };
    desenhar_texto(
        frame,
        area,
        item.nome(),
        vec![
            Line::from("Esta tela chega numa próxima versão."),
            Line::from(""),
            Line::from("Enquanto isso, use a linha de comando:"),
            Line::styled(format!("  {comando}"), estilo::TITULO),
        ],
    );
}

/// Ajuda com os atalhos gerais e os da tela atual.
fn desenhar_ajuda(frame: &mut Frame, area: Rect, item: ItemMenu) {
    type Secao = (&'static str, &'static [(&'static str, &'static str)]);
    let geral: Secao = (
        "Geral",
        &[
            ("↑ ↓  Tab", "mudar de tela no menu"),
            ("1 a 7", "ir direto a uma tela"),
            ("Enter  Esc", "entrar na tela / voltar ao menu"),
            ("q  Ctrl+C", "sair do Lampard"),
        ],
    );
    let da_tela: Option<Secao> = match item {
        ItemMenu::Dashboard => Some(("Dashboard", &[("← →", "mês anterior / seguinte")])),
        ItemMenu::Transacoes => Some((
            "Transações",
            &[
                ("↑↓ PgUp PgDn", "mover na lista"),
                ("← →", "mês anterior / seguinte"),
                ("t   f", "todo o período / filtrar por tipo"),
                ("/", "buscar na descrição"),
                ("Enter", "mudar a categoria"),
            ],
        )),
        ItemMenu::Categorias => Some((
            "Categorias e regras",
            &[
                ("Tab  ← →", "alternar entre categorias e regras"),
                ("n  r  x", "categoria: nova / renomear / excluir"),
                ("n  e  x", "regra: nova / editar / excluir"),
                ("espaço", "ativar ou desativar a regra"),
                ("a", "reaplicar as regras às transações"),
            ],
        )),
        ItemMenu::Relatorios => Some((
            "Relatórios",
            &[
                ("↑↓ PgUp PgDn", "rolar o texto"),
                ("Tab", "próximo relatório (Shift+Tab volta)"),
                ("← →  p", "mudar o período / mês, ano ou tudo"),
                ("d", "mostrar ou ocultar a lista de transações"),
                ("e", "exportar em PDF, CSV ou JSON"),
            ],
        )),
        _ => None,
    };
    let secoes: Vec<Secao> = std::iter::once(geral).chain(da_tela).collect();
    let mut linhas = Vec::new();
    for (titulo, atalhos) in secoes {
        linhas.push(Line::styled(format!(" {titulo}"), estilo::TITULO));
        linhas.extend(atalhos.iter().map(|(teclas, acao)| {
            Line::from(vec![
                Span::styled(format!("  {teclas:<14}"), estilo::BARRA),
                Span::raw(*acao),
            ])
        }));
    }
    let caixa = centralizar(area, 58, linhas.len() as u16 + 2);
    frame.render_widget(Clear, caixa);
    let bloco = Block::bordered()
        .border_style(estilo::borda(true))
        .title(Span::styled(" Atalhos ", estilo::TITULO));
    frame.render_widget(Paragraph::new(linhas).block(bloco), caixa);
}

fn desenhar_terminal_pequeno(frame: &mut Frame, area: Rect) {
    let texto = vec![
        Line::styled("Terminal muito pequeno.", estilo::ERRO),
        Line::from(format!(
            "Atual {}x{}; mínimo {LARGURA_MINIMA}x{ALTURA_MINIMA}.",
            area.width, area.height
        )),
        Line::from("Aumente a janela ou pressione q para sair."),
    ];
    frame.render_widget(Paragraph::new(texto).wrap(Wrap { trim: true }), area);
}

/// Retângulo de `largura` x `altura` no centro de `area` (limitado a ela).
fn centralizar(area: Rect, largura: u16, altura: u16) -> Rect {
    let largura = largura.min(area.width);
    let altura = altura.min(area.height);
    Rect {
        x: area.x + (area.width - largura) / 2,
        y: area.y + (area.height - altura) / 2,
        width: largura,
        height: altura,
    }
}

#[cfg(test)]
pub(crate) mod testes {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::KeyCode;

    use super::*;
    use crate::banco::abrir_em_memoria;
    use crate::tui::app::testes::{app_com_dados, tecla};

    /// Desenha num terminal em memória e devolve o texto, linha a linha.
    pub(crate) fn texto_da_tela(app: &App, largura: u16, altura: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(largura, altura)).unwrap();
        terminal.draw(|frame| desenhar(frame, app)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .chunks(largura as usize)
            .map(|linha| linha.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn menu_mostra_todos_os_itens_e_o_destaque() {
        let app = app_com_dados();
        let tela = texto_da_tela(&app, 100, 30);
        for item in ItemMenu::TODOS {
            assert!(tela.contains(item.nome()), "falta {}:\n{tela}", item.nome());
        }
        assert!(tela.contains("▶ 1 Dashboard"));
        assert!(tela.contains("←→ mês"));
    }

    #[test]
    fn telas_futuras_indicam_o_comando_da_cli() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('2')));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("próxima versão"), "{tela}");
        assert!(tela.contains("lampard importar ARQUIVO"));
        assert!(!tela.contains("←→ mês"), "atalho do dashboard fora dele");
    }

    #[test]
    fn ajuda_aparece_por_cima() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('?')));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("Atalhos"), "{tela}");
        assert!(tela.contains("sair do Lampard"));
    }

    #[test]
    fn terminal_pequeno_mostra_aviso() {
        let app = App::novo(abrir_em_memoria().unwrap()).unwrap();
        let tela = texto_da_tela(&app, 40, 10);
        assert!(tela.contains("Terminal muito pequeno"), "{tela}");
        assert!(tela.contains("40x10"));
    }

    #[test]
    fn tamanho_minimo_desenha_sem_aviso() {
        let app = app_com_dados();
        let tela = texto_da_tela(&app, LARGURA_MINIMA, ALTURA_MINIMA);
        assert!(!tela.contains("Terminal muito pequeno"), "{tela}");
        assert!(tela.contains("Dashboard"));
    }

    #[test]
    fn mensagem_de_erro_substitui_os_atalhos() {
        let mut app = app_com_dados();
        app.aviso = Some(Aviso::Erro("algo falhou".into()));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("algo falhou"));
        assert!(!tela.contains("? ajuda"));
    }
}
