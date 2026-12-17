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

    // Sem permissão de leitura, o SQLite diria apenas que não é um banco.
    std::fs::File::open(origem).map_err(Erro::no_arquivo("ler", origem))?;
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

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::{abrir, transacoes};
    use crate::testes_util::PastaTemporaria;

    /// Banco em `caminho` com uma transação válida.
    fn banco_com_uma_transacao(caminho: &Path) -> Connection {
        let conn = abrir(caminho).unwrap();
        conn.execute_batch(
            "INSERT INTO transacoes (data, descricao, valor_centavos, tipo, chave_duplicidade)
             VALUES ('2026-12-01', 'Mercado', 1000, 'despesa', 'k1');",
        )
        .unwrap();
        conn
    }

    fn total(conn: &Connection) -> usize {
        transacoes::listar(conn, &Default::default()).unwrap().len()
    }

    /// Grava uma transação que aponta para uma categoria inexistente,
    /// desligando a checagem só nesta conexão (como faria um programa externo).
    fn quebrar_chave_estrangeira(caminho: &Path) {
        let conn = Connection::open(caminho).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = OFF;
             INSERT INTO transacoes (data, descricao, valor_centavos, tipo, categoria_id, chave_duplicidade)
             VALUES ('2026-12-02', 'Órfã', 500, 'despesa', 9999, 'k2');",
        )
        .unwrap();
    }

    #[test]
    fn verificacao_aponta_chave_estrangeira_invalida() {
        let pasta = PastaTemporaria::nova();
        let caminho = pasta.caminho().join("lampard.db");
        let conn = banco_com_uma_transacao(&caminho);
        assert!(verificar_integridade(&conn).unwrap().is_empty());

        quebrar_chave_estrangeira(&caminho);
        let problemas = verificar_integridade(&conn).unwrap();
        assert_eq!(problemas.len(), 1, "{problemas:?}");
        assert!(problemas[0].contains("chave estrangeira inválida na tabela transacoes"));
    }

    #[test]
    fn restauracao_recusa_backup_corrompido_sem_tocar_no_banco() {
        let pasta = PastaTemporaria::nova();
        let ruim = pasta.caminho().join("ruim.db");
        drop(banco_com_uma_transacao(&ruim));
        quebrar_chave_estrangeira(&ruim);

        let mut conn = banco_com_uma_transacao(&pasta.caminho().join("lampard.db"));
        let erro = restaurar_backup(&mut conn, &ruim).unwrap_err().to_string();
        assert!(erro.contains("está corrompido"), "{erro}");
        assert_eq!(total(&conn), 1, "o banco atual não muda");
    }

    #[test]
    fn restauracao_recusa_backup_de_versao_futura() {
        let pasta = PastaTemporaria::nova();
        let futuro = pasta.caminho().join("futuro.db");
        let conn_futuro = banco_com_uma_transacao(&futuro);
        conn_futuro
            .pragma_update(None, "user_version", migracoes::VERSAO_ATUAL + 1)
            .unwrap();
        drop(conn_futuro);

        let mut conn = abrir(&pasta.caminho().join("lampard.db")).unwrap();
        let erro = restaurar_backup(&mut conn, &futuro).unwrap_err();
        assert!(
            matches!(erro, Erro::EsquemaFuturo { encontrada, .. } if encontrada == migracoes::VERSAO_ATUAL + 1),
            "{erro}"
        );
        assert_eq!(total(&conn), 0, "nada foi restaurado");
    }

    #[test]
    fn restauracao_recusa_arquivo_inexistente_ou_que_nao_e_banco() {
        let pasta = PastaTemporaria::nova();
        let mut conn = banco_com_uma_transacao(&pasta.caminho().join("lampard.db"));

        let erro = restaurar_backup(&mut conn, &pasta.caminho().join("nao-existe.db")).unwrap_err();
        assert!(matches!(erro, Erro::NaoEncontrado(_)), "{erro}");

        let texto = pasta.caminho().join("texto.db");
        std::fs::write(&texto, "não sou um banco").unwrap();
        let erro = restaurar_backup(&mut conn, &texto).unwrap_err().to_string();
        assert!(erro.contains("não parece ser um backup válido"), "{erro}");
        assert_eq!(total(&conn), 1);
    }

    #[test]
    fn backup_nao_sobrescreve_arquivo_existente() {
        let pasta = PastaTemporaria::nova();
        let conn = banco_com_uma_transacao(&pasta.caminho().join("lampard.db"));
        let destino = pasta.caminho().join("copia.db");
        std::fs::write(&destino, "conteúdo anterior").unwrap();
        let erro = criar_backup(&conn, &destino).unwrap_err().to_string();
        assert!(erro.contains("já existe"), "{erro}");
        assert_eq!(
            std::fs::read_to_string(&destino).unwrap(),
            "conteúdo anterior"
        );
    }
}
