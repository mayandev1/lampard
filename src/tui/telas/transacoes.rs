//! Tela de Transações: filtros, totais, lista rolável e escolha de categoria.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Cell, Clear, HighlightSpacing, List, ListItem, ListState, Paragraph, Row, Table,
    TableState, Wrap,
};

use super::centralizar;
use crate::modelos::dinheiro::formatar_brl;
use crate::modelos::{Categoria, TipoTransacao, Transacao};
use crate::tui::app::{App, Foco};
use crate::tui::estilo;
use crate::tui::transacoes::{Modo, TelaTransacoes};

const COL_DATA: u16 = 10;
const COL_CATEGORIA: u16 = 16;
const COL_VALOR: u16 = 14;
/// Marca de categoria escolhida pelo usuário (preservada na recategorização).
const MARCA_MANUAL: &str = " *";

pub fn desenhar(frame: &mut Frame, area: Rect, app: &App) {
    let tela = &app.transacoes;
    let focado = app.foco == Foco::Conteudo;
    let periodo = tela
        .periodo
        .map_or_else(|| "todo o período".to_string(), |p| p.descricao());
    let mut bloco = Block::bordered()
        .border_style(estilo::borda(focado))
        .title(Span::styled(
            format!(" Transações — {periodo} "),
            estilo::TITULO,
        ));
    if !tela.lista.is_empty() {
        bloco = bloco.title_bottom(
            Line::from(format!(
                " {} de {} ",
                tela.selecionada + 1,
                tela.lista.len()
            ))
            .right_aligned(),
        );
    }
    let interno = bloco.inner(area);
    frame.render_widget(bloco, area);

    let [filtros, totais, lista] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(interno);
    desenhar_filtros(frame, filtros, tela);
    desenhar_totais(frame, totais, tela);
    desenhar_lista(frame, lista, tela, focado);

    if let Modo::EscolhendoCategoria {
        opcoes,
        selecionada,
    } = &tela.modo
    {
        desenhar_escolha(frame, area, tela, opcoes, *selecionada);
    }
}

fn desenhar_filtros(frame: &mut Frame, area: Rect, tela: &TelaTransacoes) {
    let buscando = tela.modo == Modo::Buscando;
    let tipo = match tela.tipo {
        None => "todos",
        Some(TipoTransacao::Receita) => "receitas",
        Some(TipoTransacao::Despesa) => "despesas",
    };
    let rotulo_busca = if buscando {
        estilo::BARRA.patch(estilo::TITULO)
    } else {
        Style::new()
    };
    let mut linha = Line::from(vec![
        Span::raw("Tipo: "),
        Span::styled(tipo, estilo::TITULO),
        Span::raw(" · "),
        Span::styled("Busca: ", rotulo_busca),
    ]);
    // Posição do cursor de texto: logo após o que já foi digitado.
    let inicio_busca = linha.width() as u16;
    if tela.busca.is_empty() && !buscando {
        linha.push_span(Span::styled("—", estilo::SUAVE));
    } else {
        linha.push_span(Span::styled(tela.busca.as_str(), estilo::TITULO));
    }
    if tela.lista.iter().any(|t| t.categorizacao_manual) {
        linha.push_span(Span::styled(
            format!(" · {} = categoria manual", MARCA_MANUAL.trim()),
            estilo::SUAVE,
        ));
    }
    frame.render_widget(linha, area);

    if buscando {
        let largura_busca = Span::raw(tela.busca.as_str()).width() as u16;
        let x = (area.x + inicio_busca + largura_busca).min(area.right().saturating_sub(1));
        frame.set_cursor_position(Position::new(x, area.y));
    }
}

fn desenhar_totais(frame: &mut Frame, area: Rect, tela: &TelaTransacoes) {
    let r = &tela.resumo;
    let quantidade = match tela.lista.len() {
        1 => "1 transação".to_string(),
        n => format!("{n} transações"),
    };
    let estilo_saldo = if r.saldo.is_sign_negative() && !r.saldo.is_zero() {
        estilo::DESPESA
    } else {
        estilo::RECEITA
    };
    let linha = Line::from(vec![
        Span::raw(quantidade),
        Span::raw(" · receitas "),
        Span::styled(formatar_brl(r.total_receitas), estilo::RECEITA),
        Span::raw(" · despesas "),
        Span::styled(formatar_brl(r.total_despesas), estilo::DESPESA),
        Span::raw(" · saldo "),
        Span::styled(formatar_brl(r.saldo), estilo_saldo),
    ]);
    frame.render_widget(linha, area);
}

