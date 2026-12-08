use std::process::ExitCode;

use clap::Parser;
use lampard::cli::{self, Cli};

fn main() -> ExitCode {
    let argumentos = Cli::parse();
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
