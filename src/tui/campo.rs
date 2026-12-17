//! Edição de texto de uma linha, compartilhada por busca e formulários.
//!
//! O cursor fica sempre no fim: digitar acrescenta e Backspace apaga o
//! último caractere. Isso deixa ←/→ livres para outros usos nos formulários.

use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Aplica a tecla ao texto. Devolve `true` se o texto mudou.
pub fn editar(texto: &mut String, tecla: &KeyEvent, maximo: usize) -> bool {
    let com_modificador = tecla
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
    match tecla.code {
        KeyCode::Backspace => texto.pop().is_some(),
        KeyCode::Char(c)
            if !com_modificador && !c.is_control() && texto.chars().count() < maximo =>
        {
            texto.push(c);
            true
        }
        _ => false,
    }
}

/// Caminho digitado num campo: `~` e `~/…` apontam para a pasta pessoal,
/// como no shell. Espaços nas pontas são ignorados.
pub fn expandir_caminho(texto: &str) -> PathBuf {
    let texto = texto.trim();
    let pessoal = std::env::var_os("HOME").filter(|h| !h.is_empty());
    match (texto, pessoal) {
        ("~", Some(home)) => PathBuf::from(home),
        (t, Some(home)) if t.starts_with("~/") => PathBuf::from(home).join(&t[2..]),
        (t, _) => PathBuf::from(t),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn tecla(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn digita_apaga_e_respeita_o_limite() {
        let mut texto = String::new();
        for c in "pão".chars() {
            assert!(editar(&mut texto, &tecla(KeyCode::Char(c)), 4));
        }
        assert!(editar(&mut texto, &tecla(KeyCode::Char('!')), 4));
        assert!(!editar(&mut texto, &tecla(KeyCode::Char('x')), 4), "limite");
        assert_eq!(texto, "pão!");
        assert!(editar(&mut texto, &tecla(KeyCode::Backspace), 4));
        assert_eq!(texto, "pão", "apaga um caractere, não um byte");
    }

    #[test]
    fn ignora_atalhos_e_teclas_de_navegacao() {
        let mut texto = String::from("a");
        let ctrl_u = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
        assert!(!editar(&mut texto, &ctrl_u, 10));
        assert!(!editar(&mut texto, &tecla(KeyCode::Left), 10));
        assert!(!editar(&mut texto, &tecla(KeyCode::Enter), 10));
        let mut vazio = String::new();
        assert!(!editar(&mut vazio, &tecla(KeyCode::Backspace), 10));
        assert_eq!(texto, "a");
    }

    #[test]
    fn caminhos_com_til() {
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            assert_eq!(
                expandir_caminho("~/x.pdf"),
                PathBuf::from(&home).join("x.pdf")
            );
            assert_eq!(expandir_caminho(" ~ "), PathBuf::from(home));
        }
        assert_eq!(expandir_caminho("a/~/b"), PathBuf::from("a/~/b"));
    }
}
