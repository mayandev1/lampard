//! Cores e estilos da TUI, num lugar só.
//!
//! A cor nunca é a única pista: valores de despesa também levam o sinal de
//! menos e cada bloco tem um título.

use ratatui::style::{Color, Modifier, Style};

use crate::modelos::TipoTransacao;

pub const TITULO: Style = Style::new().add_modifier(Modifier::BOLD);
pub const SELECIONADO: Style = Style::new()
    .add_modifier(Modifier::REVERSED)
    .add_modifier(Modifier::BOLD);
pub const SUAVE: Style = Style::new().fg(Color::DarkGray);
pub const BARRA: Style = Style::new().fg(Color::Cyan);
pub const ERRO: Style = Style::new().fg(Color::Red).add_modifier(Modifier::BOLD);
pub const RECEITA: Style = Style::new().fg(Color::Green);
pub const DESPESA: Style = Style::new().fg(Color::Red);
pub const ALERTA: Style = Style::new().fg(Color::Yellow);
pub const INFO: Style = Style::new().fg(Color::Green).add_modifier(Modifier::BOLD);

/// Borda de um bloco: destacada quando ele tem o foco.
pub fn borda(focado: bool) -> Style {
    if focado {
        Style::new().fg(Color::Cyan)
    } else {
        Style::new()
    }
}

/// Estilo de um valor conforme o tipo da transação.
pub fn do_tipo(tipo: TipoTransacao) -> Style {
    match tipo {
        TipoTransacao::Receita => RECEITA,
        TipoTransacao::Despesa => DESPESA,
    }
}
