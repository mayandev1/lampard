//! Estado da tela Configurações: dados do banco, verificação de integridade
//! e backup.
//!
//! Restaurar um backup substitui todos os dados; isso fica só na CLI
//! (`lampard backup restaurar`), que antes guarda uma cópia do estado atual.

use std::path::PathBuf;

use chrono::{Local, NaiveTime};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rusqlite::Connection;

use super::app::{Aviso, Efeito};
use super::campo;
use crate::banco;
use crate::erro::Resultado;

/// Limite do caminho digitado.
const MAX_CAMINHO: usize = 255;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modo {
    Normal,
    /// Formulário com o destino do backup.
    Backup {
        destino: String,
    },
}

/// Resultado da última verificação de integridade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verificacao {
    pub hora: NaiveTime,
    /// Vazia = banco íntegro.
    pub problemas: Vec<String>,
}

#[derive(Debug)]
pub struct TelaConfiguracoes {
    /// Arquivo do banco; `None` num banco em memória (testes).
    pub caminho: Option<PathBuf>,
    /// Versão do esquema, contagens e configurações (`lampard banco info`).
    pub info: Vec<(String, String)>,
    pub verificacao: Option<Verificacao>,
    pub modo: Modo,
}

impl TelaConfiguracoes {
    pub fn nova(conn: &Connection) -> Resultado<Self> {
        let caminho = conn.path().filter(|c| !c.is_empty()).map(PathBuf::from);
        Ok(Self {
            caminho,
            info: banco::resumo(conn)?,
            verificacao: None,
            modo: Modo::Normal,
        })
    }

    pub fn recarregar(&mut self, conn: &Connection) -> Resultado<()> {
        self.info = banco::resumo(conn)?;
        Ok(())
    }

    pub fn tratar_tecla(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        match &mut self.modo {
            Modo::Normal => match tecla.code {
                KeyCode::Char('v') => self.verificar(conn),
                KeyCode::Char('b') => {
                    let banco = self.caminho.clone().unwrap_or_else(|| "lampard.db".into());
                    let destino = banco::destino_backup(&banco, "lampard");
                    self.modo = Modo::Backup {
                        destino: destino.display().to_string(),
                    };
                    Efeito::Nenhum
                }
                KeyCode::Esc => Efeito::Voltar,
                _ => Efeito::NaoTratada,
            },
            Modo::Backup { destino } => match tecla.code {
                KeyCode::Esc => {
                    self.modo = Modo::Normal;
                    Efeito::Nenhum
                }
                KeyCode::Enter => {
                    let destino = destino.clone();
                    self.criar_backup(conn, &destino)
                }
                _ => {
                    campo::editar(destino, &tecla, MAX_CAMINHO);
                    Efeito::Nenhum
                }
            },
        }
    }

    fn verificar(&mut self, conn: &Connection) -> Efeito {
        match banco::verificar_integridade(conn) {
            Ok(problemas) => {
                let aviso = if problemas.is_empty() {
                    Aviso::Info("Banco íntegro: nenhum problema encontrado.".into())
                } else {
                    Aviso::Erro(format!(
                        "{} problema(s) de integridade encontrado(s); veja a lista",
                        problemas.len()
                    ))
                };
                self.verificacao = Some(Verificacao {
                    hora: Local::now().time(),
                    problemas,
                });
                Efeito::Aviso(aviso)
            }
            Err(erro) => Efeito::Aviso(Aviso::Erro(format!(
                "não foi possível verificar o banco: {erro}"
            ))),
        }
    }

