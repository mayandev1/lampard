//! Jornada completa: todos os módulos trabalhando juntos no mesmo banco.
//!
//! Os outros testes conferem cada comando isoladamente. Aqui o caminho é o
//! de um usuário de verdade: importar (CSV e Excel), organizar categorias e
//! regras, corrigir à mão, ver relatórios, exportar, fazer backup e
//! restaurar. Também confere que a TUI e a CLI enxergam e produzem o mesmo.

mod comum;

use std::path::Path;

use comum::{PastaTemporaria, erro, extrato_exemplo, lampard, texto};
use lampard::banco;
use lampard::tui::App;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

/// Executa e exige sucesso; devolve a saída padrão.
fn ok(pasta: &Path, args: &[&str]) -> String {
    let saida = lampard(pasta, args);
    assert!(
        saida.status.success(),
        "lampard {args:?} falhou:\n{}",
        erro(&saida)
    );
    texto(&saida)
}

/// Valor de uma linha "Rótulo   valor" do `lampard banco info`.
fn info(pasta: &Path, rotulo: &str) -> String {
    ok(pasta, &["banco", "info"])
        .lines()
        .find_map(|l| l.strip_prefix(rotulo))
        .unwrap_or_else(|| panic!("{rotulo} não aparece no banco info"))
        .trim()
        .to_string()
}

/// Linhas de dados de `transacoes listar`: as que começam pelo id (ficam
/// de fora cabeçalho, separador e a legenda do `*`).
fn transacoes(pasta: &Path, filtros: &[&str]) -> Vec<String> {
    let mut args = vec!["transacoes", "listar", "--limite", "500"];
    args.extend_from_slice(filtros);
    ok(pasta, &args)
        .lines()
        .skip(2)
        .filter(|l| {
            l.split_whitespace()
                .next()
                .is_some_and(|id| id.parse::<i64>().is_ok())
        })
        .map(String::from)
        .collect()
}

/// Planilha fictícia de janeiro/2027, com datas e números nativos do Excel.
fn criar_planilha(caminho: &Path) {
    let mut planilha = Workbook::new();
    let aba = planilha.add_worksheet();
    let formato_data = Format::new().set_num_format("dd/mm/yyyy");
    for (coluna, titulo) in ["Data", "Descrição", "Valor"].iter().enumerate() {
        aba.write_string(0, coluna as u16, *titulo).unwrap();
    }
    let linhas = [
        (5, "Salário Empresa Fictícia Ltda", 5200.0),
        (18, "Netflix Assinatura", -55.90),
    ];
    for (i, (dia, descricao, valor)) in linhas.iter().enumerate() {
        let linha = i as u32 + 1;
        let data = ExcelDateTime::from_ymd(2027, 1, *dia).unwrap();
        aba.write_datetime_with_format(linha, 0, &data, &formato_data)
            .unwrap();
        aba.write_string(linha, 1, *descricao).unwrap();
        aba.write_number(linha, 2, *valor).unwrap();
    }
    planilha.save(caminho).unwrap();
}

