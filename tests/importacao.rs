//! Testes de integração da importação de arquivos reais (CSV e XLSX).

mod comum;

use comum::{PastaTemporaria, extrato_credito_debito, extrato_exemplo};
use lampard::banco::{self, transacoes};
use lampard::importadores::{self, Campo, Opcoes};
use lampard::modelos::TipoTransacao;
use rust_decimal::Decimal;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

#[test]
fn importa_o_extrato_de_exemplo() {
    let tmp = PastaTemporaria::nova("importacao");
    let mut conn = banco::abrir(&tmp.caminho().join("lampard.db")).unwrap();

    let previa = importadores::preparar(&conn, &extrato_exemplo(), &Opcoes::default()).unwrap();
    assert!(previa.erros.is_empty(), "{:?}", previa.erros);
    assert_eq!(previa.registros.len(), 32);
    assert_eq!(previa.coluna_de(Campo::Conta), Some("Conta"));

    let resumo = importadores::confirmar(&mut conn, &previa, false).unwrap();
    assert_eq!(resumo.importadas, 32);

    let todas = transacoes::listar(&conn, &Default::default()).unwrap();
    let sem_categoria = todas.iter().filter(|t| t.categoria.is_none()).count();
    assert_eq!(
        sem_categoria, 0,
        "toda transação recebe ao menos \"Outros\""
    );
    let netflix = todas
        .iter()
        .find(|t| t.descricao.contains("Netflix"))
        .unwrap();
    assert_eq!(netflix.categoria.as_deref(), Some("Lazer"));
}

#[test]
fn importa_planilha_xlsx_com_datas_e_numeros_nativos() {
    let tmp = PastaTemporaria::nova("xlsx");
    let caminho = tmp.caminho().join("extrato.xlsx");

    let mut planilha = Workbook::new();
    let aba = planilha.add_worksheet();
    aba.set_name("Dezembro").unwrap();
    let formato_data = Format::new().set_num_format("dd/mm/yyyy");
    for (coluna, titulo) in ["Data", "Descrição", "Valor", "Tipo"].iter().enumerate() {
        aba.write_string(0, coluna as u16, *titulo).unwrap();
    }
    let linhas: [(u8, &str, Option<f64>, &str, &str); 4] = [
        (1, "Salário Empresa Fictícia", Some(5200.0), "", "Crédito"),
        (2, "Supermercado Bom Preço", Some(-387.45), "", ""),
        (
            3,
            "Fórmula com resíduo",
            Some(0.300_000_000_000_000_04),
            "",
            "D",
        ),
        (4, "Valor como texto", None, "R$ 1.250,50", "Débito"),
    ];
    for (i, (dia, descricao, numero, texto, tipo)) in linhas.iter().enumerate() {
        let linha = i as u32 + 1;
        let data = ExcelDateTime::from_ymd(2026, 12, *dia).unwrap();
        aba.write_datetime_with_format(linha, 0, &data, &formato_data)
            .unwrap();
        aba.write_string(linha, 1, *descricao).unwrap();
        match numero {
            Some(n) => aba.write_number(linha, 2, *n).unwrap(),
            None => aba.write_string(linha, 2, *texto).unwrap(),
        };
        if !tipo.is_empty() {
            aba.write_string(linha, 3, *tipo).unwrap();
        }
    }
    planilha.save(&caminho).unwrap();

    let conn = banco::abrir_em_memoria().unwrap();
    let opcoes = Opcoes {
        aba: Some("dezembro".into()),
        ..Default::default()
    };
    let previa = importadores::preparar(&conn, &caminho, &opcoes).unwrap();
    assert!(previa.erros.is_empty(), "{:?}", previa.erros);

    let r = &previa.registros;
    assert_eq!(r.len(), 4);
    assert_eq!(r[0].transacao.data.to_string(), "2026-12-01");
    assert_eq!(r[0].transacao.tipo, TipoTransacao::Receita);
    assert_eq!(r[1].transacao.valor, Decimal::new(38745, 2));
    assert_eq!(r[1].transacao.tipo, TipoTransacao::Despesa);
    assert_eq!(
        r[2].transacao.valor,
        Decimal::new(3, 1),
        "0.30000000000000004 vira 0,30"
    );
    assert_eq!(r[3].transacao.valor, Decimal::new(125050, 2));
    assert_eq!(r[3].transacao.tipo, TipoTransacao::Despesa);

    let erro = importadores::preparar(
        &conn,
        &caminho,
        &Opcoes {
            aba: Some("Janeiro".into()),
            ..Default::default()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(
        erro.contains("Dezembro"),
        "lista as abas disponíveis: {erro}"
    );
}

#[test]
fn formato_desconhecido_e_arquivo_inexistente() {
    let conn = banco::abrir_em_memoria().unwrap();
    let pdf = importadores::preparar(&conn, "extrato.pdf".as_ref(), &Opcoes::default());
    assert!(
        pdf.unwrap_err()
            .to_string()
            .contains("formato não suportado")
    );
    let ausente = importadores::preparar(&conn, "nao-existe.csv".as_ref(), &Opcoes::default());
    assert!(ausente.unwrap_err().to_string().contains("não encontrado"));
}

#[test]
fn importa_extrato_com_credito_debito_e_saldos() {
    let tmp = PastaTemporaria::nova("credito-debito");
    let mut conn = banco::abrir(&tmp.caminho().join("lampard.db")).unwrap();
    let previa =
        importadores::preparar(&conn, &extrato_credito_debito(), &Opcoes::default()).unwrap();

    assert_eq!(
        previa.linha_cabecalho, 5,
        "contando o preâmbulo e a linha em branco"
    );
    assert_eq!(
        previa.coluna_de(Campo::Credito),
        Some("Crédito (R$)"),
        "Windows-1252"
    );
    assert_eq!(previa.coluna_de(Campo::Debito), Some("Débito (R$)"));
    assert!(previa.erros.is_empty(), "{:?}", previa.erros);
    assert!(
        previa.avisos.iter().any(|a| a.contains("linha 6, 12")),
        "{:?}",
        previa.avisos
    );

    importadores::confirmar(&mut conn, &previa, false).unwrap();
    let todas = transacoes::listar(&conn, &Default::default()).unwrap();
    let resumo: Vec<(TipoTransacao, String)> = todas
        .iter()
        .rev()
        .map(|t| (t.tipo, t.valor.to_string()))
        .collect();
    use TipoTransacao::{Despesa, Receita};
    assert_eq!(
        resumo,
        vec![
            (Receita, "1500.00".into()),
            (Despesa, "245.90".into()),
            (Despesa, "189.32".into()),
            (Despesa, "32.50".into()),
            (Receita, "12.47".into()),
        ]
    );
    let saldo_ignorado = todas.iter().all(|t| !t.descricao.contains("SALDO"));
    assert!(saldo_ignorado);
    let mercado = todas
        .iter()
        .find(|t| t.descricao.contains("SUPERMERCADO"))
        .unwrap();
    assert_eq!(mercado.categoria.as_deref(), Some("Alimentação"));
}
