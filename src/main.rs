use std::process::ExitCode;

use lampard::cli::{self, Leitura};

fn main() -> ExitCode {
    let argumentos = match cli::ler_argumentos(std::env::args_os()) {
        Leitura::Executar(argumentos) => *argumentos,
        Leitura::Mostrar {
            texto,
            na_saida_de_erro,
            codigo,
        } => {
            if na_saida_de_erro {
                eprint!("{texto}");
            } else {
                print!("{texto}");
            }
            return ExitCode::from(codigo);
        }
    };
    let mut saida = std::io::stdout().lock();
    match cli::executar(argumentos, &mut saida) {
        Ok(()) => ExitCode::SUCCESS,
        // Saída fechada antes do fim (ex.: `lampard ... | head`) não é erro.
        Err(lampard::Erro::Io(e)) if e.kind() == std::io::ErrorKind::BrokenPipe => {
            ExitCode::SUCCESS
        }
        Err(erro) => {
            eprintln!("erro: {erro}");
            ExitCode::FAILURE
        }
    }
}
