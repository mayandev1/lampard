use anyhow::Context;

fn main() -> anyhow::Result<()> {
    let caminho = lampard::banco::caminho_padrao()?;
    let conn = lampard::banco::abrir(&caminho)
        .with_context(|| format!("não foi possível abrir o banco em {}", caminho.display()))?;
    let versao = lampard::banco::versao_esquema(&conn)?;
    println!("Lampard {}", lampard::versao());
    println!("Banco: {} (esquema v{versao})", caminho.display());
    Ok(())
}
