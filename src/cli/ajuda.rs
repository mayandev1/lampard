//! Ajuda, versão e erros de argumentos em português.
//!
//! O clap só fala inglês. Os erros são reescritos a partir do tipo e do
//! contexto que o clap informa (argumento, valor, sugestão…). Na ajuda, que
//! já vem com os nossos textos, só faltam os títulos e algumas expressões
//! fixas do clap, trocadas por uma tabela.

use std::error::Error as _;
use std::ffi::OsString;

use clap::Parser;
use clap::error::{ContextKind, ContextValue, ErrorKind};

use super::Cli;

/// O que fazer com os argumentos da linha de comando.
#[derive(Debug)]
pub enum Leitura {
    /// Argumentos válidos: executar o comando.
    Executar(Box<Cli>),
    /// Ajuda, versão ou erro: mostrar o texto e sair com `codigo`
    /// (0 para ajuda e versão, 2 para erro de uso, como no clap).
    Mostrar {
        texto: String,
        na_saida_de_erro: bool,
        codigo: u8,
    },
}

/// Interpreta os argumentos (o primeiro é o nome do programa).
pub fn ler_argumentos<I, T>(argumentos: I) -> Leitura
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match Cli::try_parse_from(argumentos) {
        Ok(cli) => Leitura::Executar(Box::new(cli)),
        Err(erro) => Leitura::Mostrar {
            texto: traduzir_erro(&erro),
            na_saida_de_erro: erro.use_stderr(),
            codigo: u8::try_from(erro.exit_code()).unwrap_or(2),
        },
    }
}

/// Expressões fixas do clap. As mais longas vêm antes das que elas contêm.
const TRADUCOES: [(&str, &str); 17] = [
    ("Usage:", "Uso:"),
    ("Commands:", "Comandos:"),
    ("Options:", "Opções:"),
    ("Arguments:", "Argumentos:"),
    ("[OPTIONS]", "[OPÇÕES]"),
    ("<COMMAND>", "<COMANDO>"),
    ("[COMMAND]", "[COMANDO]"),
    (
        "Print this message or the help of the given subcommand(s)",
        "Mostra esta ajuda ou a de um comando",
    ),
    (
        "Print help (see a summary with '-h')",
        "Mostra a ajuda (resumida com -h)",
    ),
    (
        "Print help (see more with '--help')",
        "Mostra a ajuda (completa com --help)",
    ),
    ("Print help", "Mostra a ajuda"),
    ("Print version", "Mostra a versão"),
    ("[possible values: ", "[valores possíveis: "),
    ("[default: ", "[padrão: "),
    ("[aliases: ", "[outros nomes: "),
    ("error: ", "erro: "),
    (
        "For more information, try '--help'.",
        "Para mais informações, use --help.",
    ),
];

fn traduzir_texto(texto: &str) -> String {
    TRADUCOES
        .iter()
        .fold(texto.to_string(), |t, (de, para)| t.replace(de, para))
}