#[test]
fn jornada_completa_pela_cli() {
    let tmp = PastaTemporaria::nova("jornada");
    let p = tmp.caminho();
    let extrato = extrato_exemplo();
    let extrato = extrato.to_str().unwrap();

    // 1. Importa o extrato CSV (out–dez/2026) e uma planilha (jan/2027).
    ok(p, &["importar", extrato, "--sim"]);
    criar_planilha(&p.join("janeiro.xlsx"));
    let saida = ok(p, &["importar", "janeiro.xlsx", "--sim"]);
    assert!(saida.contains("2 importada(s)"), "{saida}");
    assert_eq!(info(p, "Transações"), "34");
    assert_eq!(info(p, "Importações"), "2");

    // As regras padrão categorizam as duas fontes da mesma forma.
    let netflix = transacoes(p, &["--busca", "netflix"]);
    assert_eq!(netflix.len(), 2, "{netflix:?}");
    assert!(netflix.iter().all(|l| l.contains("Lazer")), "{netflix:?}");

    // 2. Nova categoria e regra; reaplicar move as duas, de CSV e Excel.
    ok(
        p,
        &["categorias", "criar", "Streaming", "--tipo", "despesa"],
    );
    ok(
        p,
        &[
            "regras",
            "criar",
            "netflix",
            "--categoria",
            "Streaming",
            "--prioridade",
            "10",
        ],
    );
    ok(p, &["transacoes", "recategorizar"]);
    assert_eq!(transacoes(p, &["--categoria", "Streaming"]).len(), 2);

    // 3. Correção manual sobrevive a uma nova aplicação das regras.
    let padaria = transacoes(p, &["--busca", "Padaria"]);
    let id = padaria[0].split_whitespace().next().unwrap().to_string();
    ok(p, &["transacoes", "categorizar", &id, "Streaming"]);
    ok(p, &["transacoes", "recategorizar"]);
    assert_eq!(transacoes(p, &["--categoria", "Streaming"]).len(), 3);

    // 4. Relatórios refletem tudo isso.
    let categorias = ok(p, &["relatorio", "categorias", "--periodo", "2026-12"]);
    assert!(categorias.contains("Streaming"), "{categorias}");
    let janeiro = ok(p, &["relatorio", "resumo", "--periodo", "2027-01"]);
    for valor in ["R$ 5.200,00", "R$ 55,90", "R$ 5.144,10"] {
        assert!(janeiro.contains(valor), "falta {valor}:\n{janeiro}");
    }

    // 5. Exporta nos três formatos.
    for formato in ["csv", "json", "pdf"] {
        let arquivo = format!("categorias.{formato}");
        ok(
            p,
            &[
                "exportar",
                "-f",
                formato,
                "-r",
                "categorias",
                "--periodo",
                "2026-12",
                "-o",
                &arquivo,
            ],
        );
    }
    let csv = std::fs::read_to_string(p.join("categorias.csv")).unwrap();
    assert!(csv.contains("Streaming"), "{csv}");
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(p.join("categorias.json")).unwrap()).unwrap();
    assert!(json.to_string().contains("Streaming"));
    assert!(
        std::fs::read(p.join("categorias.pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );

    // 6. Backup, uma mudança, restauração: volta ao estado do backup.
    ok(p, &["backup", "criar", "--destino", "copia.db"]);
    ok(
        p,
        &["categorias", "criar", "Temporária", "--tipo", "despesa"],
    );
    ok(p, &["backup", "restaurar", "copia.db", "--sim"]);
    let lista = ok(p, &["categorias", "listar"]);
    assert!(!lista.contains("Temporária") && lista.contains("Streaming"));
    assert_eq!(transacoes(p, &["--categoria", "Streaming"]).len(), 3);
    assert!(ok(p, &["banco", "verificar"]).contains("íntegro"));

    // 7. Reimportar o mesmo arquivo não duplica nada.
    let saida = ok(p, &["importar", extrato, "--sim"]);
    assert!(saida.contains("Nada a importar"), "{saida}");
    assert_eq!(info(p, "Transações"), "34");
}

// ------------------------------------------------------------- TUI × CLI

fn tecla(app: &mut App, code: KeyCode) {
    app.tratar_tecla(KeyEvent::new(code, KeyModifiers::NONE));
}

fn digitar(app: &mut App, texto: &str) {
    for c in texto.chars() {
        tecla(app, KeyCode::Char(c));
    }
}

/// Na tela de Relatórios (com foco), exporta o relatório atual. `passos`
/// é quantas vezes → muda o formato a partir do PDF (1 = CSV, 2 = JSON).
fn exportar_pela_tui(app: &mut App, passos: usize, destino: &Path) {
    tecla(app, KeyCode::Char('e'));
    for _ in 0..passos {
        tecla(app, KeyCode::Right);
    }
    for _ in 0..300 {
        tecla(app, KeyCode::Backspace);
    }
    digitar(app, destino.to_str().unwrap());
    tecla(app, KeyCode::Enter);
}

#[test]
fn tui_e_cli_enxergam_e_produzem_o_mesmo() {
    let tmp = PastaTemporaria::nova("jornada-tui");
    let p = tmp.caminho();
    let mut app = App::novo(banco::abrir(&p.join("lampard.db")).unwrap()).unwrap();

    // Importa pela TUI: Importar → i → caminho → prévia → confirmação → s.
    tecla(&mut app, KeyCode::Char('2'));
    tecla(&mut app, KeyCode::Enter);
    tecla(&mut app, KeyCode::Char('i'));
    digitar(&mut app, extrato_exemplo().to_str().unwrap());
    tecla(&mut app, KeyCode::Enter);
    tecla(&mut app, KeyCode::Enter);
    tecla(&mut app, KeyCode::Char('s'));

    // A CLI, em outro processo, vê a importação feita pela TUI.
    assert_eq!(info(p, "Transações"), "32");
    assert!(ok(p, &["importacoes"]).contains("extrato_exemplo.csv"));

    // Relatórios → Categorias (3 Tabs a partir do Resumo), dezembro/2026.
    tecla(&mut app, KeyCode::Char('5'));
    tecla(&mut app, KeyCode::Enter);
    for _ in 0..3 {
        tecla(&mut app, KeyCode::Tab);
    }
    exportar_pela_tui(&mut app, 1, &p.join("tui.csv"));
    exportar_pela_tui(&mut app, 2, &p.join("tui.json"));

    let ler = |nome: &str| {
        std::fs::read(p.join(nome)).unwrap_or_else(|_| panic!("{nome} não foi gerado"))
    };
    for formato in ["csv", "json"] {
        let arquivo = format!("cli.{formato}");
        ok(
            p,
            &[
                "exportar",
                "-f",
                formato,
                "-r",
                "categorias",
                "--periodo",
                "2026-12",
                "-o",
                &arquivo,
            ],
        );
    }

    // CSV: idêntico byte a byte.
    let csv = ler("cli.csv");
    assert!(!csv.is_empty());
    assert_eq!(ler("tui.csv"), csv, "CSV da TUI difere do da CLI");

    // JSON: idêntico, exceto o horário de geração (com microssegundos).
    let sem_horario = |nome: &str| {
        let mut valor: serde_json::Value = serde_json::from_slice(&ler(nome)).unwrap();
        let horario = valor.as_object_mut().unwrap().remove("gerado_em");
        assert!(horario.is_some(), "{nome} sem gerado_em");
        valor
    };
    assert_eq!(
        sem_horario("tui.json"),
        sem_horario("cli.json"),
        "JSON da TUI difere do da CLI"
    );

    // E o caminho inverso: o que a CLI grava aparece na TUI aberta.
    ok(p, &["categorias", "criar", "Pets", "--tipo", "despesa"]);
    assert!(app.verificar_mudancas_externas());
    assert!(
        app.categorias
            .categorias
            .iter()
            .any(|c| c.categoria.nome == "Pets")
    );
}