fn desenhar_lista(frame: &mut Frame, area: Rect, tela: &TelaTransacoes, focado: bool) {
    if tela.lista.is_empty() {
        let texto = if tela.busca.is_empty() && tela.tipo.is_none() {
            "Nenhuma transação neste período. Use ← → ou t para mudar o período."
        } else {
            "Nenhuma transação com esses filtros."
        };
        let area = area.inner(ratatui::layout::Margin::new(0, 1));
        frame.render_widget(
            Paragraph::new(Line::styled(texto, estilo::SUAVE)).wrap(Wrap { trim: false }),
            area,
        );
        return;
    }

    let cabecalho = Row::new(vec![
        Cell::from("Data"),
        Cell::from("Descrição"),
        Cell::from("Categoria"),
        Cell::from(Line::from("Valor").right_aligned()),
    ])
    .style(estilo::TITULO);
    let linhas = tela.lista.iter().map(|t| {
        Row::new(vec![
            Cell::from(t.data.format("%d/%m/%Y").to_string()),
            Cell::from(t.descricao.as_str()),
            Cell::from(nome_categoria(t)),
            Cell::from(
                Line::styled(formatar_brl(t.valor_com_sinal()), estilo::do_tipo(t.tipo))
                    .right_aligned(),
            ),
        ])
    });
    let larguras = [
        Constraint::Length(COL_DATA),
        Constraint::Fill(1),
        Constraint::Length(COL_CATEGORIA),
        Constraint::Length(COL_VALOR),
    ];
    // Sem foco, a linha selecionada não é destacada, mas o espaço do
    // marcador continua reservado para as colunas não "pularem".
    let (destaque, marcador) = if focado {
        (estilo::SELECIONADO, "▶ ")
    } else {
        (Style::new(), "  ")
    };
    let tabela = Table::new(linhas, larguras)
        .header(cabecalho)
        .row_highlight_style(destaque)
        .highlight_symbol(marcador)
        .highlight_spacing(HighlightSpacing::Always);
    // O Ratatui calcula a rolagem para manter a linha selecionada visível.
    let mut estado = TableState::default().with_selected(Some(tela.selecionada));
    frame.render_stateful_widget(tabela, area, &mut estado);
}

fn nome_categoria(t: &Transacao) -> String {
    let nome = t.categoria.as_deref().unwrap_or("Sem categoria");
    if t.categorizacao_manual {
        format!("{nome}{MARCA_MANUAL}")
    } else {
        nome.to_string()
    }
}

fn desenhar_escolha(
    frame: &mut Frame,
    area: Rect,
    tela: &TelaTransacoes,
    opcoes: &[Categoria],
    selecionada: usize,
) {
    let Some(transacao) = tela.atual() else {
        return;
    };
    let altura = (opcoes.len() as u16 + 4).min(area.height.saturating_sub(2));
    let caixa = centralizar(area, 46, altura);
    frame.render_widget(Clear, caixa);
    let bloco = Block::bordered()
        .border_style(estilo::borda(true))
        .title(Span::styled(" Mudar categoria ", estilo::TITULO))
        .title_bottom(Line::from(" Enter confirmar · Esc cancelar ").centered());
    let interno = bloco.inner(caixa);
    frame.render_widget(bloco, caixa);

    let [cabecalho, lista] =
        Layout::vertical([Constraint::Length(2), Constraint::Fill(1)]).areas(interno);
    frame.render_widget(
        Line::from(vec![
            Span::styled(transacao.descricao.as_str(), estilo::TITULO),
            Span::raw("  "),
            Span::styled(
                formatar_brl(transacao.valor_com_sinal()),
                estilo::do_tipo(transacao.tipo),
            ),
        ]),
        cabecalho,
    );

    let itens: Vec<ListItem> = opcoes
        .iter()
        .map(|c| {
            if Some(c.id) == transacao.categoria_id {
                ListItem::new(format!("{} (atual)", c.nome))
            } else {
                ListItem::new(c.nome.as_str())
            }
        })
        .collect();
    let mut estado = ListState::default().with_selected(Some(selecionada));
    frame.render_stateful_widget(
        List::new(itens)
            .highlight_style(estilo::SELECIONADO)
            .highlight_symbol("▶ ")
            .highlight_spacing(HighlightSpacing::Always),
        lista,
        &mut estado,
    );
}

#[cfg(test)]
mod testes {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::KeyCode;

