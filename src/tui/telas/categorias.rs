//! Tela de Categorias e regras: dois painéis e as janelas de cada ação.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, HighlightSpacing, Paragraph, Row, Table, TableState, Wrap};

use super::janelas::{self, Campo};
use crate::modelos::TipoTransacao;
use crate::tui::app::{App, Foco};
use crate::tui::categorias::{Confirmacao, Modo, Painel, TelaCategorias, contar};
use crate::tui::estilo;

/// Abaixo desta largura, os painéis ficam um em cima do outro.
const LARGURA_LADO_A_LADO: u16 = 70;

pub fn desenhar(frame: &mut Frame, area: Rect, app: &App) {
    let tela = &app.categorias;
    let focado = app.foco == Foco::Conteudo;
    let [esquerda, direita] = if area.width >= LARGURA_LADO_A_LADO {
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area)
    } else {
        Layout::vertical([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(area)
    };
    desenhar_categorias(frame, esquerda, tela, focado);
    desenhar_regras(frame, direita, tela, focado);
    desenhar_janela(frame, area, tela);
}

/// Estilo e marcador da linha selecionada de um painel.
fn destaque(focado: bool, painel_ativo: bool) -> (Style, &'static str) {
    match (focado, painel_ativo) {
        (true, true) => (estilo::SELECIONADO, "▶ "),
        // Painel inativo: a linha continua indicada, sem o realce forte.
        (true, false) => (estilo::TITULO, "▶ "),
        (false, _) => (Style::new(), "  "),
    }
}

fn desenhar_categorias(frame: &mut Frame, area: Rect, tela: &TelaCategorias, focado: bool) {
    let ativo = tela.painel == Painel::Categorias;
    let bloco = Block::bordered()
        .border_style(estilo::borda(focado && ativo))
        .title(Span::styled(
            format!(" Categorias ({}) ", tela.categorias.len()),
            estilo::TITULO,
        ));
    if tela.categorias.is_empty() {
        let texto = Paragraph::new(Line::styled(
            "Nenhuma categoria. Pressione n para criar.",
            estilo::SUAVE,
        ))
        .block(bloco)
        .wrap(Wrap { trim: false });
        frame.render_widget(texto, area);
        return;
    }

    let cabecalho = Row::new(vec![
        Cell::from("Categoria"),
        Cell::from("Tipo"),
        Cell::from(Line::from("Trans.").right_aligned()),
        Cell::from(Line::from("Regras").right_aligned()),
    ])
    .style(estilo::TITULO);
    let linhas = tela.categorias.iter().map(|c| {
        let tipo = c.categoria.tipo;
        Row::new(vec![
            Cell::from(c.categoria.nome.as_str()),
            Cell::from(Span::styled(tipo.como_texto(), estilo::do_tipo(tipo))),
            Cell::from(Line::from(c.transacoes.to_string()).right_aligned()),
            Cell::from(Line::from(c.regras.to_string()).right_aligned()),
        ])
    });
    let (estilo_linha, marcador) = destaque(focado, ativo);
    let tabela = Table::new(
        linhas,
        [
            Constraint::Fill(1),
            Constraint::Length(7),
            Constraint::Length(6),
            Constraint::Length(6),
        ],
    )
    .header(cabecalho)
    .block(bloco)
    .row_highlight_style(estilo_linha)
    .highlight_symbol(marcador)
    .highlight_spacing(HighlightSpacing::Always);
    let mut estado = TableState::default().with_selected(Some(tela.selecionada));
    frame.render_stateful_widget(tabela, area, &mut estado);
}

fn desenhar_regras(frame: &mut Frame, area: Rect, tela: &TelaCategorias, focado: bool) {
    let ativo = tela.painel == Painel::Regras;
    let regras = tela.regras_da_atual();
    let titulo = match tela.atual() {
        Some(c) => format!(" Regras de {} ({}) ", c.categoria.nome, regras.len()),
        None => " Regras ".to_string(),
    };
    let bloco = Block::bordered()
        .border_style(estilo::borda(focado && ativo))
        .title(Span::styled(titulo, estilo::TITULO));
    if regras.is_empty() {
        let dica = if tela.atual().is_some() {
            "Nenhuma regra. Com este painel ativo (Tab), n cria uma."
        } else {
            "Crie uma categoria primeiro."
        };
        frame.render_widget(
            Paragraph::new(Line::styled(dica, estilo::SUAVE))
                .block(bloco)
                .wrap(Wrap { trim: false }),
            area,
        );
        return;
    }

    let cabecalho = Row::new(vec![
        Cell::from("Palavra-chave"),
        Cell::from(Line::from("Prior.").right_aligned()),
        Cell::from("Ativa"),
    ])
    .style(estilo::TITULO);
    let linhas = regras.iter().map(|r| {
        let linha = Row::new(vec![
            Cell::from(r.palavra_chave.as_str()),
            Cell::from(Line::from(r.prioridade.to_string()).right_aligned()),
            Cell::from(if r.ativa { "sim" } else { "não" }),
        ]);
        // Regras desativadas ficam apagadas, além do "não".
        if r.ativa {
            linha
        } else {
            linha.style(estilo::SUAVE)
        }
    });
    let (estilo_linha, marcador) = if focado && ativo {
        (estilo::SELECIONADO, "▶ ")
    } else {
        (Style::new(), "  ")
    };
    let tabela = Table::new(
        linhas,
        [
            Constraint::Fill(1),
            Constraint::Length(6),
            Constraint::Length(5),
        ],
    )
    .header(cabecalho)
    .block(bloco)
    .row_highlight_style(estilo_linha)
    .highlight_symbol(marcador)
    .highlight_spacing(HighlightSpacing::Always);
    let mut estado = TableState::default().with_selected(Some(tela.regra_selecionada));
    frame.render_stateful_widget(tabela, area, &mut estado);
}

/// Formulários, escolha de destino e confirmações, conforme o modo.
fn desenhar_janela(frame: &mut Frame, area: Rect, tela: &TelaCategorias) {
    let nome_atual = tela
        .atual()
        .map(|c| c.categoria.nome.as_str())
        .unwrap_or_default();
    match &tela.modo {
        Modo::Normal => {}
        Modo::NovaCategoria { nome, tipo } => {
            let tipo = match tipo {
                TipoTransacao::Receita => "◀ receita ▶",
                TipoTransacao::Despesa => "◀ despesa ▶",
            };
            janelas::formulario(
                frame,
                area,
                "Nova categoria",
                "salvar",
                &[
                    Campo {
                        rotulo: "Nome",
                        valor: nome.clone(),
                        editavel: true,
                        dica: "até 60 caracteres",
                    },
                    Campo {
                        rotulo: "Tipo",
                        valor: tipo.into(),
                        editavel: false,
                        dica: "← → muda o tipo",
                    },
                ],
            );
        }
        Modo::Renomear { nome, .. } => janelas::formulario(
            frame,
            area,
            "Renomear categoria",
            "salvar",
            &[Campo {
                rotulo: "Nome",
                valor: nome.clone(),
                editavel: true,
                dica: "as transações continuam nesta categoria",
            }],
        ),
        Modo::Regra {
            id,
            palavra,
            prioridade,
        } => {
            let titulo = match id {
                None => format!("Nova regra em {nome_atual}"),
                Some(_) => format!("Editar regra de {nome_atual}"),
            };
            janelas::formulario(
                frame,
                area,
                &titulo,
                "salvar",
                &[
                    Campo {
                        rotulo: "Palavra-chave",
                        valor: palavra.clone(),
                        editavel: true,
                        dica: "palavra inteira; ignora acentos e maiúsculas",
                    },
                    Campo {
                        rotulo: "Prioridade",
                        valor: prioridade.to_string(),
                        editavel: false,
                        dica: "↑ ↓ muda; a maior vence quando várias casam",
                    },
                ],
            );
        }
        Modo::EscolherDestino {
            opcoes,
            selecionada,
        } => {
            let transacoes = tela.atual().map_or(0, |c| c.transacoes) as usize;
            let contexto = Line::from(vec![
                Span::raw(format!(
                    "Para onde vão {} de ",
                    contar(transacoes, "transação", "transações")
                )),
                Span::styled(format!("\"{nome_atual}\""), estilo::TITULO),
                Span::raw("?"),
            ]);
            janelas::escolha(
                frame,
                area,
                "Excluir categoria",
                contexto,
                opcoes.iter().map(|c| c.nome.clone()).collect(),
                *selecionada,
                "Enter continuar · Esc cancelar",
            );
        }
        Modo::Confirmar(confirmacao) => {
            let (titulo, linhas) = textos_confirmacao(confirmacao);
            janelas::confirmacao(frame, area, titulo, linhas);
        }
    }
}

fn textos_confirmacao(confirmacao: &Confirmacao) -> (&'static str, Vec<Line<'static>>) {
    let irreversivel = Line::styled("Esta ação não pode ser desfeita.", estilo::ALERTA);
    match confirmacao {
        Confirmacao::ExcluirCategoria {
            nome,
            destino,
            transacoes,
            regras,
            ..
        } => {
            let mut linhas = vec![Line::from(format!("Excluir a categoria \"{nome}\"?"))];
            let regras = contar(*regras as usize, "regra", "regras");
            match destino {
                Some(d) => linhas.push(Line::from(format!(
                    "{} e {regras} serão movidas para \"{}\".",
                    contar(*transacoes as usize, "transação", "transações"),
                    d.nome
                ))),
                None if !regras.starts_with('0') => {
                    linhas.push(Line::from(format!("Suas {regras} também serão excluídas.")));
                }
                None => {}
            }
            linhas.push(irreversivel);
            ("Excluir categoria", linhas)
        }
        Confirmacao::ExcluirRegra { palavra, .. } => (
            "Excluir regra",
            vec![
                Line::from(format!("Excluir a regra \"{palavra}\"?")),
                Line::from("Transações já categorizadas não mudam."),
                irreversivel,
            ],
        ),
        Confirmacao::AplicarRegras => (
            "Aplicar regras",
            vec![
                Line::from("Reaplicar as regras ativas a todas as transações?"),
                Line::from("Categorias escolhidas manualmente (*) são preservadas;"),
                Line::from("as demais podem mudar de categoria."),
            ],
        ),
    }
}

#[cfg(test)]
mod testes {
    use ratatui::crossterm::event::KeyCode;

    use crate::modelos::TipoTransacao;
    use crate::tui::app::testes::{app_com_dados, tecla};
    use crate::tui::app::{App, Foco, ItemMenu};
    use crate::tui::telas::testes::texto_da_tela;

    /// App na tela de Categorias, focada, com a categoria indicada selecionada.
    fn app_em(nome: &str, tipo: TipoTransacao) -> App {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('4')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        assert_eq!(
            (app.item(), app.foco),
            (ItemMenu::Categorias, Foco::Conteudo)
        );
        let tela = &mut app.categorias;
        tela.selecionada = tela
            .categorias
            .iter()
            .position(|c| c.categoria.nome == nome && c.categoria.tipo == tipo)
            .unwrap();
        app
    }

    fn teclas(app: &mut App, codes: &[KeyCode]) {
        for code in codes {
            app.tratar_tecla(tecla(*code));
        }
    }

    #[test]
    fn paineis_lado_a_lado_com_uso_e_regras() {
        let app = app_em("Moradia", TipoTransacao::Despesa);
        let tela = texto_da_tela(&app, 120, 30);
        for esperado in [
            "Categorias (15)",
            "Regras de Moradia",
            "Trans.",
            "▶ Moradia",
            "aluguel",
            "Palavra-chave",
            "Tab regras",
        ] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }
    }

    #[test]
    fn terminal_estreito_empilha_os_paineis() {
        let app = app_em("Moradia", TipoTransacao::Despesa);
        let tela = texto_da_tela(&app, 80, 24);
        let linha_de = |texto: &str| tela.lines().position(|l| l.contains(texto)).unwrap();
        assert!(
            linha_de("Regras de Moradia") > linha_de("Categorias (15)"),
            "{tela}"
        );
    }

    #[test]
    fn formulario_de_nova_categoria() {
        let mut app = app_em("Lazer", TipoTransacao::Despesa);
        teclas(&mut app, &[KeyCode::Char('n'), KeyCode::Char('P')]);
        let tela = texto_da_tela(&app, 120, 30);
        for esperado in ["Nova categoria", "Nome", "◀ despesa ▶", "Enter salvar"] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }
    }

    #[test]
    fn formulario_de_regra_e_regra_desativada() {
        let mut app = app_em("Moradia", TipoTransacao::Despesa);
        teclas(&mut app, &[KeyCode::Tab, KeyCode::Char(' ')]);
        let tela = texto_da_tela(&app, 120, 30);
        assert!(tela.contains("não"), "regra desativada:\n{tela}");
        assert!(tela.contains("desativada"), "aviso no rodapé");

        teclas(&mut app, &[KeyCode::Char('e')]);
        let tela = texto_da_tela(&app, 120, 30);
        for esperado in ["Editar regra de Moradia", "Palavra-chave", "Prioridade"] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }
    }

    #[test]
    fn exclusao_pede_destino_e_confirmacao() {
        let mut app = app_em("Moradia", TipoTransacao::Despesa);
        teclas(&mut app, &[KeyCode::Char('x')]);
        let tela = texto_da_tela(&app, 120, 30);
        assert!(tela.contains("Para onde vão 1 transação"), "{tela}");
        assert!(tela.contains("▶ Outros"));

        teclas(&mut app, &[KeyCode::Enter]);
        let tela = texto_da_tela(&app, 120, 30);
        for esperado in [
            "Excluir a categoria \"Moradia\"?",
            "serão movidas para \"Outros\"",
            "não pode ser desfeita",
            "s confirmar",
        ] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }

        teclas(&mut app, &[KeyCode::Char('s')]);
        let tela = texto_da_tela(&app, 120, 30);
        assert!(tela.contains("Categorias (14)"), "{tela}");
        assert!(tela.contains("excluída"));
    }

    #[test]
    fn confirmacao_de_aplicar_regras() {
        let mut app = app_em("Moradia", TipoTransacao::Despesa);
        teclas(&mut app, &[KeyCode::Char('a')]);
        let tela = texto_da_tela(&app, 120, 30);
        assert!(tela.contains("Aplicar regras"), "{tela}");
        assert!(tela.contains("manualmente (*) são preservadas"));
    }

    #[test]
    fn renomear_aparece_nas_outras_telas() {
        let mut app = app_em("Moradia", TipoTransacao::Despesa);
        teclas(&mut app, &[KeyCode::Char('r')]);
        for _ in 0.."Moradia".len() {
            teclas(&mut app, &[KeyCode::Backspace]);
        }
        for c in "Casa".chars() {
            teclas(&mut app, &[KeyCode::Char(c)]);
        }
        teclas(&mut app, &[KeyCode::Enter, KeyCode::Char('1')]);
        let tela = texto_da_tela(&app, 120, 30);
        assert!(tela.contains("Casa"), "dashboard atualizado:\n{tela}");
        assert!(!tela.contains("Moradia"));
    }
}