    /// Cria o backup (permissão 0600; nunca sobrescreve). Em caso de erro, o
    /// formulário continua aberto para trocar o destino.
    fn criar_backup(&mut self, conn: &Connection, destino: &str) -> Efeito {
        if destino.trim().is_empty() {
            return Efeito::Aviso(Aviso::Erro("informe o arquivo de destino".into()));
        }
        let caminho = campo::expandir_caminho(destino);
        match banco::criar_backup(conn, &caminho) {
            Ok(()) => {
                self.modo = Modo::Normal;
                let absoluto = std::path::absolute(&caminho).unwrap_or(caminho);
                Efeito::Aviso(Aviso::Info(format!(
                    "Backup criado; ele tem dados pessoais, guarde-o com cuidado: {}",
                    absoluto.display()
                )))
            }
            Err(erro) => Efeito::Aviso(Aviso::Erro(format!(
                "não foi possível criar o backup: {erro}"
            ))),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::abrir_em_memoria;
    use crate::relatorios::testes::banco_com_dados;
    use crate::testes_util::PastaTemporaria;
    use crate::tui::app::testes::tecla;

    fn valor<'a>(tela: &'a TelaConfiguracoes, rotulo: &str) -> &'a str {
        &tela.info.iter().find(|(r, _)| r == rotulo).unwrap().1
    }

    #[test]
    fn mostra_os_dados_do_banco() {
        let conn = banco_com_dados();
        let tela = TelaConfiguracoes::nova(&conn).unwrap();
        assert_eq!(tela.caminho, None, "banco em memória");
        assert_eq!(valor(&tela, "Transações"), "6");
        assert_eq!(
            valor(&tela, "Versão do esquema"),
            banco::VERSAO_ATUAL.to_string()
        );
    }

    #[test]
    fn verifica_a_integridade() {
        let conn = abrir_em_memoria().unwrap();
        let mut tela = TelaConfiguracoes::nova(&conn).unwrap();
        let efeito = tela.tratar_tecla(&conn, tecla(KeyCode::Char('v')));
        assert!(matches!(&efeito, Efeito::Aviso(Aviso::Info(t)) if t.contains("íntegro")));
        assert_eq!(
            tela.verificacao.as_ref().unwrap().problemas,
            Vec::<String>::new()
        );
    }

    #[test]
    fn cria_backup_privado_e_nao_sobrescreve() {
        let pasta = PastaTemporaria::nova();
        let conn = banco::abrir(&pasta.caminho().join("lampard.db")).unwrap();
        let mut tela = TelaConfiguracoes::nova(&conn).unwrap();
        assert!(tela.caminho.is_some());

        tela.tratar_tecla(&conn, tecla(KeyCode::Char('b')));
        let Modo::Backup { destino } = &mut tela.modo else {
            panic!("formulário não abriu");
        };
        assert!(
            destino.contains("backups") && destino.ends_with(".db"),
            "{destino}"
        );
        let alvo = pasta.caminho().join("copia.db");
        destino.clear();
        for c in alvo.to_str().unwrap().chars() {
            tela.tratar_tecla(&conn, tecla(KeyCode::Char(c)));
        }

        let efeito = tela.tratar_tecla(&conn, tecla(KeyCode::Enter));
        assert!(
            matches!(&efeito, Efeito::Aviso(Aviso::Info(t)) if t.contains("copia.db") && t.contains("dados pessoais")),
            "{efeito:?}"
        );
        assert_eq!(tela.modo, Modo::Normal);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modo = std::fs::metadata(&alvo).unwrap().permissions().mode();
            assert_eq!(modo & 0o777, 0o600, "backup privado");
        }

        // O mesmo destino de novo: recusa e mantém o formulário.
        tela.modo = Modo::Backup {
            destino: alvo.display().to_string(),
        };
        let efeito = tela.tratar_tecla(&conn, tecla(KeyCode::Enter));
        assert!(matches!(&efeito, Efeito::Aviso(Aviso::Erro(t)) if t.contains("já existe")));
        assert!(matches!(tela.modo, Modo::Backup { .. }));
        tela.tratar_tecla(&conn, tecla(KeyCode::Esc));
        assert_eq!(tela.modo, Modo::Normal);
    }
}