    use super::desenhar_lista;
    use crate::tui::app::testes::{app_com_dados, tecla};
    use crate::tui::app::{App, Foco, ItemMenu};
    use crate::tui::telas::testes::texto_da_tela;

    /// App com a tela de Transações aberta e focada.
    fn app_em_transacoes() -> App {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('3')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        assert_eq!(
            (app.item(), app.foco),
            (ItemMenu::Transacoes, Foco::Conteudo)
        );
        app
    }

    #[test]
    fn lista_com_filtros_totais_e_posicao() {
        let app = app_em_transacoes();
        let tela = texto_da_tela(&app, 110, 30);
        for esperado in [
            "Transações — dezembro/2026",
            "Tipo: todos",
            "Busca: —",
            "4 transações · receitas R$ 6.200,00 · despesas R$ 1.530,00 · saldo R$ 4.670,00",
            "▶ 15/12/2026",
            "Uber *Viagem",
            "-R$ 1.500,00",
            "1 de 4",
            "Esc menu",
        ] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }
    }

    #[test]
    fn sem_foco_nao_ha_marcador_de_selecao() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('3')));
        let tela = texto_da_tela(&app, 110, 30);
        assert!(tela.contains("15/12/2026"), "{tela}");
        assert!(!tela.contains("▶ 15/12/2026"));
        assert!(tela.contains("Enter abrir"));
    }

    #[test]
    fn rolagem_mantem_a_selecao_visivel() {
        let mut app = app_em_transacoes();
        app.tratar_tecla(tecla(KeyCode::Char('t'))); // todo o período: 6
        app.tratar_tecla(tecla(KeyCode::End));
        // Área de 5 linhas: cabeçalho + 4 transações das 6.
        let mut terminal = Terminal::new(TestBackend::new(90, 5)).unwrap();
        terminal
            .draw(|f| desenhar_lista(f, f.area(), &app.transacoes, true))
            .unwrap();
        let tela: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(tela.contains("▶ 01/11/2026"), "{tela}");
        assert!(
            !tela.contains("15/12/2026"),
            "a mais recente rolou para fora"
        );
    }

    #[test]
    fn busca_mostra_o_texto_e_os_atalhos_de_edicao() {
        let mut app = app_em_transacoes();
        app.tratar_tecla(tecla(KeyCode::Char('/')));
        for c in "alug".chars() {
            app.tratar_tecla(tecla(KeyCode::Char(c)));
        }
        let tela = texto_da_tela(&app, 110, 30);
        assert!(tela.contains("Busca: alug"), "{tela}");
        assert!(tela.contains("1 transação ·"));
        assert!(tela.contains("Aluguel Apartamento"));
        assert!(tela.contains("Esc limpar"));

        for c in "zzz".chars() {
            app.tratar_tecla(tecla(KeyCode::Char(c)));
        }
        let tela = texto_da_tela(&app, 110, 30);
        assert!(
            tela.contains("Nenhuma transação com esses filtros"),
            "{tela}"
        );
    }

    #[test]
    fn janela_de_categoria_e_marca_manual() {
        let mut app = app_em_transacoes();
        app.tratar_tecla(tecla(KeyCode::Char('j'))); // Uber *Viagem
        app.tratar_tecla(tecla(KeyCode::Enter));
        let tela = texto_da_tela(&app, 110, 30);
        for esperado in [
            "Mudar categoria",
            "Transporte (atual)",
            "Lazer",
            "-R$ 30,00",
        ] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }
        assert!(
            !tela.contains("Investimentos"),
            "só categorias de despesa:\n{tela}"
        );

        app.tratar_tecla(tecla(KeyCode::Up));
        app.tratar_tecla(tecla(KeyCode::Enter));
        let tela = texto_da_tela(&app, 110, 30);
        assert!(tela.contains("agora é"), "aviso de sucesso:\n{tela}");
        assert!(tela.contains("* = categoria manual"));
        assert!(tela.contains(" *"));
    }

    #[test]
    fn periodo_todo_e_tipo_no_titulo_e_filtros() {
        let mut app = app_em_transacoes();
        app.tratar_tecla(tecla(KeyCode::Char('t')));
        app.tratar_tecla(tecla(KeyCode::Char('f')));
        let tela = texto_da_tela(&app, 110, 30);
        assert!(tela.contains("Transações — todo o período"), "{tela}");
        assert!(tela.contains("Tipo: receitas"));
        assert!(tela.contains("3 transações"));
    }
}
