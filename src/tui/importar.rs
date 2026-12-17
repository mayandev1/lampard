//! Estado da tela Importar: histórico, escolha do arquivo, prévia e
//! confirmação.
//!
//! O fluxo é o mesmo de `lampard importar`: nada é gravado antes da
//! confirmação, e a prévia mostra o mesmo texto da CLI.

use std::cell::Cell;

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rusqlite::Connection;

use super::app::{Aviso, Efeito};
use super::campo;
use crate::banco::importacoes;
use crate::erro::Resultado;
use crate::formatacao;
use crate::importadores::{self, Opcoes, PreviaImportacao};
use crate::modelos::Importacao;

/// Limite do caminho digitado.
const MAX_CAMINHO: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    /// Histórico de importações.
    Normal,
    /// Formulário com o caminho do arquivo.
    Arquivo,
    /// Prévia lida do arquivo; nada foi gravado.
    Previa,
    /// Pergunta final; só `s` grava.
    Confirmar,
}

#[derive(Debug)]
pub struct TelaImportar {
    /// Importações anteriores, da mais recente para a mais antiga.
    pub historico: Vec<Importacao>,
    /// Caminho digitado; fica guardado para corrigir e tentar de novo.
    pub arquivo: String,
    /// Valores positivos são despesas (comum em faturas de cartão).
    pub positivo_e_despesa: bool,
    pub previa: Option<PreviaImportacao>,
    pub incluir_duplicadas: bool,
    /// Texto da prévia, linha a linha.
    pub linhas: Vec<String>,
    /// Primeira linha visível da prévia.
    pub rolagem: usize,
    /// Altura da prévia no último desenho, gravada pela tela.
    pub altura_visivel: Cell<usize>,
    pub modo: Modo,
}

impl TelaImportar {
    pub fn nova(conn: &Connection) -> Resultado<Self> {
        Ok(Self {
            historico: importacoes::listar(conn)?,
            arquivo: String::new(),
            positivo_e_despesa: false,
            previa: None,
            incluir_duplicadas: false,
            linhas: Vec::new(),
            rolagem: 0,
            altura_visivel: Cell::new(1),
            modo: Modo::Normal,
        })
    }

    pub fn recarregar(&mut self, conn: &Connection) -> Resultado<()> {
        self.historico = importacoes::listar(conn)?;
        Ok(())
    }

    /// Quantas transações a confirmação vai gravar.
    pub fn a_gravar(&self) -> usize {
        self.previa.as_ref().map_or(0, |p| {
            if self.incluir_duplicadas {
                p.registros.len()
            } else {
                p.novos()
            }
        })
    }

    pub fn tratar_tecla(&mut self, conn: &mut Connection, tecla: KeyEvent) -> Efeito {
        match self.modo {
            Modo::Normal => match tecla.code {
                KeyCode::Char('i') | KeyCode::Enter => {
                    self.modo = Modo::Arquivo;
                    Efeito::Nenhum
                }
                KeyCode::Esc => Efeito::Voltar,
                _ => Efeito::NaoTratada,
            },
            Modo::Arquivo => self.tecla_arquivo(conn, tecla),
            Modo::Previa => self.tecla_previa(tecla),
            Modo::Confirmar => self.tecla_confirmar(conn, tecla),
        }
    }

