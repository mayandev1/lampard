//! Lampard — relatórios financeiros locais e privados no terminal.
//!
//! Toda a lógica da aplicação fica nesta biblioteca, para que possa ser
//! testada isoladamente (inclusive pelos testes de integração em `tests/`).
//! O binário em `main.rs` apenas interpreta a entrada e delega para cá.

pub mod banco;
pub mod categorizacao;
pub mod cli;
pub mod erro;
pub mod exportadores;
pub mod importadores;
pub mod modelos;
pub mod processamento;
pub mod relatorios;
pub mod texto;
pub mod tui;

pub use erro::{Erro, Resultado};

/// Versão do Lampard, lida do `Cargo.toml` em tempo de compilação.
pub fn versao() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Utilitários compartilhados pelos testes unitários.
#[cfg(test)]
pub(crate) mod testes_util {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Pasta temporária única, apagada automaticamente ao sair de escopo.
    pub struct PastaTemporaria(PathBuf);

    impl PastaTemporaria {
        pub fn nova() -> Self {
            static CONTADOR: AtomicU32 = AtomicU32::new(0);
            let nome = format!(
                "lampard-teste-{}-{}",
                std::process::id(),
                CONTADOR.fetch_add(1, Ordering::Relaxed)
            );
            let caminho = std::env::temp_dir().join(nome);
            let _ = std::fs::remove_dir_all(&caminho);
            std::fs::create_dir_all(&caminho).unwrap();
            Self(caminho)
        }

        pub fn caminho(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for PastaTemporaria {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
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
