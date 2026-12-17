//! Dashboard: totais do mês, despesas por categoria e transações do mês.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, Paragraph, Row, Table, Wrap};
use rust_decimal::Decimal;

use crate::modelos::Transacao;
use crate::modelos::dinheiro::{formatar_brl, para_centavos};
use crate::processamento::TotalCategoria;
use crate::relatorios::formatar_percentual;
use crate::tui::app::App;
use crate::tui::estilo;

/// Mais que isso de categorias e o resto vira "+ N outras".
const MAX_LINHAS_CATEGORIAS: usize = 8;
const COL_NOME: u16 = 14;
const COL_VALOR: u16 = 13;
const COL_PERCENTUAL: u16 = 7;

pub fn desenhar(frame: &mut Frame, area: Rect, app: &App) {
    let titulo = format!(" Dashboard — {} ", app.periodo.descricao());
    let bloco = Block::bordered().title(Span::styled(titulo, estilo::TITULO));
    let interno = bloco.inner(area);
    frame.render_widget(bloco, area);

    if app.banco_vazio {
        let texto = vec![
            Line::styled("Nenhuma transação ainda.", estilo::TITULO),
            Line::from(""),
            Line::from("Importe um extrato na tela 2 Importar,"),
            Line::from("ou pela linha de comando: lampard importar extrato.csv"),
        ];
        frame.render_widget(Paragraph::new(texto).wrap(Wrap { trim: false }), interno);
        return;
    }

    let d = &app.dashboard;
    // As categorias ocupam no máximo metade do que sobra abaixo dos totais,
    // para as transações sempre terem espaço.
    let desejado = d
        .despesas_por_categoria
        .len()
        .clamp(1, MAX_LINHAS_CATEGORIAS) as u16
        + 2;
    let altura_categorias = desejado.min(interno.height.saturating_sub(4) / 2);
    let [totais, categorias, transacoes] = Layout::vertical([
        Constraint::Length(4),
        Constraint::Length(altura_categorias),
        Constraint::Fill(1),
    ])
    .areas(interno);

    desenhar_totais(frame, totais, app);
    desenhar_categorias(frame, categorias, &d.despesas_por_categoria);
    desenhar_transacoes(frame, transacoes, &d.transacoes);
}

fn desenhar_totais(frame: &mut Frame, area: Rect, app: &App) {
    let r = &app.dashboard.resumo;
    let estilo_saldo = if r.saldo.is_sign_negative() && !r.saldo.is_zero() {
        estilo::DESPESA
    } else {
        estilo::RECEITA
    };
    let cartoes = [
        (
            "Receitas",
            r.total_receitas,
            estilo::RECEITA,
            contagem(r.quantidade_receitas),
        ),
        (
            "Despesas",
            r.total_despesas,
            estilo::DESPESA,
            contagem(r.quantidade_despesas),
        ),
        ("Saldo", r.saldo, estilo_saldo, "resultado do mês".into()),
    ];
    let colunas: [Rect; 3] = Layout::horizontal([Constraint::Ratio(1, 3); 3]).areas(area);
    for ((rotulo, valor, estilo_valor, detalhe), coluna) in cartoes.into_iter().zip(colunas) {
        let texto = vec![
            Line::styled(formatar_brl(valor), estilo_valor.patch(estilo::TITULO)),
            Line::styled(detalhe, estilo::SUAVE),
        ];
        let bloco = Block::bordered().title(format!(" {rotulo} "));
        frame.render_widget(Paragraph::new(texto).block(bloco), coluna);
    }
}

fn contagem(n: usize) -> String {
    if n == 1 {
        "1 lançamento".into()
    } else {
        format!("{n} lançamentos")
    }
}

fn desenhar_categorias(frame: &mut Frame, area: Rect, categorias: &[TotalCategoria]) {
    let bloco = Block::bordered().title(" Despesas por categoria ");
    let interno = bloco.inner(area);
    frame.render_widget(bloco, area);
    if categorias.is_empty() {
        frame.render_widget(
            Line::styled("Nenhuma despesa neste mês.", estilo::SUAVE),
            interno,
        );
        return;
    }

    let cabem = (interno.height as usize).min(MAX_LINHAS_CATEGORIAS);
    let visiveis = if categorias.len() > cabem {
        cabem.saturating_sub(1)
    } else {
        categorias.len()
    };
    let largura_barra = interno
        .width
        .saturating_sub(COL_NOME + COL_VALOR + COL_PERCENTUAL + 3) as usize;
    let maior = categorias.iter().map(|c| c.total).max().unwrap_or_default();

    let mut linhas: Vec<Row> = categorias[..visiveis]
        .iter()
        .map(|c| {
            let barra = "█".repeat(tamanho_barra(c.total, maior, largura_barra));
            Row::new(vec![
                Cell::from(c.categoria.as_str()),
                Cell::from(Line::from(formatar_brl(c.total)).right_aligned()),
                Cell::from(Span::styled(barra, estilo::BARRA)),
                Cell::from(Line::from(formatar_percentual(c.percentual)).right_aligned()),
            ])
        })
        .collect();
    let ocultas = categorias.len() - visiveis;
    if ocultas > 0 {
        linhas.push(Row::new(vec![Cell::from(Span::styled(
            format!("+ {ocultas} outras"),
            estilo::SUAVE,
        ))]));
    }
    let larguras = [
        Constraint::Length(COL_NOME),
        Constraint::Length(COL_VALOR),
        Constraint::Fill(1),
        Constraint::Length(COL_PERCENTUAL),
    ];
    frame.render_widget(Table::new(linhas, larguras), interno);
}

