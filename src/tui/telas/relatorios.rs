//! Tela de Relatórios: seletores de tipo e período, texto rolável e as
//! janelas de exportação.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use super::janelas::{self, Campo};
use crate::tui::app::{App, Foco};
use crate::tui::estilo;
use crate::tui::relatorios::{Modo, TelaRelatorios, TipoLinha};

pub fn desenhar(frame: &mut Frame, area: Rect, app: &App) {
    let tela = &app.relatorios;
    let focado = app.foco == Foco::Conteudo;
    let titulo = tela
        .relatorio
        .as_ref()
        .map_or_else(|| tela.tipo.titulo().to_string(), |r| r.titulo.clone());
    let mut bloco = Block::bordered()
        .border_style(estilo::borda(focado))
        .title(Span::styled(format!(" {titulo} "), estilo::TITULO));

    let interno = bloco.inner(area);
    let [seletores, _, texto] = Layout::vertical([
        Constraint::Length(2),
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

    desenhar_seletores(frame, seletores, tela);
    desenhar_texto(frame, texto, tela, inicio);
    desenhar_janela(frame, area, tela);
}

fn desenhar_seletores(frame: &mut Frame, area: Rect, tela: &TelaRelatorios) {
    let seletor = |rotulo: &'static str, valor: String, dica: &'static str| {
        Line::from(vec![
            Span::styled(rotulo, estilo::TITULO),
            Span::styled(format!("◀ {valor} ▶"), estilo::BARRA.patch(estilo::TITULO)),
            Span::styled(format!("  {dica}"), estilo::SUAVE),
        ])
    };
    let linhas = vec![
        seletor("Relatório  ", tela.tipo.titulo().into(), "Tab muda"),
        seletor(
            "Período    ",
            tela.descricao_periodo(),
            "← → muda · p mês/ano/tudo",
        ),
    ];
    frame.render_widget(Paragraph::new(linhas), area);
}

fn desenhar_texto(frame: &mut Frame, area: Rect, tela: &TelaRelatorios, inicio: usize) {
    if let Some(erro) = &tela.erro {
        let texto = vec![
            Line::styled("Não foi possível gerar este relatório:", estilo::ERRO),
            Line::from(erro.as_str()),
        ];
        frame.render_widget(Paragraph::new(texto).wrap(Wrap { trim: false }), area);
        return;
    }
    let linhas: Vec<Line> = tela
        .linhas
        .iter()
        .skip(inicio)
        .take(area.height as usize)
        .map(|l| {
            let estilo_linha = match l.tipo {
                TipoLinha::Titulo => estilo::BARRA.patch(estilo::TITULO),
                TipoLinha::Cabecalho => estilo::TITULO,
                TipoLinha::Separador | TipoLinha::Nota => estilo::SUAVE,
                TipoLinha::Texto => Style::new(),
            };
            Line::styled(l.texto.as_str(), estilo_linha)
        })
        .collect();
    // Sem quebra de linha: tabelas largas são cortadas à direita, como num
    // terminal, em vez de embaralhar as colunas.
    frame.render_widget(Paragraph::new(linhas), area);
}

fn desenhar_janela(frame: &mut Frame, area: Rect, tela: &TelaRelatorios) {
    match &tela.modo {
        Modo::Normal => {}
        Modo::Exportar { formato, arquivo } => janelas::formulario(
            frame,
            area,
            "Exportar relatório",
            "exportar",
            &[
                Campo {
                    rotulo: "Formato",
                    valor: format!("◀ {} ▶", formato.extensao().to_uppercase()),
                    editavel: false,
                    dica: "← → muda o formato",
                },
                Campo {
                    rotulo: "Arquivo",
                    valor: arquivo.clone(),
                    editavel: true,
                    dica: "relativo à pasta atual; ~ é a pasta pessoal",
                },
            ],
        ),
        Modo::ConfirmarSobrescrever { caminho, .. } => janelas::confirmacao(
            frame,
            area,
            "Arquivo já existe",
            vec![
                Line::from(format!("{} já existe.", caminho.display())),
                Line::from("Substituir pelo relatório atual?"),
                Line::styled("O conteúdo anterior será perdido.", estilo::ALERTA),
            ],
        ),
    }
}

#[cfg(test)]
mod testes {
    use ratatui::crossterm::event::KeyCode;

    use crate::tui::app::testes::{app_com_dados, tecla};
    use crate::tui::app::{App, Foco, ItemMenu};
    use crate::tui::telas::testes::texto_da_tela;

    fn app_em_relatorios() -> App {
        let mut app = app_com_dados();
        app.tratar_tecla(tecla(KeyCode::Char('5')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        assert_eq!(
            (app.item(), app.foco),
            (ItemMenu::Relatorios, Foco::Conteudo)
        );
        app
    }

    #[test]
    fn mostra_seletores_e_o_texto_do_relatorio() {
        let app = app_em_relatorios();
        let tela = texto_da_tela(&app, 110, 40);
        for esperado in [
            "Resumo financeiro — dezembro/2026",
            "Relatório  ◀ Resumo financeiro ▶",
            "Período    ◀ dezembro/2026 ▶",
            "Saldo",
            "R$ 4.670,00",
            "Despesas por categoria",
            "e exportar",
        ] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }
    }

    #[test]
    fn rola_e_indica_as_linhas_visiveis() {
        let mut app = app_em_relatorios();
        app.tratar_tecla(tecla(KeyCode::Char('d')));
        let tela = texto_da_tela(&app, 100, 18);
        assert!(tela.contains("linhas 1–"), "{tela}");
        app.tratar_tecla(tecla(KeyCode::End));
        let tela = texto_da_tela(&app, 100, 18);
        let total = app.relatorios.linhas.len();
        assert!(tela.contains(&format!("de {total} ")), "{tela}");
        assert!(!tela.contains("linhas 1–"), "rolou até o fim:\n{tela}");
    }

    #[test]
    fn erro_de_geracao_aparece_na_tela() {
        let mut app = App::novo(crate::banco::abrir_em_memoria().unwrap()).unwrap();
        app.tratar_tecla(tecla(KeyCode::Char('5')));
        app.tratar_tecla(tecla(KeyCode::Enter));
        for _ in 0..5 {
            app.tratar_tecla(tecla(KeyCode::Tab)); // até Comparação
        }
        app.tratar_tecla(tecla(KeyCode::Char('p')));
        app.tratar_tecla(tecla(KeyCode::Char('p'))); // todo o período
        let tela = texto_da_tela(&app, 110, 30);
        assert!(tela.contains("Não foi possível gerar"), "{tela}");
        assert!(tela.contains("importe um extrato"));
    }

    #[test]
    fn janela_de_exportacao() {
        let mut app = app_em_relatorios();
        app.tratar_tecla(tecla(KeyCode::Char('e')));
        let tela = texto_da_tela(&app, 110, 30);
        for esperado in [
            "Exportar relatório",
            "◀ PDF ▶",
            "lampard-resumo-2026-12.pdf",
            "~ é a pasta pessoal",
            "Enter exportar",
        ] {
            assert!(tela.contains(esperado), "falta {esperado:?}:\n{tela}");
        }
    }
}
