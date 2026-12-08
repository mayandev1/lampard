//! Utilitários compartilhados pelos testes de integração.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Pasta temporária única, apagada automaticamente ao sair de escopo.
pub struct PastaTemporaria(PathBuf);

impl PastaTemporaria {
    pub fn nova(prefixo: &str) -> Self {
        static CONTADOR: AtomicU32 = AtomicU32::new(0);
        let caminho = std::env::temp_dir().join(format!(
            "lampard-{prefixo}-{}-{}",
            std::process::id(),
            CONTADOR.fetch_add(1, Ordering::Relaxed)
        ));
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

/// Caminho do extrato fictício usado em exemplos e testes.
pub fn extrato_exemplo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/extrato_exemplo.csv")
}
