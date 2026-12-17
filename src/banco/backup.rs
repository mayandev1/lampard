//! Backup, restauração e verificação de integridade do banco.
//!
//! Usa a API oficial de backup do SQLite, que copia o banco de forma
//! consistente mesmo com ele aberto (diferente de copiar o arquivo com `cp`,
//! que pode pegar uma escrita pela metade ou esquecer o arquivo `-wal`).

use std::path::{Path, PathBuf};

use chrono::Local;

use rusqlite::{Connection, MAIN_DB, OpenFlags, backup::NO_PROGRESS};

use super::{criar_arquivo_privado, criar_pasta_privada, migracoes};
use crate::erro::{Erro, Resultado};

/// Caminho sugerido para um backup: a pasta `backups` ao lado do banco, com
/// data e hora no nome (ex.: `backups/lampard-20261216-234200.db`).
pub fn destino_backup(caminho_banco: &Path, prefixo: &str) -> PathBuf {
    let pasta = caminho_banco
        .parent()
        .unwrap_or(Path::new("."))
        .join("backups");
    pasta.join(format!(
        "{prefixo}-{}.db",
        Local::now().format("%Y%m%d-%H%M%S")
    ))
}

/// Copia o banco aberto em `conn` para `destino`.
///
/// Recusa sobrescrever um arquivo existente. O backup é criado com
/// permissão `0600`, como o banco principal.
pub fn criar_backup(conn: &Connection, destino: &Path) -> Resultado<()> {
    if destino.exists() {
        return Err(Erro::Validacao(format!(
            "o arquivo de backup {} já existe; escolha outro destino",
            destino.display()
        )));
    }
    if let Some(pasta) = destino.parent() {
        criar_pasta_privada(pasta)?;
    }
    criar_arquivo_privado(destino)?;
    conn.backup(MAIN_DB, destino, NO_PROGRESS)?;
    Ok(())
}

/// Substitui o conteúdo do banco aberto em `conn` pelo backup em `origem`.
///
/// Antes de restaurar, confere se o backup é um banco SQLite íntegro e de uma
/// versão de esquema conhecida. Depois, aplica migrações pendentes, para que um
/// backup antigo fique compatível com esta versão do Lampard.
pub fn restaurar_backup(conn: &mut Connection, origem: &Path) -> Resultado<()> {
    if !origem.is_file() {
        return Err(Erro::NaoEncontrado(format!(
            "arquivo de backup {}",
            origem.display()
        )));
    }

    {
        let backup = Connection::open_with_flags(origem, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let problemas = verificar_integridade(&backup).map_err(|_| {
            Erro::Validacao(format!(
                "{} não parece ser um backup válido do Lampard",
                origem.display()
            ))
        })?;
        if !problemas.is_empty() {
            return Err(Erro::Validacao(format!(
                "o backup {} está corrompido: {}",
                origem.display(),
                problemas.join("; ")
            )));
        }
        let versao = migracoes::versao_esquema(&backup)?;
        if versao > migracoes::VERSAO_ATUAL {
            return Err(Erro::EsquemaFuturo {
                encontrada: versao,
                suportada: migracoes::VERSAO_ATUAL,
            });
        }
    }

    conn.restore(MAIN_DB, origem, NO_PROGRESS)?;
    migracoes::migrar(conn)?;
    Ok(())
}

/// Verifica a integridade física (`integrity_check`) e das chaves
/// estrangeiras (`foreign_key_check`). Devolve a lista de problemas; vazia
/// significa banco íntegro.
pub fn verificar_integridade(conn: &Connection) -> Resultado<Vec<String>> {
    let mut problemas = Vec::new();

    let mut consulta = conn.prepare("PRAGMA integrity_check")?;
    for linha in consulta.query_map([], |l| l.get::<_, String>(0))? {
        let linha = linha?;
        if linha != "ok" {
            problemas.push(linha);
        }
    }

    let mut consulta = conn.prepare("PRAGMA foreign_key_check")?;
    let violacoes = consulta.query_map([], |l| {
        Ok(format!(
            "chave estrangeira inválida na tabela {} (linha {})",
            l.get::<_, String>(0)?,
            l.get::<_, Option<i64>>(1)?.unwrap_or_default()
        ))
    })?;
    for violacao in violacoes {
        problemas.push(violacao?);
    }

    Ok(problemas)
}
