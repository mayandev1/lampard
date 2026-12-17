//! Lampard — relatórios financeiros locais e privados no terminal.
//!
//! Toda a lógica da aplicação fica nesta biblioteca, para que possa ser
//! testada isoladamente (inclusive pelos testes de integração em `tests/`).
//! O binário em `main.rs` apenas interpreta a entrada e delega para cá.
//!
//! # Camadas
//!
//! Cada módulo só usa módulos de camadas **abaixo** da sua. Assim não há
//! dependência circular e cada parte pode ser entendida e testada sozinha.
//! O teste `testes::camadas_sao_respeitadas` garante a regra.
//!
//! | Camada | Módulos | Papel |
//! |---|---|---|
//! | 0 | `erro`, `texto` | erro único; normalização de texto |
//! | 1 | `modelos` | tipos do domínio (dinheiro, período, transação…) |
//! | 2 | `banco` | SQLite: conexão, migrações, consultas, backup |
//! | 3 | `categorizacao`, `processamento` | regras de categoria; cálculos |
//! | 4 | `importadores` | leitura de CSV/Excel, prévia e gravação |
//! | 5 | `relatorios` | monta os relatórios a partir do banco |
//! | 6 | `exportadores`, `formatacao` | arquivos CSV/JSON/PDF; texto no terminal |
//! | 7 | `tui` | interface interativa |
//! | 8 | `cli` | linha de comando (abre a TUI com `lampard tui`) |

pub mod banco;
pub mod categorizacao;
pub mod cli;
pub mod erro;
pub mod exportadores;
pub mod formatacao;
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

    /// Camada de cada módulo (ver a tabela na documentação do crate).
    const CAMADAS: [(&str, u8); 15] = [
        ("erro", 0),
        ("texto", 0),
        ("modelos", 1),
        ("banco", 2),
        ("categorizacao", 3),
        ("processamento", 3),
        ("importadores", 4),
        ("relatorios", 5),
        ("exportadores", 6),
        ("formatacao", 6),
        ("tui", 7),
        ("cli", 8),
        // Itens da raiz (`lib.rs`), disponíveis para todos.
        ("versao", 0),
        ("Erro", 0),
        ("Resultado", 0),
    ];

    fn camada(modulo: &str) -> Option<u8> {
        CAMADAS.iter().find(|(m, _)| *m == modulo).map(|(_, c)| *c)
    }

    /// Arquivos `.rs` dentro de `pasta`, recursivamente.
    fn arquivos(pasta: &std::path::Path, lista: &mut Vec<std::path::PathBuf>) {
        for entrada in std::fs::read_dir(pasta).unwrap() {
            let caminho = entrada.unwrap().path();
            if caminho.is_dir() {
                arquivos(&caminho, lista);
            } else if caminho.extension().is_some_and(|e| e == "rs") {
                lista.push(caminho);
            }
        }
    }

    /// Lê o código-fonte e confere cada `crate::modulo` usado fora dos
    /// testes: o módulo usado precisa estar numa camada abaixo.
    #[test]
    fn camadas_sao_respeitadas() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut lista = Vec::new();
        arquivos(&src, &mut lista);
        let mut violacoes = Vec::new();
        for arquivo in &lista {
            let relativo = arquivo.strip_prefix(&src).unwrap();
            let raiz = relativo.components().next().unwrap().as_os_str();
            let raiz = raiz.to_str().unwrap().trim_end_matches(".rs");
            if raiz == "lib" || raiz == "main" {
                continue;
            }
            let propria = camada(raiz)
                .unwrap_or_else(|| panic!("módulo {raiz} sem camada definida em CAMADAS"));
            let conteudo = std::fs::read_to_string(arquivo).unwrap();
            // O módulo de testes fica no fim do arquivo; testes podem usar
            // qualquer módulo para montar cenários.
            let codigo = ["#[cfg(test)]\nmod ", "#[cfg(test)]\npub(crate) mod "]
                .iter()
                .filter_map(|marca| conteudo.find(marca))
                .min()
                .map_or(conteudo.as_str(), |fim| &conteudo[..fim]);
            for (i, _) in codigo.match_indices("crate::") {
                let usado: String = codigo[i + 7..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if usado == raiz || usado == "testes_util" {
                    continue;
                }
                let outra = camada(&usado)
                    .unwrap_or_else(|| panic!("{relativo:?} usa crate::{usado}, sem camada"));
                if outra >= propria {
                    violacoes.push(format!(
                        "{} (camada {propria}) usa crate::{usado} (camada {outra})",
                        relativo.display()
                    ));
                }
            }
        }
        assert!(lista.len() > 20, "a busca de arquivos não achou o código");
        assert!(
            violacoes.is_empty(),
            "violações de camada:\n{}",
            violacoes.join("\n")
        );
    }

    #[test]
    fn versao_segue_formato_semver() {
        let partes: Vec<&str> = versao().split('.').collect();
        assert_eq!(partes.len(), 3, "esperado MAJOR.MINOR.PATCH");
        assert!(partes.iter().all(|p| p.parse::<u64>().is_ok()));
    }
}