fn traduzir_erro(erro: &clap::Error) -> String {
    let contexto = |tipo| {
        erro.get(tipo)
            .map(ToString::to_string)
            .filter(|t| !t.is_empty())
    };
    let argumento = contexto(ContextKind::InvalidArg).unwrap_or_default();
    let valor = contexto(ContextKind::InvalidValue);

    let mensagem = match erro.kind() {
        ErrorKind::InvalidValue => match &valor {
            None => format!("falta o valor de '{argumento}'"),
            Some(v) => {
                let mut m = format!("valor inválido '{v}' para '{argumento}'");
                if let Some(aceitos) = contexto(ContextKind::ValidValue) {
                    m.push_str(&format!("\n  valores aceitos: {aceitos}"));
                }
                m
            }
        },
        ErrorKind::ValueValidation => {
            let motivo = erro.source().map_or_else(String::new, |fonte| {
                if fonte.is::<std::num::ParseIntError>() {
                    ": não é um número inteiro válido".to_string()
                } else {
                    format!(": {fonte}")
                }
            });
            format!(
                "valor inválido '{}' para '{argumento}'{motivo}",
                valor.unwrap_or_default()
            )
        }
        ErrorKind::UnknownArgument => format!("argumento inesperado '{argumento}'"),
        ErrorKind::InvalidSubcommand => format!(
            "comando desconhecido '{}'",
            contexto(ContextKind::InvalidSubcommand).unwrap_or_default()
        ),
        ErrorKind::ArgumentConflict => match contexto(ContextKind::PriorArg) {
            Some(anterior) if anterior != argumento => {
                format!("'{argumento}' não pode ser usado junto com '{anterior}'")
            }
            _ => format!("'{argumento}' foi informado mais de uma vez"),
        },
        ErrorKind::MissingRequiredArgument => {
            format!("faltam argumentos obrigatórios: {argumento}")
        }
        ErrorKind::MissingSubcommand => format!(
            "'{}' precisa de um comando",
            contexto(ContextKind::InvalidSubcommand).unwrap_or_default()
        ),
        ErrorKind::TooManyValues | ErrorKind::TooFewValues | ErrorKind::WrongNumberOfValues => {
            format!("quantidade de valores errada para '{argumento}'")
        }
        ErrorKind::NoEquals => format!("'{argumento}' exige '=' antes do valor"),
        ErrorKind::InvalidUtf8 => "um argumento tem caracteres inválidos (não UTF-8)".into(),
        // Ajuda, versão e tipos raros: o texto do clap, com a tabela.
        _ => return traduzir_texto(&erro.render().to_string()),
    };

    let dica = [
        ContextKind::SuggestedArg,
        ContextKind::SuggestedSubcommand,
        ContextKind::SuggestedValue,
    ]
    .into_iter()
    .find_map(|tipo| erro.get(tipo))
    .map(|sugestao| match sugestao {
        ContextValue::Strings(varias) if varias.len() > 1 => format!(
            "\n\n  dica: você quis dizer um destes? {}",
            varias.join(", ")
        ),
        uma => format!("\n\n  dica: você quis dizer '{uma}'?"),
    })
    .unwrap_or_default();
    let uso = contexto(ContextKind::Usage)
        .map(|u| format!("\n\n{}", traduzir_texto(&u)))
        .unwrap_or_default();
    format!("erro: {mensagem}{dica}{uso}\n\nPara mais informações, use --help.\n")
}

/// `--ano`: quatro dígitos.
pub(crate) fn ler_ano(texto: &str) -> Result<i32, String> {
    match texto.parse::<i32>() {
        Ok(ano) if (1000..=9999).contains(&ano) => Ok(ano),
        _ => Err("use o ano com quatro dígitos, ex.: 2026".into()),
    }
}

