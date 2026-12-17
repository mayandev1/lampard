//! Estado da tela de Relatórios: tipo, período, rolagem e exportação.
//!
//! O texto mostrado é o mesmo da CLI (`lampard relatorio`): as seções vêm de
//! [`Relatorio::secoes`] e são formatadas pelas mesmas funções.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use chrono::Datelike;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rusqlite::Connection;

use super::app::{Aviso, Efeito, mes_vizinho};
use super::campo;
use crate::cli::saida;
use crate::erro::Resultado;
use crate::exportadores::{self, FormatoExportacao};
use crate::modelos::Periodo;
use crate::relatorios::{self, Conteudo, Parametros, Relatorio, TipoRelatorio};

/// Limite do caminho digitado na exportação.
const MAX_CAMINHO: usize = 255;
const FORMATOS: [FormatoExportacao; 3] = [
    FormatoExportacao::Pdf,
    FormatoExportacao::Csv,
    FormatoExportacao::Json,
];

/// Abrangência do período do relatório.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escopo {
    Mes,
    Ano,
    Tudo,
}

/// Papel de uma linha do texto, para o desenho escolher o estilo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoLinha {
    Titulo,
    Cabecalho,
    Separador,
    Texto,
    Nota,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaRelatorio {
    pub texto: String,
    pub tipo: TipoLinha,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modo {
    Normal,
    Exportar {
        formato: FormatoExportacao,
        arquivo: String,
    },
    /// O arquivo já existe: só `s` substitui.
    ConfirmarSobrescrever {
        formato: FormatoExportacao,
        arquivo: String,
        caminho: PathBuf,
    },
}

#[derive(Debug)]
pub struct TelaRelatorios {
    pub tipo: TipoRelatorio,
    pub escopo: Escopo,
    /// Mês de referência (o ano vem dele no escopo anual).
    mes: Periodo,
    /// Mostra também as seções de detalhe (lista completa de transações).
    pub detalhado: bool,
    pub relatorio: Option<Relatorio>,
    /// Motivo de não haver relatório (ex.: comparação sem transações).
    pub erro: Option<String>,
    pub linhas: Vec<LinhaRelatorio>,
    /// Primeira linha visível.
    pub rolagem: usize,
    /// Altura do texto no último desenho, gravada pela tela, para limitar a
    /// rolagem ao que existe.
    pub altura_visivel: Cell<usize>,
    pub modo: Modo,
}

impl TelaRelatorios {
    pub fn nova(conn: &Connection, mes: Periodo) -> Self {
        let mut tela = Self {
            tipo: TipoRelatorio::Resumo,
            escopo: Escopo::Mes,
            mes,
            detalhado: false,
            relatorio: None,
            erro: None,
            linhas: Vec::new(),
            rolagem: 0,
            altura_visivel: Cell::new(1),
            modo: Modo::Normal,
        };
        tela.gerar(conn);
        tela
    }

    /// Período efetivo do relatório (`None` = todo o período).
    pub fn periodo(&self) -> Resultado<Option<Periodo>> {
        match self.escopo {
            Escopo::Mes => Ok(Some(self.mes)),
            Escopo::Ano => Periodo::ano(self.mes.inicio.year()).map(Some),
            Escopo::Tudo => Ok(None),
        }
    }

    /// Texto do seletor de período.
    pub fn descricao_periodo(&self) -> String {
        match self.escopo {
            Escopo::Mes => self.mes.descricao(),
            Escopo::Ano => self.mes.inicio.year().to_string(),
            Escopo::Tudo => "todo o período".into(),
        }
    }

    /// Gera o relatório de novo (após mudar filtros ou dados). Um erro não
    /// derruba a tela: ele é mostrado no lugar do texto.
    pub fn gerar(&mut self, conn: &Connection) {
        let resultado = self.periodo().and_then(|periodo| {
            relatorios::gerar(
                conn,
                self.tipo,
                &Parametros {
                    periodo,
                    ..Default::default()
                },
            )
        });
        match resultado {
            Ok(r) => {
                self.relatorio = Some(r);
                self.erro = None;
            }
            Err(erro) => {
                self.relatorio = None;
                self.erro = Some(erro.to_string());
            }
        }
        self.montar_linhas();
    }

    /// Converte as seções em linhas de texto, como na CLI.
    fn montar_linhas(&mut self) {
        self.linhas.clear();
        let Some(r) = &self.relatorio else {
            return;
        };
        let mut omitidas = 0;
        for secao in r.secoes() {
            if secao.detalhe && !self.detalhado {
                omitidas += 1;
                continue;
            }
            if !self.linhas.is_empty() {
                self.linhas.push(linha("", TipoLinha::Texto));
            }
            self.linhas.push(linha(&secao.titulo, TipoLinha::Titulo));
            match &secao.conteudo {
                Conteudo::Pares(pares) => {
                    for texto in saida::pares(pares).lines() {
                        self.linhas.push(linha(texto, TipoLinha::Texto));
                    }
                }
                Conteudo::Tabela { colunas, linhas } => {
                    let vazia = linhas.is_empty();
                    for (i, texto) in saida::tabela(colunas, linhas).lines().enumerate() {
                        let tipo = match i {
                            _ if vazia => TipoLinha::Nota,
                            0 => TipoLinha::Cabecalho,
                            1 => TipoLinha::Separador,
                            _ => TipoLinha::Texto,
                        };
                        self.linhas.push(linha(texto, tipo));
                    }
                }
            }
        }
        if omitidas > 0 {
            self.linhas.push(linha("", TipoLinha::Texto));
            self.linhas.push(linha(
                "(d mostra a lista completa de transações)",
                TipoLinha::Nota,
            ));
        }
        self.rolar(0);
    }

    pub fn tratar_tecla(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        match self.modo {
            Modo::Normal => self.tecla_normal(conn, tecla),
            Modo::Exportar { .. } => self.tecla_exportar(tecla),
            Modo::ConfirmarSobrescrever { .. } => self.tecla_sobrescrever(tecla),
        }
    }

    fn tecla_normal(&mut self, conn: &Connection, tecla: KeyEvent) -> Efeito {
        let pagina = self.altura_visivel.get().saturating_sub(1).max(1) as isize;
        match tecla.code {
            KeyCode::Up | KeyCode::Char('k') => self.rolar(-1),
            KeyCode::Down | KeyCode::Char('j') => self.rolar(1),
            KeyCode::PageUp => self.rolar(-pagina),
            KeyCode::PageDown => self.rolar(pagina),
            KeyCode::Home => self.rolar(isize::MIN),
            KeyCode::End => self.rolar(isize::MAX),
            KeyCode::Tab | KeyCode::BackTab => {
                let total = TipoRelatorio::TODOS.len();
                let atual = TipoRelatorio::TODOS
                    .iter()
                    .position(|t| *t == self.tipo)
                    .unwrap_or(0);
                let passo = if tecla.code == KeyCode::Tab {
                    1
                } else {
                    total - 1
                };
                self.tipo = TipoRelatorio::TODOS[(atual + passo) % total];
                self.regerar(conn);
            }
            KeyCode::Left | KeyCode::Char('h') => return self.mudar_periodo(conn, false),
            KeyCode::Right | KeyCode::Char('l') => return self.mudar_periodo(conn, true),
            KeyCode::Char('p') => {
                self.escopo = match self.escopo {
                    Escopo::Mes => Escopo::Ano,
                    Escopo::Ano => Escopo::Tudo,
                    Escopo::Tudo => Escopo::Mes,
                };
                self.regerar(conn);
            }
            KeyCode::Char('d') => {
                self.detalhado = !self.detalhado;
                self.montar_linhas();
            }
            KeyCode::Char('e') => return self.abrir_exportacao(),
            KeyCode::Esc => return Efeito::Voltar,
            _ => return Efeito::NaoTratada,
        }
        Efeito::Nenhum
    }

    /// Gera de novo e volta ao topo (outro relatório ou período).
    fn regerar(&mut self, conn: &Connection) {
        self.gerar(conn);
        self.rolagem = 0;
    }

    fn rolar(&mut self, passo: isize) {
        let maximo = self
            .linhas
            .len()
            .saturating_sub(self.altura_visivel.get().max(1));
        self.rolagem = self.rolagem.saturating_add_signed(passo).min(maximo);
    }

    /// ←/→: mês ou ano anterior/seguinte. Em "todo o período" não há para
    /// onde ir; o aviso sugere `p`.
    fn mudar_periodo(&mut self, conn: &Connection, para_frente: bool) -> Efeito {
        let novo = match self.escopo {
            Escopo::Mes => mes_vizinho(self.mes, para_frente),
            Escopo::Ano => {
                let ano = self.mes.inicio.year() + if para_frente { 1 } else { -1 };
                Periodo::mes(ano, self.mes.inicio.month())
            }
            Escopo::Tudo => {
                return Efeito::Aviso(Aviso::Erro(
                    "o relatório já cobre todo o período; p muda para mês ou ano".into(),
                ));
            }
        };
        match novo {
            Ok(mes) => {
                self.mes = mes;
                self.regerar(conn);
                Efeito::Nenhum
            }
            Err(erro) => Efeito::Aviso(Aviso::Erro(format!(
                "não foi possível mudar o período: {erro}"
            ))),
        }
    }

    fn abrir_exportacao(&mut self) -> Efeito {
        let Some(r) = &self.relatorio else {
            return Efeito::Aviso(Aviso::Erro("não há relatório para exportar".into()));
        };
        let formato = FormatoExportacao::Pdf;
        self.modo = Modo::Exportar {
            formato,
            arquivo: exportadores::nome_padrao(r, formato),
        };
        Efeito::Nenhum
    }

    fn tecla_exportar(&mut self, tecla: KeyEvent) -> Efeito {
        let Modo::Exportar { formato, arquivo } = &mut self.modo else {
            return Efeito::Nenhum;
        };
        match tecla.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab => {
                let atual = FORMATOS.iter().position(|f| f == formato).unwrap_or(0);
                let passo = if matches!(tecla.code, KeyCode::Left | KeyCode::BackTab) {
                    FORMATOS.len() - 1
                } else {
                    1
                };
                *formato = FORMATOS[(atual + passo) % FORMATOS.len()];
                *arquivo = trocar_extensao(arquivo, *formato);
            }
            KeyCode::Enter => {
                let (formato, arquivo) = (*formato, arquivo.clone());
                if arquivo.trim().is_empty() {
                    return Efeito::Aviso(Aviso::Erro("informe o nome do arquivo".into()));
                }
                let caminho = expandir_caminho(arquivo.trim());
                if caminho.exists() {
                    self.modo = Modo::ConfirmarSobrescrever {
                        formato,
                        arquivo,
                        caminho,
                    };
                    return Efeito::Nenhum;
                }
                return self.exportar(formato, &arquivo, &caminho, false);
            }
            _ => {
                campo::editar(arquivo, &tecla, MAX_CAMINHO);
            }
        }
        Efeito::Nenhum
    }

    fn tecla_sobrescrever(&mut self, tecla: KeyEvent) -> Efeito {
        let Modo::ConfirmarSobrescrever {
            formato,
            arquivo,
            caminho,
        } = self.modo.clone()
        else {
            return Efeito::Nenhum;
        };
        match tecla.code {
            KeyCode::Char('s' | 'S') => self.exportar(formato, &arquivo, &caminho, true),
            // Volta ao formulário, para escolher outro nome.
            KeyCode::Esc | KeyCode::Char('n' | 'N') => {
                self.modo = Modo::Exportar { formato, arquivo };
                Efeito::Nenhum
            }
            _ => Efeito::Nenhum,
        }
    }

    /// Grava o arquivo (permissão 0600, como na CLI). Em caso de erro, o
    /// formulário continua aberto para corrigir o caminho.
    fn exportar(
        &mut self,
        formato: FormatoExportacao,
        arquivo: &str,
        caminho: &Path,
        sobrescrever: bool,
    ) -> Efeito {
        let Some(r) = &self.relatorio else {
            self.modo = Modo::Normal;
            return Efeito::Aviso(Aviso::Erro("não há relatório para exportar".into()));
        };
        match exportadores::exportar(r, formato, caminho, sobrescrever) {
            Ok(()) => {
                self.modo = Modo::Normal;
                let absoluto = std::path::absolute(caminho).unwrap_or_else(|_| caminho.into());
                Efeito::Aviso(Aviso::Info(format!(
                    "Exportado para {}. O arquivo tem dados pessoais: guarde-o com cuidado.",
                    absoluto.display()
                )))
            }
            Err(erro) => {
                self.modo = Modo::Exportar {
                    formato,
                    arquivo: arquivo.into(),
                };
                Efeito::Aviso(Aviso::Erro(format!("não foi possível exportar: {erro}")))
            }
        }
    }
}

