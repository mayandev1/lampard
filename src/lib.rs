//! Lampard — relatórios financeiros locais e privados no terminal.
//!
//! Toda a lógica da aplicação fica nesta biblioteca, para que possa ser
//! testada isoladamente (inclusive pelos testes de integração em `tests/`).
//! O binário em `main.rs` apenas interpreta a entrada e delega para cá.

/// Versão do Lampard, lida do `Cargo.toml` em tempo de compilação.
pub fn versao() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn versao_segue_formato_semver() {
        let partes: Vec<&str> = versao().split('.').collect();
        assert_eq!(partes.len(), 3, "esperado MAJOR.MINOR.PATCH");
        assert!(partes.iter().all(|p| p.parse::<u64>().is_ok()));
    }
}
