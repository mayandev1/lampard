//! Tela Importar: histórico de importações, formulário do arquivo, prévia
//! rolável e confirmação.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, Paragraph, Row, Table, Wrap};

use super::janelas::{self, Campo};
use crate::tui::app::{App, Foco};
use crate::tui::estilo;
use crate::tui::importar::{Modo, TelaImportar};

pub fn desenhar(frame: &mut Frame, area: Rect, app: &App) {
    let tela = &app.importar;
    let focado = app.foco == Foco::Conteudo;
    match tela.modo {
        Modo::Normal | Modo::Arquivo => desenhar_inicio(frame, area, tela, focado),
        Modo::Previa | Modo::Confirmar => desenhar_previa(frame, area, tela, focado),
    }
    match tela.modo {
        Modo::Arquivo => desenhar_formulario(frame, area, tela),
        Modo::Confirmar => desenhar_confirmacao(frame, area, tela),
        Modo::Normal | Modo::Previa => {}
    }
}

fn desenhar_inicio(frame: &mut Frame, area: Rect, tela: &TelaImportar, focado: bool) {
    let bloco = Block::bordered()
        .border_style(estilo::borda(focado))
        .title(Span::styled(" Importar ", estilo::TITULO));
    let interno = bloco.inner(area);
    frame.render_widget(bloco, area);

    let [texto, historico] =
        Layout::vertical([Constraint::Length(5), Constraint::Fill(1)]).areas(interno);
    let acao = if focado {
        "i escolhe o arquivo."
    } else {
        "Enter entra na tela; i escolhe o arquivo."
    };
    let linhas = vec![
        Line::from("Extratos CSV ou planilhas Excel (.xlsx/.xls). As colunas são"),
        Line::from("detectadas pelo cabeçalho e nada é gravado antes da confirmação."),
        Line::styled(acao, estilo::BARRA),
        Line::styled(
            "Para mapear colunas, separador ou aba: lampard importar --help",
            estilo::SUAVE,
        ),
    ];
    frame.render_widget(Paragraph::new(linhas).wrap(Wrap { trim: false }), texto);
    desenhar_historico(frame, historico, tela);
}

fn desenhar_historico(frame: &mut Frame, area: Rect, tela: &TelaImportar) {
    let bloco = Block::bordered().title(Span::styled(
        format!(" Importações anteriores ({}) ", tela.historico.len()),
        estilo::TITULO,
    ));
    if tela.historico.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::styled("Nenhuma importação ainda.", estilo::SUAVE)).block(bloco),
            area,
        );
        return;
    }
    let direita = |texto: String| Cell::from(Line::from(texto).right_aligned());
    let cabecalho = Row::new(vec![
        direita("#".into()),
        Cell::from("Data"),
        Cell::from("Arquivo"),
        direita("Linhas".into()),
        direita("Novas".into()),
        direita("Dupl.".into()),
        direita("Erros".into()),
    ])
    .style(estilo::TITULO);
    let linhas = tela.historico.iter().map(|i| {
        Row::new(vec![
            direita(i.id.to_string()),
            Cell::from(i.importada_em.format("%d/%m/%Y %H:%M").to_string()),
            Cell::from(i.arquivo.as_str()),
            direita(i.total_linhas.to_string()),
            direita(i.importadas.to_string()),
            direita(i.duplicadas.to_string()),
            // Linhas com erro chamam a atenção.
            Cell::from(Line::from(i.com_erro.to_string()).right_aligned().style(
                if i.com_erro > 0 {
                    estilo::ALERTA
                } else {
                    Style::new()
                },
            )),
        ])
    });
    let tabela = Table::new(
        linhas,
        [
            Constraint::Length(4),
            Constraint::Length(16),
            Constraint::Fill(1),
            Constraint::Length(6),
            Constraint::Length(6),
            Constraint::Length(5),
            Constraint::Length(5),
        ],
    )
    .header(cabecalho)
    .block(bloco);
    frame.render_widget(tabela, area);
}

fn desenhar_formulario(frame: &mut Frame, area: Rect, tela: &TelaImportar) {
    let sinal = if tela.positivo_e_despesa {
        "despesas"
    } else {
        "receitas"
    };
    janelas::formulario(
        frame,
        area,
        "Importar arquivo",
        "ler",
        &[
            Campo {
                rotulo: "Arquivo",
                valor: tela.arquivo.clone(),
                editavel: true,
                dica: ".csv, .xlsx ou .xls; ~ é a pasta pessoal",
            },
            Campo {
                rotulo: "Positivos",
                valor: format!("◀ {sinal} ▶"),
                editavel: false,
                dica: "← → muda; despesas em faturas de cartão",
            },
        ],
    );
}