/// `--mes`: de 1 a 12.
pub(crate) fn ler_mes(texto: &str) -> Result<u32, String> {
    match texto.parse::<u32>() {
        Ok(mes) if (1..=12).contains(&mes) => Ok(mes),
        _ => Err("o mês vai de 1 a 12".into()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Texto mostrado e código de saída para os argumentos.
    fn mostrar(args: &[&str]) -> (String, bool, u8) {
        match ler_argumentos(std::iter::once("lampard").chain(args.iter().copied())) {
            Leitura::Executar(cli) => panic!("{args:?} deveria mostrar um texto: {cli:?}"),
            Leitura::Mostrar {
                texto,
                na_saida_de_erro,
                codigo,
            } => (texto, na_saida_de_erro, codigo),
        }
    }

    /// Nenhuma das expressões fixas do clap sobra no texto.
    fn sem_ingles(texto: &str) {
        for (ingles, _) in TRADUCOES {
            assert!(!texto.contains(ingles), "sobrou \"{ingles}\" em:\n{texto}");
        }
        for palavra in [
            "invalid",
            "unexpected",
            "required",
            "tip:",
            "cannot be used",
        ] {
            assert!(
                !texto.contains(palavra),
                "sobrou \"{palavra}\" em:\n{texto}"
            );
        }
    }

    #[test]
    fn ajuda_em_portugues() {
        for args in [
            &["--help"][..],
            &["-h"],
            &["importar", "--help"],
            &["regras", "--help"],
            &["regras", "editar", "-h"],
            &["help", "relatorio"],
        ] {
            let (texto, erro, codigo) = mostrar(args);
            assert!(!erro && codigo == 0, "{args:?}");
            assert!(texto.contains("Uso: lampard"), "{texto}");
            assert!(texto.contains("Opções:"), "{texto}");
            sem_ingles(&texto);
        }
        let (geral, ..) = mostrar(&["--help"]);
        assert!(geral.contains("Comandos:") && geral.contains("[OPÇÕES] <COMANDO>"));
        let (importar, ..) = mostrar(&["importar", "--help"]);
        assert!(importar.contains("Argumentos:"), "{importar}");

        let (versao, erro, codigo) = mostrar(&["--version"]);
        assert_eq!(
            versao.trim(),
            format!("lampard {}", env!("CARGO_PKG_VERSION"))
        );
        assert!(!erro && codigo == 0);
    }

    #[test]
    fn sem_argumentos_mostra_a_ajuda_como_erro() {
        let (texto, erro, codigo) = mostrar(&[]);
        assert!(erro && codigo == 2);
        assert!(texto.contains("Comandos:"), "{texto}");
        sem_ingles(&texto);
    }

    #[test]
    fn erros_comuns_em_portugues() {
        let casos: [(&[&str], &str); 9] = [
            (&["importa"], "erro: comando desconhecido 'importa'"),
            (
                &["importar"],
                "erro: faltam argumentos obrigatórios: <ARQUIVO>",
            ),
            (
                &["relatorio", "--ano", "26"],
                "valor inválido '26' para '--ano <ANO>': use o ano com quatro dígitos",
            ),
            (
                &["relatorio", "--ano", "2026", "--mes", "13"],
                "o mês vai de 1 a 12",
            ),
            (
                &["relatorio", "--periodo", "2026-12", "--ano", "2026"],
                "não pode ser usado junto com",
            ),
            (
                &["transacoes", "listar", "--limite", "muitos"],
                "não é um número inteiro válido",
            ),
            (
                &["exportar", "--formato", "docx"],
                "valor inválido 'docx' para '--formato <FORMATO>'\n  valores aceitos: csv, json, pdf",
            ),
            (
                &["importar", "x.csv", "--previaa"],
                "argumento inesperado '--previaa'",
            ),
            (
                &["relatorio", "--mes", "12"],
                "faltam argumentos obrigatórios: --ano <ANO>",
            ),
        ];
        for (args, esperado) in casos {
            let (texto, erro, codigo) = mostrar(args);
            assert!(erro && codigo == 2, "{args:?}");
            assert!(
                texto.contains(esperado),
                "{args:?}: esperava \"{esperado}\" em:\n{texto}"
            );
            assert!(
                texto.ends_with("Para mais informações, use --help.\n"),
                "{texto}"
            );
            sem_ingles(&texto);
        }
        let (texto, ..) = mostrar(&["importar", "x.csv", "--previaa"]);
        assert!(
            texto.contains("dica: você quis dizer '--previa'?"),
            "{texto}"
        );
        assert!(texto.contains("Uso: lampard importar"), "{texto}");
        let (texto, ..) = mostrar(&["importa"]);
        assert!(
            texto.contains("dica: você quis dizer um destes? exportar, importacoes, importar"),
            "{texto}"
        );
        let (texto, ..) = mostrar(&["relatoro"]);
        assert!(
            texto.contains("dica: você quis dizer 'relatorio'?"),
            "{texto}"
        );
    }
}
