# Lampard

**Relatórios financeiros locais e privados no seu terminal — CLI e TUI, escrito em Rust.**

[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/mayandev1/lampard/actions/workflows/ci.yml/badge.svg)](https://github.com/mayandev1/lampard/actions/workflows/ci.yml)
![Versão: 0.1.0](https://img.shields.io/badge/vers%C3%A3o-0.1.0-green.svg)

🇺🇸 [Read in English](README.md)

---

> **Versão 0.1.0** — primeira versão. Veja o que ela inclui no [CHANGELOG](CHANGELOG.md).

## Sobre

O Lampard lê seus extratos bancários e planilhas, organiza receitas e despesas,
categoriza transações automaticamente e gera relatórios financeiros claros —
tudo **offline**, com seus dados armazenados **somente na sua máquina**.

Há duas formas de uso:

- **CLI** — comandos rápidos e automatizáveis para importar, gerar relatórios e exportar.
- **TUI** — um painel interativo no terminal para navegar por transações, categorias e relatórios.

O projeto é pensado para o usuário brasileiro (por exemplo, valores como `R$ 1.250,50`),
por isso **o código-fonte, os comandos e as mensagens são escritos em português**.

## Funcionalidades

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
- Banco, backups e exportações só podem ser lidos pelo seu usuário (`0600`), e
  dados apagados são sobrescritos (`secure_delete`).
- Extratos importados são higienizados (sem sequências de controle do terminal) e
  CSVs exportados são protegidos contra injeção de fórmulas em planilhas.
- O `.gitignore`, um hook de pre-commit e a CI impedem que bancos, extratos,
  CPF/CNPJ, números de cartão e de conta bancária sejam versionados.
- Exemplos e testes usam **somente dados fictícios**.

O banco não é criptografado: use criptografia de disco para protegê-lo.
Veja o [SECURITY.md](SECURITY.md) para o modelo de ameaças e como relatar uma vulnerabilidade.

## Tecnologias

| Finalidade | Tecnologia |
|---|---|
| Linguagem | [Rust](https://www.rust-lang.org/) (estável) |
| CLI | [clap](https://crates.io/crates/clap) |
| TUI | [ratatui](https://crates.io/crates/ratatui) + [crossterm](https://crates.io/crates/crossterm) |
| Banco de dados | SQLite (embutido) via [rusqlite](https://crates.io/crates/rusqlite) |
| Valores monetários | [rust_decimal](https://crates.io/crates/rust_decimal) — gravados em centavos inteiros |
| Datas | [chrono](https://crates.io/crates/chrono) |
| Importação | [csv](https://crates.io/crates/csv), [calamine](https://crates.io/crates/calamine) |
| Exportação | [serde](https://crates.io/crates/serde) + [serde_json](https://crates.io/crates/serde_json); PDF por um gerador próprio e enxuto (sem dependências extras) |
| Erros | [thiserror](https://crates.io/crates/thiserror) |

## Requisitos

- Rust estável, instalado via [rustup](https://www.rust-lang.org/tools/install)
- Linux (desenvolvido e testado no Linux Mint 22 / Ubuntu 24.04); outras plataformas estão planejadas

## Instalação

Compile a partir do código-fonte:

```bash
git clone https://github.com/mayandev1/lampard.git
cd lampard
cargo install --path .
```

O comando `lampard` é instalado em `~/.cargo/bin`.

## Como usar

Use `lampard --help` ou `lampard <comando> --help` para ver todas as opções.
Um extrato fictício está disponível em [`examples/extrato_exemplo.csv`](examples/extrato_exemplo.csv).

```bash
# Importar um extrato: mostra a prévia (colunas, erros, duplicidades) e pede confirmação
lampard importar examples/extrato_exemplo.csv

# Relatórios no terminal
lampard relatorio resumo
lampard relatorio mensal --mes 12 --ano 2026
lampard relatorio comparacao --periodo 2026-12 --comparar-com 2026-11

# Exportar (CSV, JSON ou PDF)
lampard exportar --formato pdf --periodo 2026-12

# Categorias, regras e reclassificação manual
lampard categorias listar
lampard regras criar "pet shop" --categoria Compras
lampard transacoes categorizar 42 Lazer

# Backup
lampard backup criar

# Interface interativa no terminal
lampard tui
```

### Comandos

| Comando | Para que serve |
|---|---|
| `importar <arquivo>` | Importa CSV/XLSX/XLS. Opções: `--previa`, `--sim`, `--mapear campo=coluna`, `--separador`, `--aba`, `--conta`, `--positivo-e-despesa`, `--incluir-duplicadas` |
| `importacoes` | Histórico de importações |
| `transacoes listar` | Lista com filtros: `--periodo`, `--mes/--ano`, `--de/--ate`, `--tipo`, `--categoria`, `--busca`, `--limite` |
| `transacoes categorizar <id> <categoria>` | Reclassificação manual (preservada pela recategorização) |
| `transacoes recategorizar` | Reaplica as regras (`--incluir-manuais` para todas) |
| `categorias listar \| criar \| renomear \| excluir` | Gerência de categorias (`excluir --mover-para` preserva os vínculos) |
| `regras listar \| criar \| editar \| excluir` | Regras de categorização por palavra-chave, com prioridade |
| `relatorio <tipo>` | `resumo`, `receitas`, `despesas`, `categorias`, `mensal`, `comparacao`, `historico` |
| `exportar -f <csv\|json\|pdf>` | Exporta um relatório (`-r <tipo>`, `-o <arquivo>`, `--sobrescrever`) |
| `backup criar \| restaurar` | Backup consistente e restauração (com cópia de segurança automática) |
| `banco info \| verificar` | Dados do banco e verificação de integridade |
| `tui` | Interface interativa no terminal |

Os dados ficam em `~/.local/share/lampard/lampard.db` (altere com `--banco` ou `LAMPARD_BANCO`).

### TUI

`lampard tui` abre um painel com sete telas: **Dashboard**, **Transações**,
**Categorias** (categorias e regras), **Relatórios**, **Importar**, **Configurações**
e **Sair**. Pressione `?` em qualquer tela para ver os atalhos dela.

| Teclas | Ação |
|---|---|
| `↑ ↓` `Tab` / `1`–`7` | Navegar no menu / ir direto a uma tela |
| `Enter` / `Esc` | Entrar na tela / voltar ao menu |
| `← →` | Mês anterior / seguinte (dashboard, transações, relatórios) |
| `/` | Buscar transações pela descrição |
| `e` | Exportar o relatório atual (PDF, CSV ou JSON) |
| `q` / `Ctrl+C` | Sair |

A TUI percebe mudanças feitas pela CLI (ou por outro processo) e se atualiza sozinha.

## Estrutura do projeto

```text
src/
├── main.rs            # ponto de entrada: lê os argumentos e chama a biblioteca
├── lib.rs             # raiz da biblioteca
├── cli/               # interface de linha de comando (clap)
├── tui/               # interface interativa no terminal (ratatui)
├── banco/             # SQLite: conexão, migrações, backup e consultas
├── modelos/           # tipos de domínio: transação, categoria, dinheiro, período
├── importadores/      # leitura de CSV/Excel, mapeamento, validação, duplicidades
├── categorizacao.rs   # regras de categorização por palavra-chave
├── processamento.rs   # totais, médias, categorias, evolução mensal, comparação
├── relatorios/        # geração e layout dos relatórios
└── exportadores/      # exportação CSV, JSON e PDF
migracoes/             # migrações SQL versionadas (embutidas no binário)
tests/                 # testes de integração e de ponta a ponta
examples/              # dados fictícios de exemplo
scripts/               # verificar-privacidade.sh: barra dados reais (hook e CI)
.githooks/             # hook de pre-commit (ative com: git config core.hooksPath .githooks)
.github/               # CI (fmt, clippy, testes, privacidade, cargo audit) e Dependabot
```

## Como contribuir

Contribuições são bem-vindas! Leia o [CONTRIBUTING.md](CONTRIBUTING.md) e o nosso
[Código de Conduta](CODE_OF_CONDUCT.md) antes de abrir uma issue ou pull request.

**Nunca inclua dados financeiros reais em issues, pull requests, testes ou exemplos.**
Problemas de segurança são relatados em privado — veja o [SECURITY.md](SECURITY.md).

## Licença

Distribuído sob a [Licença MIT](LICENSE).