fn desenhar_previa(frame: &mut Frame, area: Rect, tela: &TelaImportar, focado: bool) {
    let mut bloco = Block::bordered()
        .border_style(estilo::borda(focado))
        .title(Span::styled(" Prévia da importação ", estilo::TITULO));
    let interno = bloco.inner(area);
    let [aviso, _, texto] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(interno);
    // A tela informa ao estado quantas linhas cabem, para limitar a rolagem.
    tela.altura_visivel.set(texto.height as usize);

    let total = tela.linhas.len();
    let altura = texto.height as usize;
    let inicio = tela.rolagem.min(total.saturating_sub(altura));
    if total > altura {
        let fim = (inicio + altura).min(total);
        bloco = bloco.title_bottom(
            Line::from(format!(" linhas {}–{fim} de {total} ", inicio + 1)).right_aligned(),
        );
    }
    frame.render_widget(bloco, area);

    let a_gravar = tela.a_gravar();
    let situacao = if a_gravar == 0 {
        Line::styled(
            "Nada foi gravado. Nenhuma linha nova para importar.",
            estilo::ALERTA,
        )
    } else {
        Line::styled(
            format!("Nada foi gravado ainda. Enter importa {a_gravar} transação(ões)."),
            estilo::BARRA.patch(estilo::TITULO),
        )
    };
    frame.render_widget(situacao, aviso);

    let linhas: Vec<Line> = tela
        .linhas
        .iter()
        .skip(inicio)
        .take(altura)
        .map(|l| Line::styled(l.as_str(), estilo_da_linha(l)))
        .collect();
    // Sem quebra de linha, como nos relatórios: tabelas largas são cortadas.
    frame.render_widget(Paragraph::new(linhas), texto);
}

/// Destaca títulos, separadores e erros do texto da prévia (o mesmo da CLI).
fn estilo_da_linha(linha: &str) -> Style {
    if linha.starts_with("  linha ") {
        estilo::DESPESA
    } else if linha.starts_with('─') {
        estilo::SUAVE
    } else if !linha.starts_with(' ') && linha.ends_with(':') {
        estilo::TITULO
    } else {
        Style::new()
    }
}

fn desenhar_confirmacao(frame: &mut Frame, area: Rect, tela: &TelaImportar) {
    let Some(previa) = &tela.previa else {
        return;
    };
    let ignoradas = previa.registros.len() - tela.a_gravar();
    janelas::confirmacao(
        frame,
        area,
        "Confirmar importação",
        vec![
            Line::styled(
                format!(
                    "Importar {} transação(ões) de {}?",
                    tela.a_gravar(),
                    previa.arquivo
                ),
                estilo::TITULO,
            ),
            Line::from(format!(
                "Duplicadas ignoradas: {ignoradas}. Linhas com erro: {}.",
                previa.erros.len()
            )),
            Line::styled("Tudo é gravado de uma vez, ou nada.", estilo::SUAVE),
        ],
    );
}

#[cfg(test)]
mod testes {
    use ratatui::crossterm::event::KeyCode;

    use crate::banco::abrir_em_memoria;
    use crate::modelos::Periodo;
    use crate::testes_util::PastaTemporaria;
    use crate::tui::App;
    use crate::tui::app::testes::tecla;
    use crate::tui::telas::testes::texto_da_tela;

    fn enviar(app: &mut App, texto: &str) {
        for c in texto.chars() {
            app.tratar_tecla(tecla(KeyCode::Char(c)));
        }
    }

    #[test]
    fn fluxo_completo_na_tela() {
        let pasta = PastaTemporaria::nova();
        let arquivo = pasta.caminho().join("extrato.csv");
        std::fs::write(
            &arquivo,
            "Data;Descrição;Valor\n01/11/2026;Salário;5.000,00\n03/11/2026;Mercado;-90,00\n",
        )
        .unwrap();
        let mut app = App::novo(abrir_em_memoria().unwrap()).unwrap();

        app.tratar_tecla(tecla(KeyCode::Char('2')));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("Nenhuma importação ainda"), "{tela}");
        assert!(tela.contains("Enter abrir"));

        app.tratar_tecla(tecla(KeyCode::Enter));
        app.tratar_tecla(tecla(KeyCode::Char('i')));
        enviar(&mut app, arquivo.to_str().unwrap());
        let tela = texto_da_tela(&app, 100, 30);
        assert!(
            tela.contains("Importar arquivo") && tela.contains("◀ receitas ▶"),
            "{tela}"
        );

        app.tratar_tecla(tecla(KeyCode::Enter));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("Prévia da importação"), "{tela}");
        assert!(tela.contains("Enter importa 2 transação(ões)"));
        assert!(tela.contains("Mercado"));

        app.tratar_tecla(tecla(KeyCode::Enter));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("Confirmar importação"), "{tela}");

        app.tratar_tecla(tecla(KeyCode::Char('s')));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(tela.contains("Importação #1 concluída"), "{tela}");
        assert!(tela.contains("extrato.csv"), "histórico: {tela}");

        // Primeira importação: as telas passam para o mês importado.
        assert!(!app.banco_vazio);
        assert_eq!(app.periodo, Periodo::mes(2026, 11).unwrap());
        assert_eq!(app.dashboard.transacoes.len(), 2);
        assert_eq!(app.transacoes.lista.len(), 2);
        app.tratar_tecla(tecla(KeyCode::Char('1')));
        let tela = texto_da_tela(&app, 100, 30);
        assert!(
            tela.contains("novembro/2026") || tela.contains("novembro de 2026"),
            "{tela}"
        );
    }
}
