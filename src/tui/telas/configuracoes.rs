//! Tela Configurações: dados do banco, integridade e backup.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use super::janelas::{self, Campo};
use crate::tui::app::{App, Foco};
use crate::tui::configuracoes::Modo;
use crate::tui::estilo;

pub fn desenhar(frame: &mut Frame, area: Rect, app: &App) {
    let tela = &app.configuracoes;
    let focado = app.foco == Foco::Conteudo;
    let titulo_secao =
        |texto: &'static str| Line::styled(texto, estilo::BARRA.patch(estilo::TITULO));

    let mut pares = vec![(
        "Arquivo".to_string(),
        tela.caminho
            .as_ref()
            .map_or_else(|| "(em memória)".into(), |c| c.display().to_string()),
    )];
    pares.extend(tela.info.iter().cloned());
    let largura = pares
        .iter()
        .map(|(r, _)| r.chars().count())
        .max()
        .unwrap_or(0);

    let mut linhas = vec![titulo_secao("Banco de dados")];
    linhas.extend(pares.into_iter().map(|(rotulo, valor)| {
        Line::from(vec![
            Span::styled(format!("{rotulo:<largura$}  "), estilo::TITULO),
            Span::raw(valor),
        ])
    }));

    linhas.extend([Line::from(""), titulo_secao("Integridade")]);
    match &tela.verificacao {
        None => linhas.push(Line::styled(
            "Ainda não verificada nesta sessão (tecla v).",
            estilo::SUAVE,
        )),
        Some(v) if v.problemas.is_empty() => linhas.push(Line::styled(
            format!("✔ Íntegro (verificado às {}).", v.hora.format("%H:%M:%S")),
            estilo::RECEITA,
        )),
        Some(v) => {
            linhas.push(Line::styled(
                format!(
                    "✘ {} problema(s) (verificado às {}):",
                    v.problemas.len(),
                    v.hora.format("%H:%M:%S")
                ),
                estilo::ERRO,
            ));
            linhas.extend(v.problemas.iter().map(|p| Line::from(format!("  {p}"))));
        }
    }

    linhas.extend([
        Line::from(""),
        titulo_secao("Backup"),
        Line::from("b cria uma cópia do banco, legível só por você; nunca substitui"),
        Line::from("um arquivo existente."),
        Line::styled(
            "Para restaurar, use a CLI (ela guarda antes o estado atual):",
            estilo::SUAVE,
        ),
        Line::styled("  lampard backup restaurar ARQUIVO", estilo::SUAVE),
    ]);

    let bloco = Block::bordered()
        .border_style(estilo::borda(focado))
        .title(Span::styled(" Configurações ", estilo::TITULO));
    frame.render_widget(
        Paragraph::new(linhas)
            .block(bloco)
            .wrap(Wrap { trim: false }),
        area,
    );

    if let Modo::Backup { destino } = &tela.modo {
        janelas::formulario(
            frame,
            area,
            "Criar backup",
            "criar",
            &[Campo {
                rotulo: "Destino",
                valor: destino.clone(),
                editavel: true,
                dica: "~ é a pasta pessoal; a pasta é criada se faltar",
            }],
        );
    }
}

#[cfg(test)]
mod testes {
    use ratatui::crossterm::event::KeyCode;

    use crate::tui::app::testes::{app_com_dados, tecla};
    use crate::tui::telas::testes::texto_da_tela;

    #[test]
    fn mostra_dados_verificacao_e_backup() {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('6')));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("(em memória)"), "{tela}");
        assert!(tela.contains("Versão do esquema"));
        assert!(tela.contains("Ainda não verificada"));
        assert!(tela.contains("lampard backup restaurar"));

        app.tratar_tecla(tecla(KeyCode::Enter));
        app.tratar_tecla(tecla(KeyCode::Char('v')));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("✔ Íntegro"), "{tela}");

        app.tratar_tecla(tecla(KeyCode::Char('b')));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(
            tela.contains("Criar backup") && tela.contains("backups"),
            "{tela}"
        );
    }
}
