//! Utilitários compartilhados pelos testes de integração.
#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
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

/// Extrato fictício no formato de muitos bancos: preâmbulo, colunas de
/// crédito e débito, linhas de saldo, Windows-1252 e quebras CRLF.
pub fn extrato_credito_debito() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/extrato_credito_debito.csv")
}

/// Caminho do extrato fictício usado em exemplos e testes.
pub fn extrato_exemplo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/extrato_exemplo.csv")
}

/// Executa o binário `lampard` com um banco isolado em `pasta`
/// (`pasta/lampard.db`), como um usuário faria no terminal.
pub fn lampard(pasta: &Path, args: &[&str]) -> Output {
    lampard_com_entrada(pasta, args, "")
}

/// Como [`lampard`], enviando `entrada` pela entrada padrão.
pub fn lampard_com_entrada(pasta: &Path, args: &[&str], entrada: &str) -> Output {
    let mut processo = Command::new(env!("CARGO_BIN_EXE_lampard"))
        .args(args)
        .current_dir(pasta)
        .env("LAMPARD_BANCO", pasta.join("lampard.db"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    processo
        .stdin
        .take()
        .unwrap()
        .write_all(entrada.as_bytes())
        .unwrap();
    processo.wait_with_output().unwrap()
}

pub fn texto(saida: &Output) -> String {
    String::from_utf8_lossy(&saida.stdout).into_owned()
}

pub fn erro(saida: &Output) -> String {
    String::from_utf8_lossy(&saida.stderr).into_owned()
}
