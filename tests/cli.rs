//! Testes de ponta a ponta: executam o binário `lampard` como um usuário faria.

mod comum;

use std::path::Path;

use comum::{
    PastaTemporaria, erro, extrato_credito_debito, extrato_exemplo, lampard, lampard_com_entrada,
    texto,
};

fn importar_exemplo(pasta: &Path) {
    let extrato = extrato_exemplo();
    let saida = lampard(pasta, &["importar", extrato.to_str().unwrap(), "--sim"]);
    assert!(saida.status.success(), "{}", erro(&saida));
}

#[test]
fn ajuda_lista_os_comandos() {
    let tmp = PastaTemporaria::nova("cli-ajuda");
    let saida = lampard(tmp.caminho(), &["--help"]);
    assert!(saida.status.success());
    for comando in [
        "importar",
        "relatorio",
        "exportar",
        "categorias",
        "regras",
        "backup",
        "tui",
    ] {
        assert!(texto(&saida).contains(comando), "{comando}");
    }
}

#[test]
fn importacao_pede_confirmacao() {
    let tmp = PastaTemporaria::nova("cli-confirmacao");
    let extrato = extrato_exemplo();
    let arquivo = extrato.to_str().unwrap();

    let recusada = lampard_com_entrada(tmp.caminho(), &["importar", arquivo], "n\n");
    assert!(texto(&recusada).contains("nada foi gravado"));

    let previa = lampard(tmp.caminho(), &["importar", arquivo, "--previa"]);
    assert!(texto(&previa).contains("32 válida(s)"));
    assert!(texto(&previa).contains("Prévia apenas"));

    let aceita = lampard_com_entrada(tmp.caminho(), &["importar", arquivo], "s\n");
    assert!(
        texto(&aceita).contains("32 importada(s)"),
        "{}",
        texto(&aceita)
    );

    let de_novo = lampard(tmp.caminho(), &["importar", arquivo, "--sim"]);
    assert!(texto(&de_novo).contains("Nada a importar"));
}

#[test]
fn relatorios_no_terminal() {
    let tmp = PastaTemporaria::nova("cli-relatorios");
    importar_exemplo(tmp.caminho());

    let resumo = lampard(
        tmp.caminho(),
        &["relatorio", "resumo", "--mes", "12", "--ano", "2026"],
    );
    let t = texto(&resumo);
    assert!(t.contains("Resumo financeiro — dezembro/2026"));
    assert!(t.contains("Saldo") && t.contains("R$ 4.287,29"), "{t}");
    assert!(
        !t.contains("Netflix Assinatura"),
        "lista completa só com --detalhado"
    );
    assert!(t.contains("use --detalhado"));

    let detalhado = lampard(
        tmp.caminho(),
        &["relatorio", "resumo", "--periodo", "2026-12", "--detalhado"],
    );
    assert!(texto(&detalhado).contains("Netflix Assinatura"));

    for tipo in [
        "receitas",
        "despesas",
        "categorias",
        "mensal",
        "comparacao",
        "historico",
    ] {
        let saida = lampard(tmp.caminho(), &["relatorio", tipo]);
        assert!(saida.status.success(), "{tipo}: {}", erro(&saida));
    }
}

#[test]
fn exporta_nos_tres_formatos() {
    let tmp = PastaTemporaria::nova("cli-exportar");
    importar_exemplo(tmp.caminho());

    let pdf = lampard(
        tmp.caminho(),
        &["exportar", "--formato", "pdf", "--periodo", "2026-12"],
    );
    assert!(pdf.status.success(), "{}", erro(&pdf));
    let arquivo = tmp.caminho().join("lampard-resumo-2026-12.pdf");
    assert!(std::fs::read(&arquivo).unwrap().starts_with(b"%PDF"));

    let de_novo = lampard(
        tmp.caminho(),
        &["exportar", "--formato", "pdf", "--periodo", "2026-12"],
    );
    assert!(!de_novo.status.success());
    assert!(erro(&de_novo).contains("--sobrescrever"));

    let csv = lampard(
        tmp.caminho(),
        &["exportar", "-f", "csv", "-r", "categorias", "-o", "cat.csv"],
    );
    assert!(csv.status.success());
    let conteudo = std::fs::read_to_string(tmp.caminho().join("cat.csv")).unwrap();
    assert!(
        conteudo.contains("despesa;Moradia;6;4917,02;"),
        "{conteudo}"
    );

    let json = lampard(
        tmp.caminho(),
        &["exportar", "-f", "json", "-r", "mensal", "-o", "m.json"],
    );
    assert!(json.status.success());
    let valor: serde_json::Value =
        serde_json::from_slice(&std::fs::read(tmp.caminho().join("m.json")).unwrap()).unwrap();
    assert_eq!(valor["mensal"].as_array().unwrap().len(), 3);
}