fn linha(texto: &str, tipo: TipoLinha) -> LinhaRelatorio {
    LinhaRelatorio {
        texto: texto.into(),
        tipo,
    }
}

/// Troca a extensão se o nome terminar numa extensão conhecida; nomes
/// escolhidos pelo usuário sem extensão ficam como estão.
fn trocar_extensao(arquivo: &str, formato: FormatoExportacao) -> String {
    for antigo in FORMATOS {
        let sufixo = format!(".{}", antigo.extensao());
        let Some(corte) = arquivo.len().checked_sub(sufixo.len()) else {
            continue;
        };
        if arquivo.is_char_boundary(corte) && arquivo[corte..].eq_ignore_ascii_case(&sufixo) {
            return format!("{}.{}", &arquivo[..corte], formato.extensao());
        }
    }
    arquivo.into()
}

/// `~` e `~/…` apontam para a pasta pessoal, como no shell.
fn expandir_caminho(texto: &str) -> PathBuf {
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
    use crate::relatorios::testes::banco_com_dados;
    use crate::testes_util::PastaTemporaria;
    use crate::tui::app::testes::tecla;

    fn tela() -> (Connection, TelaRelatorios) {
        let conn = banco_com_dados();
        let tela = TelaRelatorios::nova(&conn, Periodo::mes(2026, 12).unwrap());
        (conn, tela)
    }

    fn enviar(conn: &Connection, tela: &mut TelaRelatorios, codes: &[KeyCode]) -> Efeito {
        let mut efeito = Efeito::Nenhum;
        for code in codes {
            efeito = tela.tratar_tecla(conn, tecla(*code));
        }
        efeito
    }

    fn texto(tela: &TelaRelatorios) -> String {
        tela.linhas
            .iter()
            .map(|l| l.texto.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Prepara o formulário de exportação com um caminho dentro de `pasta`.
    fn preencher_caminho(conn: &Connection, tela: &mut TelaRelatorios, caminho: &Path) {
        enviar(conn, tela, &[KeyCode::Char('e')]);
        let Modo::Exportar { arquivo, .. } = &mut tela.modo else {
            panic!("formulário não abriu");
        };
        arquivo.clear();
        for c in caminho.to_str().unwrap().chars() {
            tela.tratar_tecla(conn, tecla(KeyCode::Char(c)));
        }
    }

    #[test]
    fn abre_no_resumo_do_mes_com_o_texto_da_cli() {
        let (_conn, tela) = tela();
        assert_eq!(tela.tipo, TipoRelatorio::Resumo);
        assert_eq!(tela.descricao_periodo(), "dezembro/2026");
        let texto = texto(&tela);
        assert!(texto.contains("R$ 4.670,00"), "{texto}");
        assert!(texto.contains("d mostra a lista completa"));
        assert_eq!(tela.linhas[0].tipo, TipoLinha::Titulo);
        assert!(tela.linhas.iter().any(|l| l.tipo == TipoLinha::Cabecalho));
    }

    #[test]
    fn detalhe_mostra_a_lista_completa() {
        let (conn, mut tela) = tela();
        let antes = tela.linhas.len();
        enviar(&conn, &mut tela, &[KeyCode::Char('d')]);
        assert!(tela.linhas.len() > antes);
        assert!(texto(&tela).contains("Transações"));
        assert!(!texto(&tela).contains("d mostra"));
    }

    #[test]
    fn troca_tipo_e_periodo() {
        let (conn, mut tela) = tela();
        enviar(&conn, &mut tela, &[KeyCode::Tab]);
        assert_eq!(tela.tipo, TipoRelatorio::Receitas);
        enviar(&conn, &mut tela, &[KeyCode::BackTab, KeyCode::BackTab]);
        assert_eq!(tela.tipo, TipoRelatorio::Historico, "volta pelo fim");

        enviar(&conn, &mut tela, &[KeyCode::Tab, KeyCode::Left]);
        assert_eq!(tela.descricao_periodo(), "novembro/2026");
        assert!(texto(&tela).contains("R$ 4.600,00"), "{}", texto(&tela));

        enviar(&conn, &mut tela, &[KeyCode::Char('p')]);
        assert_eq!(tela.descricao_periodo(), "2026");
        enviar(&conn, &mut tela, &[KeyCode::Right]);
        assert_eq!(tela.descricao_periodo(), "2027");
        enviar(&conn, &mut tela, &[KeyCode::Char('p')]);
        assert_eq!(tela.descricao_periodo(), "todo o período");
        let efeito = enviar(&conn, &mut tela, &[KeyCode::Left]);
        assert!(matches!(efeito, Efeito::Aviso(Aviso::Erro(_))));
        enviar(&conn, &mut tela, &[KeyCode::Char('p')]);
        assert_eq!(tela.descricao_periodo(), "novembro/2027", "mês guardado");
    }

    #[test]
    fn erro_de_geracao_aparece_no_lugar_do_texto() {
        let conn = crate::banco::abrir_em_memoria().unwrap();
        let mut tela = TelaRelatorios::nova(&conn, Periodo::mes(2026, 12).unwrap());
        assert!(tela.relatorio.is_some(), "resumo vazio é válido");
        // Comparação de todo o período sem transações: não há mês de referência.
        tela.tipo = TipoRelatorio::Comparacao;
        tela.escopo = Escopo::Tudo;
        tela.gerar(&conn);
        assert!(tela.relatorio.is_none());
        assert!(tela.erro.as_deref().unwrap().contains("importe um extrato"));
        let efeito = enviar(&conn, &mut tela, &[KeyCode::Char('e')]);
        assert!(matches!(efeito, Efeito::Aviso(Aviso::Erro(_))));
        assert_eq!(tela.modo, Modo::Normal);
    }

    #[test]
    fn rolagem_respeita_a_altura_visivel() {
        let (conn, mut tela) = tela();
        tela.altura_visivel.set(5);
        let maximo = tela.linhas.len() - 5;
        enviar(&conn, &mut tela, &[KeyCode::End]);
        assert_eq!(tela.rolagem, maximo);
        enviar(&conn, &mut tela, &[KeyCode::Down, KeyCode::Down]);
        assert_eq!(tela.rolagem, maximo, "não passa do fim");
        enviar(&conn, &mut tela, &[KeyCode::PageUp]);
        assert_eq!(tela.rolagem, maximo - 4);
        enviar(&conn, &mut tela, &[KeyCode::Home]);
        assert_eq!(tela.rolagem, 0);
        enviar(&conn, &mut tela, &[KeyCode::End, KeyCode::Tab]);
        assert_eq!(tela.rolagem, 0, "outro relatório começa no topo");
    }

    #[test]
    fn exportacao_sugere_nome_e_troca_extensao() {
        let (conn, mut tela) = tela();
        enviar(&conn, &mut tela, &[KeyCode::Char('e')]);
        assert_eq!(
            tela.modo,
            Modo::Exportar {
                formato: FormatoExportacao::Pdf,
                arquivo: "lampard-resumo-2026-12.pdf".into()
            }
        );
        enviar(&conn, &mut tela, &[KeyCode::Right]);
        assert!(
            matches!(&tela.modo, Modo::Exportar { formato: FormatoExportacao::Csv, arquivo } if arquivo == "lampard-resumo-2026-12.csv")
        );
        enviar(&conn, &mut tela, &[KeyCode::Left, KeyCode::Left]);
        assert!(
            matches!(&tela.modo, Modo::Exportar { formato: FormatoExportacao::Json, arquivo } if arquivo.ends_with(".json"))
        );
        enviar(&conn, &mut tela, &[KeyCode::Esc]);
        assert_eq!(tela.modo, Modo::Normal);
    }

    #[test]
    fn exporta_e_pede_confirmacao_para_sobrescrever() {
        let pasta = PastaTemporaria::nova();
        let destino = pasta.caminho().join("sub").join("resumo.pdf");
        let (conn, mut tela) = tela();

        preencher_caminho(&conn, &mut tela, &destino);
        let efeito = enviar(&conn, &mut tela, &[KeyCode::Enter]);
        assert!(
            matches!(&efeito, Efeito::Aviso(Aviso::Info(t)) if t.contains("resumo.pdf") && t.contains("dados pessoais")),
            "{efeito:?}"
        );
        assert_eq!(tela.modo, Modo::Normal);
        let conteudo = std::fs::read(&destino).unwrap();
        assert!(conteudo.starts_with(b"%PDF-"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modo = std::fs::metadata(&destino).unwrap().permissions().mode();
            assert_eq!(modo & 0o777, 0o600, "arquivo privado");
        }

        // De novo, para o mesmo arquivo: pede confirmação.
        std::fs::write(&destino, b"antigo").unwrap();
        preencher_caminho(&conn, &mut tela, &destino);
        enviar(&conn, &mut tela, &[KeyCode::Enter]);
        assert!(matches!(tela.modo, Modo::ConfirmarSobrescrever { .. }));
        enviar(&conn, &mut tela, &[KeyCode::Enter, KeyCode::Char('n')]);
        assert!(
            matches!(tela.modo, Modo::Exportar { .. }),
            "n volta ao formulário"
        );
        assert_eq!(std::fs::read(&destino).unwrap(), b"antigo", "nada mudou");

        enviar(&conn, &mut tela, &[KeyCode::Enter, KeyCode::Char('s')]);
        assert_eq!(tela.modo, Modo::Normal);
        assert!(std::fs::read(&destino).unwrap().starts_with(b"%PDF-"));
    }

    #[test]
    fn erro_ao_gravar_mantem_o_formulario() {
        let pasta = PastaTemporaria::nova();
        let (conn, mut tela) = tela();
        // Uma pasta no lugar do arquivo: não dá para gravar.
        preencher_caminho(&conn, &mut tela, pasta.caminho());
        enviar(&conn, &mut tela, &[KeyCode::Enter]);
        // Já existe (é a pasta): confirma e a gravação falha.
        let efeito = enviar(&conn, &mut tela, &[KeyCode::Char('s')]);
        assert!(
            matches!(&efeito, Efeito::Aviso(Aviso::Erro(t)) if t.starts_with("não foi possível exportar")),
            "{efeito:?}"
        );
        assert!(matches!(tela.modo, Modo::Exportar { .. }));

        let Modo::Exportar { arquivo, .. } = &mut tela.modo else {
            unreachable!()
        };
        arquivo.clear();
        assert!(matches!(
            enviar(&conn, &mut tela, &[KeyCode::Enter]),
            Efeito::Aviso(Aviso::Erro(_))
        ));
    }

    #[test]
    fn caminhos_com_til_e_extensoes() {
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            assert_eq!(
                expandir_caminho("~/x.pdf"),
                PathBuf::from(&home).join("x.pdf")
            );
            assert_eq!(expandir_caminho("~"), PathBuf::from(home));
        }
        assert_eq!(expandir_caminho("a/~/b"), PathBuf::from("a/~/b"));
        assert_eq!(
            trocar_extensao("Relatorio.PDF", FormatoExportacao::Csv),
            "Relatorio.csv"
        );
        assert_eq!(
            trocar_extensao("sem-extensao", FormatoExportacao::Json),
            "sem-extensao"
        );
    }
}
