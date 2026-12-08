# Lampard

**Relatórios financeiros locais e privados no seu terminal — CLI e TUI, escrito em Rust.**

[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg)](LICENSE)
![Status: em desenvolvimento](https://img.shields.io/badge/status-em%20desenvolvimento-orange.svg)

🇺🇸 [Read in English](README.md)

---

> ⚠️ **Em desenvolvimento inicial.** O Lampard está sendo construído por etapas e ainda não pode ser usado.
> As funcionalidades abaixo descrevem o escopo planejado para a primeira versão.

## Sobre

O Lampard lê seus extratos bancários e planilhas, organiza receitas e despesas,
categoriza transações automaticamente e gera relatórios financeiros claros —
tudo **offline**, com seus dados armazenados **somente na sua máquina**.

Há duas formas de uso:

- **CLI** — comandos rápidos e automatizáveis para importar, gerar relatórios e exportar.
- **TUI** — um painel interativo no terminal para navegar por transações, categorias e relatórios.

O projeto é pensado para o usuário brasileiro (por exemplo, valores como `R$ 1.250,50`),
por isso **o código-fonte, os comandos e as mensagens são escritos em português**.

## Funcionalidades planejadas

- Importação de arquivos **CSV** e **Excel** (`.xlsx`, `.xls`), com mapeamento de colunas,
  pré-visualização, validação e detecção de duplicidades.
- Cálculos monetários exatos com tipos decimais — nunca ponto flutuante.
- **Categorização automática** baseada em regras e palavras-chave, com categorias e regras editáveis.
- Relatórios: resumo, receitas e despesas por período, despesas por categoria,
  evolução mensal e comparação entre períodos.
- Exportação de relatórios em **CSV**, **JSON** e **PDF**.
- Armazenamento local em **SQLite**, com migrações, backup e restauração.
- Sem serviços externos, sem telemetria, sem APIs de IA.

## Privacidade em primeiro lugar

O Lampard lida com dados financeiros pessoais, então a privacidade é um requisito de projeto:

- Tudo roda localmente; nada é enviado pela rede.
- O `.gitignore` do repositório bloqueia por padrão bancos de dados, extratos, planilhas e relatórios.
- Exemplos e testes usam **somente dados fictícios**.

## Tecnologias

| Finalidade | Tecnologia |
|---|---|
| Linguagem | [Rust](https://www.rust-lang.org/) (estável) |
| CLI | [clap](https://crates.io/crates/clap) |
| TUI | [ratatui](https://crates.io/crates/ratatui) + [crossterm](https://crates.io/crates/crossterm) |
| Banco de dados | SQLite via [rusqlite](https://crates.io/crates/rusqlite) |
| Valores monetários | [rust_decimal](https://crates.io/crates/rust_decimal) |
| Importação | [csv](https://crates.io/crates/csv), [calamine](https://crates.io/crates/calamine) |

A lista final de dependências será documentada à medida que cada uma for adicionada.

## Requisitos

- Rust estável, instalado via [rustup](https://www.rust-lang.org/tools/install)
- Linux (desenvolvido e testado no Linux Mint 22 / Ubuntu 24.04); outras plataformas estão planejadas

## Instalação

Ainda não disponível. Quando a primeira versão for publicada, será possível compilar a partir do código-fonte:

```bash
git clone https://github.com/mayandev1/lampard.git
cd lampard
cargo build --release
```

## Como contribuir

Contribuições são bem-vindas! Leia o [CONTRIBUTING.md](CONTRIBUTING.md) e o nosso
[Código de Conduta](CODE_OF_CONDUCT.md) antes de abrir uma issue ou pull request.

**Nunca inclua dados financeiros reais em issues, pull requests, testes ou exemplos.**

## Licença

Distribuído sob a [Licença MIT](LICENSE).