#[test]
fn categorias_e_regras() {
    let tmp = PastaTemporaria::nova("cli-categorias");
    importar_exemplo(tmp.caminho());
    let p = tmp.caminho();

    assert!(
        lampard(
            p,
            &["categorias", "criar", "Streaming", "--tipo", "despesa"]
        )
        .status
        .success()
    );
    let regra = lampard(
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
    assert!(regra.status.success(), "{}", erro(&regra));
    assert!(
        lampard(p, &["transacoes", "recategorizar"])
            .status
            .success()
    );
    let lista = texto(&lampard(
        p,
        &["transacoes", "listar", "--categoria", "Streaming"],
    ));
    assert!(lista.contains("Netflix Assinatura"), "{lista}");

    let recusa = lampard(p, &["categorias", "excluir", "Streaming"]);
    assert!(!recusa.status.success());
    assert!(erro(&recusa).contains("mova-as para outra categoria"));

    let movida = lampard(
        p,
        &[
            "categorias",
            "excluir",
            "Streaming",
            "--mover-para",
            "Lazer",
        ],
    );
    assert!(
        texto(&movida).contains("1 transação(ões) e 1 regra(s) movidas"),
        "{}",
        texto(&movida)
    );

    let ambigua = lampard(p, &["categorias", "renomear", "Outros", "Diversos"]);
    assert!(erro(&ambigua).contains("informe o tipo"));
    assert!(
        lampard(
            p,
            &[
                "categorias",
                "renomear",
                "Outros",
                "Diversos",
                "--tipo",
                "despesa"
            ]
        )
        .status
        .success()
    );
}

#[test]
fn reclassificacao_manual_e_preservada() {
    let tmp = PastaTemporaria::nova("cli-manual");
    importar_exemplo(tmp.caminho());
    let p = tmp.caminho();

    let lista = texto(&lampard(p, &["transacoes", "listar", "--busca", "Padaria"]));
    let id = lista
        .lines()
        .nth(2)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    assert!(
        lampard(p, &["transacoes", "categorizar", &id, "Lazer"])
            .status
            .success()
    );
    lampard(p, &["transacoes", "recategorizar"]);
    let depois = texto(&lampard(p, &["transacoes", "listar", "--busca", "Padaria"]));
    assert!(depois.contains("Lazer *"), "{depois}");
}

#[test]
fn backup_e_restauracao() {
    let tmp = PastaTemporaria::nova("cli-backup");
    importar_exemplo(tmp.caminho());
    let p = tmp.caminho();

    let backup = lampard(p, &["backup", "criar", "--destino", "copia.db"]);
    assert!(backup.status.success(), "{}", erro(&backup));
    lampard(
        p,
        &["categorias", "criar", "Temporária", "--tipo", "despesa"],
    );

    let restaurado = lampard(p, &["backup", "restaurar", "copia.db", "--sim"]);
    assert!(restaurado.status.success(), "{}", erro(&restaurado));
    assert!(texto(&restaurado).contains("estado anterior foi salvo"));
    assert!(!texto(&lampard(p, &["categorias", "listar"])).contains("Temporária"));

    let verificar = lampard(p, &["banco", "verificar"]);
    assert!(texto(&verificar).contains("íntegro"));
}

#[test]
fn erros_tem_mensagem_clara_e_codigo_de_saida() {
    let tmp = PastaTemporaria::nova("cli-erros");
    let p = tmp.caminho();

    let ausente = lampard(p, &["importar", "nao-existe.csv"]);
    assert_eq!(ausente.status.code(), Some(1));
    assert!(erro(&ausente).starts_with("erro: "));

    let sem_dados = lampard(p, &["relatorio", "comparacao"]);
    assert!(erro(&sem_dados).contains("importe um extrato"));

    let argumento = lampard(p, &["relatorio", "resumo", "--mes", "13", "--ano", "2026"]);
    assert!(!argumento.status.success());
}

#[test]
fn tui_sem_terminal_falha_com_mensagem_clara() {
    let tmp = PastaTemporaria::nova("cli-tui");
    // Nos testes, entrada e saída são pipes: não há terminal interativo.
    let saida = lampard(tmp.caminho(), &["tui"]);
    assert!(!saida.status.success());
    assert!(
        erro(&saida).contains("precisa de um terminal"),
        "{}",
        erro(&saida)
    );
    assert!(
        texto(&saida).is_empty(),
        "nenhuma sequência de controle na saída"
    );
}

#[test]
fn regras_listar_editar_e_excluir() {
    let tmp = PastaTemporaria::nova("cli-regras");
    let p = tmp.caminho();
    let criada = lampard(p, &["regras", "criar", "academia", "--categoria", "Saúde"]);
    assert!(criada.status.success(), "{}", erro(&criada));
    let lista = texto(&lampard(p, &["regras", "listar"]));
    let linha = lista
        .lines()
        .find(|l| l.contains("academia"))
        .unwrap_or_else(|| panic!("{lista}"));
    let id = linha.split_whitespace().next().unwrap().to_string();

    let editada = lampard(
        p,
        &[
            "regras",
            "editar",
            &id,
            "--palavra",
            "smart fit",
            "--categoria",
            "Lazer",
            "--prioridade",
            "3",
            "--desativar",
        ],
    );
    assert!(editada.status.success(), "{}", erro(&editada));
    assert!(
        texto(&editada).contains("\"smart fit\" → Lazer (prioridade 3, inativa)"),
        "{}",
        texto(&editada)
    );

    assert!(lampard(p, &["regras", "excluir", &id]).status.success());
    assert!(!texto(&lampard(p, &["regras", "listar"])).contains("smart fit"));
    let de_novo = lampard(p, &["regras", "excluir", &id]);
    assert!(!de_novo.status.success(), "regra já excluída");
}

#[test]
fn incluir_duplicadas_importa_de_novo() {
    let tmp = PastaTemporaria::nova("cli-duplicadas");
    let p = tmp.caminho();
    importar_exemplo(p);
    let extrato = extrato_exemplo();
    let saida = lampard(
        p,
        &[
            "importar",
            extrato.to_str().unwrap(),
            "--incluir-duplicadas",
            "--sim",
        ],
    );
    assert!(
        texto(&saida).contains("32 importada(s), 0 duplicada(s) ignorada(s)"),
        "{}",
        texto(&saida)
    );
}

#[test]
fn periodos_por_ano_intervalo_aberto_e_limite() {
    let tmp = PastaTemporaria::nova("cli-periodos");
    let p = tmp.caminho();
    importar_exemplo(p);

    let ano = texto(&lampard(p, &["relatorio", "--ano", "2026"]));
    assert!(ano.contains("Resumo financeiro — 2026"), "{ano}");

    // Só --de: vai até hoje (datas já passadas, para não depender do dia
    // em que o teste roda). Só --ate: desde o começo.
    let desde = texto(&lampard(
        p,
        &[
            "transacoes",
            "listar",
            "--de",
            "01/11/2026",
            "--limite",
            "100",
        ],
    ));
    assert!(
        desde.contains("/11/2026") && !desde.contains("/10/2026"),
        "{desde}"
    );
    let ate = texto(&lampard(
        p,
        &[
            "transacoes",
            "listar",
            "--ate",
            "31/10/2026",
            "--limite",
            "100",
        ],
    ));
    assert!(
        ate.contains("/10/2026") && !ate.contains("/11/2026"),
        "{ate}"
    );

    let limitada = texto(&lampard(p, &["transacoes", "listar", "--limite", "2"]));
    assert!(
        limitada.contains("limite de 2 linha(s) atingido"),
        "{limitada}"
    );
}

#[test]
fn importa_extrato_de_banco_com_credito_e_debito() {
    let tmp = PastaTemporaria::nova("cli-credito-debito");
    let p = tmp.caminho();
    let extrato = extrato_credito_debito();
    let saida = lampard(p, &["importar", extrato.to_str().unwrap(), "--sim"]);
    assert!(saida.status.success(), "{}", erro(&saida));
    let texto = texto(&saida);
    assert!(texto.contains("Cabeçalho na linha 5"), "{texto}");
    assert!(texto.contains("credito    ← \"Crédito (R$)\""), "{texto}");
    assert!(texto.contains("2 linha(s) de saldo ignorada(s)"), "{texto}");
    assert!(texto.contains("5 importada(s)"), "{texto}");

    let resumo = comum::texto(&lampard(p, &["relatorio", "--periodo", "2026-12"]));
    for valor in ["R$ 1.512,47", "R$ 467,72", "R$ 1.044,75"] {
        assert!(resumo.contains(valor), "falta {valor}:\n{resumo}");
    }
}

#[test]
fn erros_de_arquivo_dizem_qual_arquivo_e_o_que_fazer() {
    let tmp = PastaTemporaria::nova("cli-erros-arquivo");
    let p = tmp.caminho();
    let falha = |args: &[&str]| {
        let saida = lampard(p, args);
        assert!(!saida.status.success(), "{args:?} deveria falhar");
        erro(&saida)
    };

    // Um arquivo qualquer no lugar do banco: nada é alterado e a mensagem
    // diz como sair da situação.
    let banco = p.join("lampard.db");
    std::fs::write(&banco, "isto é um texto, não um banco de dados SQLite").unwrap();
    let mensagem = falha(&["categorias", "listar"]);
    assert!(mensagem.contains(&*banco.to_string_lossy()), "{mensagem}");
    assert!(mensagem.contains("lampard backup restaurar"), "{mensagem}");
    assert_eq!(
        std::fs::read_to_string(&banco).unwrap(),
        "isto é um texto, não um banco de dados SQLite"
    );
    std::fs::remove_file(&banco).unwrap();

    std::fs::create_dir(p.join("extrato.csv")).unwrap();
    let mensagem = falha(&["importar", "extrato.csv"]);
    assert_eq!(
        mensagem.trim(),
        "erro: extrato.csv é uma pasta; indique o arquivo do extrato"
    );

    std::fs::create_dir(p.join("saida.csv")).unwrap();
    let mensagem = falha(&[
        "exportar",
        "--formato",
        "csv",
        "--saida",
        "saida.csv",
        "--sobrescrever",
    ]);
    assert_eq!(
        mensagem.trim(),
        "erro: não foi possível criar saida.csv: é uma pasta, não um arquivo"
    );
}

#[test]
fn comandos_de_leitura_nao_criam_banco() {
    let tmp = PastaTemporaria::nova("cli-banco-inexistente");
    let banco = tmp.caminho().join("lampard.db");

    for args in [
        &["relatorio"][..],
        &["exportar", "--formato", "csv"],
        &["importacoes"],
        &["transacoes", "listar"],
        &["categorias", "listar"],
        &["banco", "info"],
        &["backup", "criar"],
    ] {
        let saida = lampard(tmp.caminho(), args);
        assert!(!saida.status.success(), "{args:?} deveria falhar");
        let mensagem = erro(&saida);
        assert!(mensagem.contains("não existe"), "{args:?}: {mensagem}");
        assert!(
            mensagem.contains("lampard importar"),
            "{args:?}: {mensagem}"
        );
        assert!(!banco.exists(), "{args:?} criou o banco");
    }

    // Quem faz sentido num banco novo continua podendo criá-lo.
    let saida = lampard(
        tmp.caminho(),
        &["categorias", "criar", "Pets", "--tipo", "despesa"],
    );
    assert!(saida.status.success(), "{}", erro(&saida));
    assert!(banco.exists());
}
