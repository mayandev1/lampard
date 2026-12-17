//! Janelas sobrepostas reutilizáveis: lista de escolha, formulário e
//! confirmação. Todas limpam o fundo e ficam centralizadas na área dada.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Clear, HighlightSpacing, List, ListItem, ListState, Padding, Paragraph, Wrap,
};

use super::centralizar;
use crate::tui::estilo;

/// Lista com uma linha de contexto no topo e o item `selecionada` destacado.
pub fn escolha(
    frame: &mut Frame,
    area: Rect,
    titulo: &str,
    contexto: Line,
    itens: Vec<String>,
    selecionada: usize,
    rodape: &str,
) {
    let altura = (itens.len() as u16 + 4).min(area.height.saturating_sub(2));
    let caixa = centralizar(area, 48, altura);
    frame.render_widget(Clear, caixa);
    let bloco = Block::bordered()
        .border_style(estilo::borda(true))
        .title(Span::styled(format!(" {titulo} "), estilo::TITULO))
        .title_bottom(Line::from(format!(" {rodape} ")).centered());
    let interno = bloco.inner(caixa);
    frame.render_widget(bloco, caixa);

    let [topo, lista] =
        Layout::vertical([Constraint::Length(2), Constraint::Fill(1)]).areas(interno);
    frame.render_widget(contexto, topo);
    let itens: Vec<ListItem> = itens.into_iter().map(ListItem::new).collect();
    // O Ratatui rola a lista para manter o item selecionado visível.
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

/// Um campo de formulário. O campo `editavel` recebe a digitação e mostra
/// o cursor de texto no fim do valor.
pub struct Campo<'a> {
    pub rotulo: &'a str,
    pub valor: String,
    pub editavel: bool,
    pub dica: &'a str,
}

/// `acao` é o verbo do Enter no rodapé da janela ("salvar", "exportar"…).
pub fn formulario(frame: &mut Frame, area: Rect, titulo: &str, acao: &str, campos: &[Campo]) {
    let largura_rotulo = campos
        .iter()
        .map(|c| c.rotulo.chars().count())
        .max()
        .unwrap_or(0)
        + 2;
    // Cada campo ocupa valor + dica + linha em branco; mais bordas e margem.
    let altura = campos.len() as u16 * 3 + 3;
    let caixa = centralizar(area, 64, altura);
    frame.render_widget(Clear, caixa);
    let bloco = Block::bordered()
        .border_style(estilo::borda(true))
        .title(Span::styled(format!(" {titulo} "), estilo::TITULO))
        .title_bottom(Line::from(format!(" Enter {acao} · Esc cancelar ")).centered())
        .padding(Padding::new(1, 1, 1, 0));
    let interno = bloco.inner(caixa);
    frame.render_widget(bloco, caixa);

    // Espaço para o valor, deixando uma coluna para o cursor.
    let disponivel = (interno.width as usize).saturating_sub(largura_rotulo + 1);
    for (i, campo) in campos.iter().enumerate() {
        let y = interno.y + i as u16 * 3;
        // No campo em edição, o fim do texto (onde se digita) fica visível.
        let valor = if campo.editavel {
            final_visivel(&campo.valor, disponivel)
        } else {
            campo.valor.clone()
        };
        if y >= interno.bottom() {
            break;
        }
        let linha = Rect::new(interno.x, y, interno.width, 1);
        frame.render_widget(
            Line::from(vec![
                Span::styled(format!("{:<largura_rotulo$}", campo.rotulo), estilo::TITULO),
                Span::raw(valor.as_str()),
            ]),
            linha,
        );
        if y + 1 < interno.bottom() {
            frame.render_widget(
                Line::styled(
                    format!("{:<largura_rotulo$}{}", "", campo.dica),
                    estilo::SUAVE,
                ),
                Rect::new(interno.x, y + 1, interno.width, 1),
            );
        }
        if campo.editavel {
            let largura_valor = Span::raw(valor.as_str()).width() as u16;
            let x = (linha.x + largura_rotulo as u16 + largura_valor)
                .min(linha.right().saturating_sub(1));
            frame.set_cursor_position(Position::new(x, y));
        }
    }
}

/// O texto inteiro, se couber em `maximo` caracteres; senão "…" e o fim.
fn final_visivel(texto: &str, maximo: usize) -> String {
    let total = texto.chars().count();
    if total <= maximo {
        return texto.to_string();
    }
    let fim: String = texto
        .chars()
        .skip(total - maximo.saturating_sub(1))
        .collect();
    format!("…{fim}")
}

/// Pergunta antes de uma ação que apaga ou altera muitos dados. Só `s`
/// confirma; Enter não, para evitar confirmações por engano.
pub fn confirmacao(frame: &mut Frame, area: Rect, titulo: &str, linhas: Vec<Line>) {
    let largura = 62.min(area.width);
    let largura_texto = largura.saturating_sub(4).max(1);
    let altura_texto: u16 = linhas
        .iter()
        .map(|l| (l.width().max(1) as u16).div_ceil(largura_texto))
        .sum();
    let caixa = centralizar(area, largura, altura_texto + 4);
    frame.render_widget(Clear, caixa);
    let bloco = Block::bordered()
        .border_style(estilo::ALERTA)
        .title(Span::styled(format!(" {titulo} "), estilo::TITULO))
        .title_bottom(Line::from(" s confirmar · n ou Esc cancelar ").centered())
        .padding(Padding::uniform(1));
    frame.render_widget(
        Paragraph::new(linhas)
            .block(bloco)
            .wrap(Wrap { trim: true }),
        caixa,
    );
}

#[cfg(test)]
mod testes {
    use super::final_visivel;

    #[test]
    fn campo_longo_mostra_o_fim() {
        assert_eq!(final_visivel("curto.csv", 20), "curto.csv");
        assert_eq!(
            final_visivel("/pasta/longa/extrato.csv", 12),
            "…extrato.csv"
        );
        assert_eq!(
            final_visivel("ação", 3),
            "…ão",
            "conta caracteres, não bytes"
        );
    }
}
