//! Migrações do esquema do banco.
//!
//! Cada arquivo em `migracoes/` é embutido no binário com `include_str!`, então
//! o Lampard não depende de arquivos externos em tempo de execução.
//!
//! A versão do esquema fica no `PRAGMA user_version`, um inteiro guardado no
//! cabeçalho do próprio arquivo SQLite. Cada migração roda dentro de uma
//! transação: ou é aplicada por inteiro, ou nada muda.
//!
//! **Regra de ouro:** uma migração publicada nunca é editada. Para mudar o
//! esquema, crie um novo arquivo com o próximo número.

use rusqlite::Connection;

use crate::erro::{Erro, Resultado};

/// Migrações em ordem. A posição `i` corresponde à versão `i + 1`.
const MIGRACOES: &[&str] = &[
    include_str!("../../migracoes/0001_configuracoes.sql"),
    include_str!("../../migracoes/0002_esquema_inicial.sql"),
    include_str!("../../migracoes/0003_regras_padrao.sql"),
];

/// Versão de esquema que esta versão do Lampard conhece.
pub const VERSAO_ATUAL: u32 = MIGRACOES.len() as u32;

/// Lê a versão de esquema gravada no banco.
pub fn versao_esquema(conn: &Connection) -> Resultado<u32> {
    Ok(conn.query_row("PRAGMA user_version", [], |linha| linha.get(0))?)
}

/// Aplica as migrações pendentes e devolve a versão final do esquema.
///
/// Pode ser chamada várias vezes: se o banco já estiver atualizado, nada acontece.
pub fn migrar(conn: &mut Connection) -> Resultado<u32> {
    let atual = versao_esquema(conn)?;
    if atual > VERSAO_ATUAL {
        return Err(Erro::EsquemaFuturo {
            encontrada: atual,
            suportada: VERSAO_ATUAL,
        });
    }

    for (indice, sql) in MIGRACOES.iter().enumerate().skip(atual as usize) {
        let versao = indice as u32 + 1;
        let tx = conn.transaction()?;
        tx.execute_batch(sql)
            .map_err(|origem| Erro::Migracao { versao, origem })?;
        tx.pragma_update(None, "user_version", versao)?;
        tx.commit()?;
    }

    Ok(VERSAO_ATUAL)
}
