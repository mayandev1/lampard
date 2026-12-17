//! Interface interativa no terminal (TUI), feita com Ratatui + Crossterm.
//!
//! Garantia principal: o terminal volta ao estado normal em qualquer saída —
//! fim normal, erro devolvido ou panic. Para isso há duas camadas:
//!
//! 1. o hook de panic instalado por [`ratatui::try_init`], que restaura o
//!    terminal antes de a mensagem do panic ser impressa;
//! 2. o guarda `RestauraTerminal`, que restaura ao sair de escopo — no fim
//!    normal, num erro devolvido com `?` e durante o desempilhamento de um
//!    panic. Restaurar duas vezes não causa problema.
//!
//! O banco é lido **antes** de o terminal entrar em modo raw, para que erros
//! de caminho, permissão ou esquema apareçam como nos demais comandos.

mod app;
mod campo;
mod categorias;
mod configuracoes;
mod estilo;
mod importar;
mod relatorios;
mod telas;
mod transacoes;

use std::io::{self, IsTerminal};
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event;
use rusqlite::Connection;

pub use app::{App, ItemMenu};

use crate::erro::{Erro, Resultado};

/// Abre a TUI usando a conexão informada e só retorna quando o usuário sai.
pub fn executar(conn: Connection) -> Resultado<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(Erro::Validacao(
            "a interface interativa precisa de um terminal; em scripts, use os demais comandos"
                .into(),
        ));
    }
    let mut app = App::novo(conn)?;

    // O guarda vem antes do `try_init`: se ele falhar no meio (modo raw já
    // ligado, tela alternativa não), o terminal ainda é restaurado.
    let _guarda = RestauraTerminal;
    let mut terminal = ratatui::try_init()?;
    laco(&mut app, &mut terminal)
}

/// De quanto em quanto tempo, sem teclas, a TUI confere se outro processo
/// gravou no banco.
const INTERVALO_VERIFICACAO: Duration = Duration::from_secs(1);

/// Desenha, espera uma tecla, atualiza o estado; até o usuário sair.
///
/// A espera dura no máximo [`INTERVALO_VERIFICACAO`]. Depois de cada tecla
/// ou espera, a TUI confere se o banco mudou por fora (ex.: `lampard
/// importar` em outro terminal) e, se mudou, recarrega as telas.
fn laco(app: &mut App, terminal: &mut DefaultTerminal) -> Resultado<()> {
    let mut redesenhar = true;
    while !app.sair {
        if redesenhar {
            terminal.draw(|frame| telas::desenhar(frame, app))?;
        }
        // Qualquer evento redesenha (ex.: redimensionar a janela).
        redesenhar = event::poll(INTERVALO_VERIFICACAO)?;
        if redesenhar && let Some(tecla) = event::read()?.as_key_press_event() {
            app.tratar_tecla(tecla);
        }
        redesenhar |= app.verificar_mudancas_externas();
    }
    Ok(())
}

/// Restaura o terminal (modo raw desligado, tela principal) ao ser descartado.
struct RestauraTerminal;

impl Drop for RestauraTerminal {
    fn drop(&mut self) {
        ratatui::restore();
    }
}