    fn tecla_arquivo(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        match tecla.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab => {
                self.positivo_e_despesa = !self.positivo_e_despesa;
            }
            KeyCode::Enter => return self.ler_arquivo(conn),
            _ => {
                campo::editar(&mut self.arquivo, &tecla, MAX_CAMINHO);
            }
        }
        Efeito::Nenhum
    }

    /// Lê e valida o arquivo, sem gravar. Em caso de erro, o formulário
    /// continua aberto para corrigir o caminho.
    fn ler_arquivo(&mut self, conn: &Connection) -> Efeito {
        if self.arquivo.trim().is_empty() {
            return Efeito::Aviso(Aviso::Erro("informe o caminho do arquivo".into()));
        }
        let opcoes = Opcoes {
            positivo_e_despesa: self.positivo_e_despesa,
            ..Default::default()
        };
        match importadores::preparar(conn, &campo::expandir_caminho(&self.arquivo), &opcoes) {
            Ok(previa) => {
                self.previa = Some(previa);
                self.incluir_duplicadas = false;
                self.rolagem = 0;
                self.montar_linhas();
                self.modo = Modo::Previa;
                Efeito::Nenhum
            }
            Err(erro) => Efeito::Aviso(Aviso::Erro(format!(
                "não foi possível ler o arquivo: {erro}"
            ))),
        }
    }

    /// A prévia inteira (sem limite de linhas): a tela tem rolagem.
    fn montar_linhas(&mut self) {
        self.linhas = self
            .previa
            .as_ref()
            .map(|p| formatacao::previa_importacao(p, usize::MAX, self.incluir_duplicadas))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect();
    }

    fn tecla_previa(&mut self, tecla: KeyEvent) -> Efeito {
        let pagina = self.altura_visivel.get().saturating_sub(1).max(1) as isize;
        match tecla.code {
            KeyCode::Up | KeyCode::Char('k') => self.rolar(-1),
            KeyCode::Down | KeyCode::Char('j') => self.rolar(1),
            KeyCode::PageUp => self.rolar(-pagina),
            KeyCode::PageDown => self.rolar(pagina),
            KeyCode::Home => self.rolar(isize::MIN),
            KeyCode::End => self.rolar(isize::MAX),
            KeyCode::Char('d') => {
                let duplicadas = self.previa.as_ref().map_or(0, |p| p.duplicados());
                if duplicadas == 0 {
                    return Efeito::Aviso(Aviso::Erro(
                        "o arquivo não tem linhas duplicadas".into(),
                    ));
                }
                self.incluir_duplicadas = !self.incluir_duplicadas;
                self.montar_linhas();
            }
            KeyCode::Enter => {
                if self.a_gravar() == 0 {
                    return Efeito::Aviso(Aviso::Erro(
                        "nada a importar: nenhuma linha nova (d inclui as duplicadas)".into(),
                    ));
                }
                self.modo = Modo::Confirmar;
            }
            // Volta ao formulário, com o mesmo caminho, para trocar o arquivo.
            KeyCode::Esc => self.modo = Modo::Arquivo,
            _ => return Efeito::NaoTratada,
        }
        Efeito::Nenhum
    }

    fn rolar(&mut self, passo: isize) {
        let maximo = self
            .linhas
            .len()
            .saturating_sub(self.altura_visivel.get().max(1));
        self.rolagem = self.rolagem.saturating_add_signed(passo).min(maximo);
    }

    fn tecla_confirmar(&mut self, conn: &mut Connection, tecla: KeyEvent) -> Efeito {
        match tecla.code {
            KeyCode::Char('s' | 'S') => self.gravar(conn),
            KeyCode::Esc | KeyCode::Char('n' | 'N') => {
                self.modo = Modo::Previa;
                Efeito::Nenhum
            }
            _ => Efeito::Nenhum,
        }
    }

    /// Grava a prévia (tudo ou nada, numa transação SQL) e volta ao histórico.
    fn gravar(&mut self, conn: &mut Connection) -> Efeito {
        let Some(previa) = &self.previa else {
            self.modo = Modo::Normal;
            return Efeito::Nenhum;
        };
        match importadores::confirmar(conn, previa, self.incluir_duplicadas) {
            Ok(r) => {
                self.previa = None;
                self.linhas.clear();
                self.arquivo.clear();
                self.modo = Modo::Normal;
                Efeito::DadosAlterados(format!(
                    "Importação #{} concluída: {} importada(s), {} duplicada(s) ignorada(s), {} com erro.",
                    r.importacao_id, r.importadas, r.duplicadas_ignoradas, r.com_erro
                ))
            }
            Err(erro) => {
                self.modo = Modo::Previa;
                Efeito::Aviso(Aviso::Erro(format!(
                    "a importação falhou e nada foi gravado: {erro}"
                )))
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use std::path::Path;

    use super::*;
    use crate::banco::{abrir_em_memoria, transacoes};
    use crate::testes_util::PastaTemporaria;
    use crate::tui::app::testes::tecla;

    const CSV: &str = "Data;Descrição;Valor\n\
                       01/12/2026;Salário Empresa;5.000,00\n\
                       02/12/2026;Mercado Exemplo;-150,00\n\
                       02/12/2026;Mercado Exemplo;-150,00\n\
                       03/12/2026;Linha quebrada;abc\n";

    fn enviar(conn: &mut Connection, tela: &mut TelaImportar, codes: &[KeyCode]) -> Efeito {
        let mut efeito = Efeito::Nenhum;
        for code in codes {
            efeito = tela.tratar_tecla(conn, tecla(*code));
        }
        efeito
    }

    fn digitar(conn: &mut Connection, tela: &mut TelaImportar, texto: &str) {
        for c in texto.chars() {
            tela.tratar_tecla(conn, tecla(KeyCode::Char(c)));
        }
    }

    fn total_transacoes(conn: &Connection) -> usize {
        transacoes::listar(conn, &Default::default()).unwrap().len()
    }

    /// Abre o formulário e lê o arquivo, chegando à prévia.
    fn ler(conn: &mut Connection, tela: &mut TelaImportar, caminho: &Path) -> Efeito {
        enviar(conn, tela, &[KeyCode::Char('i')]);
        digitar(conn, tela, caminho.to_str().unwrap());
        enviar(conn, tela, &[KeyCode::Enter])
    }

    #[test]
    fn previa_nao_grava_e_confirmacao_grava() {
        let pasta = PastaTemporaria::nova();
        let arquivo = pasta.caminho().join("extrato.csv");
        std::fs::write(&arquivo, CSV).unwrap();
        let mut conn = abrir_em_memoria().unwrap();
        let mut tela = TelaImportar::nova(&conn).unwrap();
        assert!(tela.historico.is_empty());

        assert_eq!(ler(&mut conn, &mut tela, &arquivo), Efeito::Nenhum);
        assert_eq!(tela.modo, Modo::Previa);
        let texto = tela.linhas.join("\n");
        assert!(texto.contains("extrato.csv"), "{texto}");
        assert!(texto.contains("linha 5"), "erro listado: {texto}");
        assert_eq!(total_transacoes(&conn), 0, "a prévia não grava");

        // Enter abre a confirmação; n volta sem gravar.
        enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert_eq!(tela.modo, Modo::Confirmar);
        enviar(&mut conn, &mut tela, &[KeyCode::Enter, KeyCode::Char('n')]);
        assert_eq!(tela.modo, Modo::Previa, "Enter não confirma; n volta");
        assert_eq!(total_transacoes(&conn), 0);

        enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Char('s')]);
        assert!(
            matches!(&efeito, Efeito::DadosAlterados(t) if t.contains("3 importada(s)") && t.contains("1 com erro")),
            "{efeito:?}"
        );
        assert_eq!(tela.modo, Modo::Normal);
        assert_eq!(
            total_transacoes(&conn),
            3,
            "as duas do mercado são do arquivo"
        );
        assert!(tela.arquivo.is_empty() && tela.previa.is_none());
    }

    #[test]
    fn reimportar_marca_duplicadas_e_d_as_inclui() {
        let pasta = PastaTemporaria::nova();
        let arquivo = pasta.caminho().join("extrato.csv");
        std::fs::write(&arquivo, CSV).unwrap();
        let mut conn = abrir_em_memoria().unwrap();
        let mut tela = TelaImportar::nova(&conn).unwrap();
        ler(&mut conn, &mut tela, &arquivo);
        enviar(&mut conn, &mut tela, &[KeyCode::Enter, KeyCode::Char('s')]);

        // Mesmo arquivo de novo: tudo duplicado, nada a importar.
        ler(&mut conn, &mut tela, &arquivo);
        assert_eq!(tela.a_gravar(), 0);
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert!(matches!(&efeito, Efeito::Aviso(Aviso::Erro(t)) if t.contains("nada a importar")));
        assert_eq!(tela.modo, Modo::Previa);
        assert!(tela.linhas.join("\n").contains("duplicada (ignorada)"));

        enviar(&mut conn, &mut tela, &[KeyCode::Char('d')]);
        assert!(tela.incluir_duplicadas);
        assert_eq!(tela.a_gravar(), 3);
        assert!(
            tela.linhas
                .join("\n")
                .contains("duplicada (será importada)")
        );
    }

    #[test]
    fn erro_de_leitura_mantem_o_formulario() {
        let mut conn = abrir_em_memoria().unwrap();
        let mut tela = TelaImportar::nova(&conn).unwrap();
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Char('i'), KeyCode::Enter]);
        assert!(matches!(&efeito, Efeito::Aviso(Aviso::Erro(t)) if t.contains("informe")));

        digitar(&mut conn, &mut tela, "/nao/existe.csv");
        let efeito = enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert!(
            matches!(&efeito, Efeito::Aviso(Aviso::Erro(t)) if t.starts_with("não foi possível ler")),
            "{efeito:?}"
        );
        assert_eq!(tela.modo, Modo::Arquivo);
        assert_eq!(tela.arquivo, "/nao/existe.csv", "caminho guardado");
    }

    #[test]
    fn formulario_alterna_o_sinal_e_esc_volta() {
        let mut conn = abrir_em_memoria().unwrap();
        let mut tela = TelaImportar::nova(&conn).unwrap();
        enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert_eq!(tela.modo, Modo::Arquivo, "Enter também abre");
        digitar(&mut conn, &mut tela, "q?");
        assert_eq!(tela.arquivo, "q?", "atalhos viram texto no campo");
        enviar(&mut conn, &mut tela, &[KeyCode::Right]);
        assert!(tela.positivo_e_despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Tab]);
        assert!(!tela.positivo_e_despesa);
        enviar(&mut conn, &mut tela, &[KeyCode::Esc]);
        assert_eq!(tela.modo, Modo::Normal);
        assert_eq!(
            enviar(&mut conn, &mut tela, &[KeyCode::Esc]),
            Efeito::Voltar
        );
    }

    #[test]
    fn importa_extrato_de_banco_com_credito_e_debito() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/extrato_credito_debito.csv");
        let mut conn = abrir_em_memoria().unwrap();
        let mut tela = TelaImportar::nova(&conn).unwrap();
        ler(&mut conn, &mut tela, &fixture);
        assert_eq!(tela.modo, Modo::Previa);
        let texto = tela.linhas.join("\n");
        assert!(texto.contains("credito    ← \"Crédito (R$)\""), "{texto}");
        assert!(texto.contains("linha(s) de saldo ignorada(s)"), "{texto}");
        assert_eq!(tela.a_gravar(), 5);

        enviar(&mut conn, &mut tela, &[KeyCode::Enter, KeyCode::Char('s')]);
        assert_eq!(total_transacoes(&conn), 5);
    }

    #[test]
    fn positivos_como_despesa_vale_na_previa() {
        let pasta = PastaTemporaria::nova();
        let arquivo = pasta.caminho().join("fatura.csv");
        std::fs::write(&arquivo, "Data;Descrição;Valor\n01/12/2026;Loja;80,00\n").unwrap();
        let mut conn = abrir_em_memoria().unwrap();
        let mut tela = TelaImportar::nova(&conn).unwrap();
        enviar(&mut conn, &mut tela, &[KeyCode::Char('i'), KeyCode::Right]);
        digitar(&mut conn, &mut tela, arquivo.to_str().unwrap());
        enviar(&mut conn, &mut tela, &[KeyCode::Enter]);
        assert!(
            tela.linhas.join("\n").contains("-R$ 80,00"),
            "{:?}",
            tela.linhas
        );
    }
}
