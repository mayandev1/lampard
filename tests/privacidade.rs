//! Testes do verificador de dados reais (`scripts/verificar-privacidade.sh`),
//! usado no hook de pre-commit e na CI.
#![cfg(unix)]

mod comum;

use std::path::Path;
use std::process::{Command, Output};

use comum::PastaTemporaria;

fn script() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/verificar-privacidade.sh")
}

/// Grava os arquivos em uma pasta nova e roda o verificador sobre eles.
fn verificar(arquivos: &[(&str, &[u8])]) -> Output {
    let pasta = PastaTemporaria::nova("privacidade");
    for (nome, conteudo) in arquivos {
        let caminho = pasta.caminho().join(nome);
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        std::fs::write(caminho, conteudo).unwrap();
    }
    Command::new(script())
        .args(arquivos.iter().map(|(nome, _)| nome))
        .current_dir(pasta.caminho())
        .output()
        .unwrap()
}

fn bloqueia(arquivos: &[(&str, &[u8])], motivo: &str) -> String {
    let saida = verificar(arquivos);
    let erro = String::from_utf8_lossy(&saida.stderr).into_owned();
    assert_eq!(
        saida.status.code(),
        Some(1),
        "deveria bloquear: {erro} {}",
        String::from_utf8_lossy(&saida.stdout)
    );
    assert!(erro.contains(motivo), "{erro}");
    erro
}

fn libera(arquivos: &[(&str, &[u8])]) {
    let saida = verificar(arquivos);
    assert!(
        saida.status.success(),
        "deveria liberar: {}",
        String::from_utf8_lossy(&saida.stderr)
    );
}

#[test]
fn bloqueia_documentos_validos_sem_mostrar_o_numero() {
    // Números de documento válidos, mas públicos (usados como exemplo).
    let erro = bloqueia(&[("a.txt", b"cpf 529.982.247-25\n")], "possível CPF"); // privacidade: permitir
    assert!(!erro.contains("529"), "a saída da CI é pública: {erro}");
    // No começo da linha, como na 1ª coluna de um CSV.
    bloqueia(&[("a.txt", b"52998224725")], "possível CPF"); // privacidade: permitir
    bloqueia(&[("a.txt", b"CNPJ 11.222.333/0001-81")], "possível CNPJ"); // privacidade: permitir
    bloqueia(&[("a.txt", b"4111 1111 1111 1111")], "possível cartão"); // privacidade: permitir
    bloqueia(&[("a.txt", "Agência: 1234".as_bytes())], "agência ou conta"); // privacidade: permitir
    bloqueia(&[("a.txt", b"conta corrente 12345-6")], "agência ou conta"); // privacidade: permitir
}

#[test]
fn libera_numeros_que_nao_sao_documentos() {
    libera(&[
        ("cpf_invalido.txt", b"529.982.247-26\n"),
        ("cartao_invalido.txt", b"4111111111111112\n"),
        ("decimal.rs", b"let x = 0.30000000000000004;\n"),
        ("ficticio.txt", "Agência 0000 Conta 00000-0\n".as_bytes()),
        ("marcado.txt", b"529.982.247-25 # privacidade: permitir\n"), // privacidade: permitir
        (
            "tests/fixtures/valores.csv",
            b"Data;Valor\n01/12/2026;1.234,56\n",
        ),
    ]);
}

#[test]
fn bloqueia_arquivos_de_dados() {
    bloqueia(&[("lampard.db", b"")], "banco de dados SQLite");
    bloqueia(&[("dados/extrato.ofx", b"")], "extrato");
    bloqueia(&[("relatorio.pdf", b"%PDF-")], "relatório");
    bloqueia(&[(".env", b"")], "ambiente");
    bloqueia(&[("lampard-resumo-2026-12.json", b"{}")], "exportado");
    bloqueia(&[("extrato.csv", b"a;b\n")], "fora de examples/");
    libera(&[
        ("examples/extrato.csv", b"a;b\n"),
        ("tests/fixtures/extrato.csv", b"a;b\n"),
        (".env.example", b""),
    ]);
}

#[test]
fn o_proprio_repositorio_esta_limpo() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    if !raiz.join(".git").exists() {
        return; // fora de um clone (ex.: pacote baixado), não há o que verificar
    }
    let saida = Command::new(script())
        .arg("--todos")
        .current_dir(raiz)
        .output()
        .unwrap();
    assert!(
        saida.status.success(),
        "{}",
        String::from_utf8_lossy(&saida.stderr)
    );
}