/// Largura da barra, proporcional ao maior total. Conta em centavos inteiros,
/// sem `f64`. Um total positivo tem sempre ao menos um bloco.
fn tamanho_barra(total: Decimal, maior: Decimal, largura: usize) -> usize {
    let (Ok(total), Ok(maior)) = (para_centavos(total), para_centavos(maior)) else {
        return 0;
    };
    if total <= 0 || maior <= 0 || largura == 0 {
        return 0;
    }
    let proporcional = total as u128 * largura as u128 / maior as u128;
    (proporcional as usize).clamp(1, largura)
}

fn desenhar_transacoes(frame: &mut Frame, area: Rect, transacoes: &[Transacao]) {
    let cabem = area.height.saturating_sub(3) as usize; // bordas + cabeçalho
    let visiveis = transacoes.len().min(cabem);
    let titulo = if visiveis < transacoes.len() {
        format!(
            " Transações do mês (mostrando {visiveis} de {}) ",
            transacoes.len()
        )
    } else {
        format!(" Transações do mês ({}) ", transacoes.len())
    };
    let bloco = Block::bordered().title(titulo);
    if transacoes.is_empty() {
        let texto = Paragraph::new(Line::styled(
            "Nenhuma transação neste mês. Use ← → para ver outros meses.",
            estilo::SUAVE,
        ))
        .block(bloco)
        .wrap(Wrap { trim: false });
        frame.render_widget(texto, area);
        return;
    }

    let cabecalho = Row::new(vec![
        Cell::from("Data"),
        Cell::from("Descrição"),
        Cell::from("Categoria"),
        Cell::from(Line::from("Valor").right_aligned()),
    ])
    .style(estilo::TITULO);
    let linhas = transacoes[..visiveis].iter().map(|t| {
        Row::new(vec![
            Cell::from(t.data.format("%d/%m").to_string()),
            Cell::from(t.descricao.as_str()),
            Cell::from(t.categoria.as_deref().unwrap_or("Sem categoria")),
            Cell::from(
                Line::styled(formatar_brl(t.valor_com_sinal()), estilo::do_tipo(t.tipo))
                    .right_aligned(),
            ),
        ])
    });
    let larguras = [
        Constraint::Length(5),
        Constraint::Fill(1),
        Constraint::Length(COL_NOME),
        Constraint::Length(COL_VALOR),
    ];
    frame.render_widget(
        Table::new(linhas, larguras).header(cabecalho).block(bloco),
        area,
    );
}

#[cfg(test)]
mod testes {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::KeyCode;

    use super::*;
    use crate::banco::abrir_em_memoria;
    use crate::tui::app::testes::{app_com_dados, tecla};
    use crate::tui::telas::testes::texto_da_tela;

    #[test]
    fn mostra_totais_categorias_e_transacoes_do_mes() {
        let app = app_com_dados();
        let tela = texto_da_tela(&app, 100, 30);
        for esperado in [
            "Dashboard — dezembro/2026",
            "R$ 6.200,00",
            "R$ 1.530,00",
            "R$ 4.670,00",
            "2 lançamentos",
            "Despesas por categoria",
            "Transações do mês (4)",
            "Freelance Site",
            "-R$ 1.500,00",
            "15/12",
        ] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }
        assert!(!tela.contains("Supermercado"), "novembro não aparece");
    }

    #[test]
    fn mes_sem_movimento_explica_o_que_fazer() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Right));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("janeiro/2027"), "{tela}");
        assert!(tela.contains("Nenhuma despesa neste mês"));
        assert!(tela.contains("Nenhuma transação neste mês"));
        assert!(tela.contains("R$ 0,00"));
    }

    #[test]
    fn banco_vazio_orienta_a_importar() {
        let app = App::novo(abrir_em_memoria().unwrap()).unwrap();
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("Nenhuma transação ainda"), "{tela}");
        assert!(tela.contains("lampard importar"));
    }

    #[test]
    fn area_baixa_avisa_quantas_transacoes_aparecem() {
        let app = app_com_dados();
        // 6 linhas: 2 de borda, 1 de cabeçalho, 3 transações das 4.
        let mut terminal = Terminal::new(TestBackend::new(70, 6)).unwrap();
        terminal
            .draw(|f| desenhar_transacoes(f, f.area(), &app.dashboard.transacoes))
            .unwrap();
        let tela: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(tela.contains("mostrando 3 de 4"), "{tela}");
        assert!(tela.contains("Freelance Site"));
        assert!(!tela.contains("Salário"), "a mais antiga ficou de fora");
    }

    #[test]
    fn barra_proporcional_em_inteiros() {
        assert_eq!(
            tamanho_barra(Decimal::new(150000, 2), Decimal::new(150000, 2), 40),
            40
        );
        assert_eq!(
            tamanho_barra(Decimal::new(75000, 2), Decimal::new(150000, 2), 40),
            20
        );
        assert_eq!(
            tamanho_barra(Decimal::new(1, 2), Decimal::new(150000, 2), 40),
            1,
            "mínimo 1"
        );
        assert_eq!(tamanho_barra(Decimal::ZERO, Decimal::new(150000, 2), 40), 0);
        assert_eq!(tamanho_barra(Decimal::TEN, Decimal::TEN, 0), 0);
    }
}
