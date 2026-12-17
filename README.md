# Lampard

**Local-first financial reports in your terminal — CLI and TUI, written in Rust.**

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/mayandev1/lampard/actions/workflows/ci.yml/badge.svg)](https://github.com/mayandev1/lampard/actions/workflows/ci.yml)
![Version: 0.1.0](https://img.shields.io/badge/version-0.1.0-green.svg)

🇧🇷 [Leia em português](README.pt-BR.md)

---

> **Version 0.1.0** — first release. See what's included in the [CHANGELOG](CHANGELOG.md).

## About

Lampard reads your bank statements and spreadsheets, organizes income and expenses,
categorizes transactions automatically and generates clear financial reports —
all **offline**, with your data stored **only on your machine**.

It offers two ways to work:

- **CLI** — fast, scriptable commands for import, reports and export.
- **TUI** — an interactive terminal dashboard to browse transactions, categories and reports.

The project is developed with Brazilian users in mind (e.g. `R$ 1.250,50` amounts),
so **the source code, commands and messages are written in Brazilian Portuguese**.

## Features

- Import **CSV** and **Excel** (`.xlsx`, `.xls`) files, with column mapping,
  preview, validation and duplicate detection.
- Exact money arithmetic using decimal types — never floating point.
- Rule- and keyword-based **automatic categorization**, with editable categories and rules.
- Reports: summary, income/expenses by period, expenses by category,
  monthly evolution and period comparison.
- Export reports to **CSV**, **JSON** and **PDF**.
- Local storage in **SQLite**, with migrations, backup and restore.
- No external services, no telemetry, no AI APIs.

## Privacy first

Lampard handles personal financial data, so privacy is a design requirement:

- Everything runs locally; nothing is sent over the network.
- The database, backups and exports are readable only by your user (`0600`),
  and deleted data is overwritten (`secure_delete`).
- Imported statements are sanitized (no terminal escape sequences) and exported
  CSV files are protected against spreadsheet formula injection.
- The repository's `.gitignore`, a pre-commit hook and CI block databases, statements,
  CPF/CNPJ, card and bank account numbers from ever being committed.
- Examples and tests use **fictitious data only**.

The database is not encrypted: use full-disk encryption to protect it at rest.
See [SECURITY.md](SECURITY.md) for the threat model and how to report a vulnerability.

## Tech stack

| Purpose | Technology |
|---|---|
| Language | [Rust](https://www.rust-lang.org/) (stable) |
| CLI | [clap](https://crates.io/crates/clap) |
| TUI | [ratatui](https://crates.io/crates/ratatui) + [crossterm](https://crates.io/crates/crossterm) |
| Database | SQLite (bundled) via [rusqlite](https://crates.io/crates/rusqlite) |
| Money | [rust_decimal](https://crates.io/crates/rust_decimal) — stored as integer cents |
| Dates | [chrono](https://crates.io/crates/chrono) |
| Import | [csv](https://crates.io/crates/csv), [calamine](https://crates.io/crates/calamine) |
| Export | [serde](https://crates.io/crates/serde) + [serde_json](https://crates.io/crates/serde_json); PDF via a small built-in generator (no extra dependencies) |
| Errors | [thiserror](https://crates.io/crates/thiserror) |

## Requirements

- Rust stable, installed via [rustup](https://www.rust-lang.org/tools/install)
- Linux (developed and tested on Linux Mint 22 / Ubuntu 24.04); other platforms are planned

## Installation

Build from source:

```bash
git clone https://github.com/mayandev1/lampard.git
cd lampard
cargo install --path .
```

This installs the `lampard` command in `~/.cargo/bin`.

## Usage

Commands are in Portuguese. Run `lampard --help` or `lampard <command> --help` for every option.
A fictitious statement is available at [`examples/extrato_exemplo.csv`](examples/extrato_exemplo.csv).

```bash
# Import a statement: shows a preview (columns, errors, duplicates) and asks for confirmation
lampard importar examples/extrato_exemplo.csv

# Reports in the terminal
lampard relatorio resumo
lampard relatorio mensal --mes 12 --ano 2026
lampard relatorio comparacao --periodo 2026-12 --comparar-com 2026-11

# Export (CSV, JSON or PDF)
lampard exportar --formato pdf --periodo 2026-12

# Categories, rules and manual reclassification
lampard categorias listar
lampard regras criar "pet shop" --categoria Compras
lampard transacoes categorizar 42 Lazer

# Backup
lampard backup criar

# Interactive terminal interface
lampard tui
```

### Commands

| Command | What it does |
|---|---|
| `importar <file>` | Imports CSV/XLSX/XLS. Options: `--previa`, `--sim`, `--mapear field=column`, `--separador`, `--aba`, `--conta`, `--positivo-e-despesa`, `--incluir-duplicadas` |
| `importacoes` | Import history |
| `transacoes listar` | Lists transactions with filters: `--periodo`, `--mes/--ano`, `--de/--ate`, `--tipo`, `--categoria`, `--busca`, `--limite` |
| `transacoes categorizar <id> <category>` | Manual reclassification (kept when rules are reapplied) |
| `transacoes recategorizar` | Reapplies the rules (`--incluir-manuais` for all) |
| `categorias listar \| criar \| renomear \| excluir` | Manages categories (`excluir --mover-para` keeps the links) |
| `regras listar \| criar \| editar \| excluir` | Keyword categorization rules, with priority |
| `relatorio <type>` | `resumo`, `receitas`, `despesas`, `categorias`, `mensal`, `comparacao`, `historico` |
| `exportar -f <csv\|json\|pdf>` | Exports a report (`-r <type>`, `-o <file>`, `--sobrescrever`) |
| `backup criar \| restaurar` | Consistent backup and restore (with an automatic safety copy) |
| `banco info \| verificar` | Database info and integrity check |
| `tui` | Interactive terminal interface |

### TUI

`lampard tui` opens a dashboard with seven screens: **Dashboard**, **Transações**
(transactions), **Categorias** (categories and rules), **Relatórios** (reports),
**Importar** (import), **Configurações** (settings) and **Sair** (quit).
Press `?` on any screen to see its shortcuts.

| Keys | Action |
|---|---|
| `↑ ↓` `Tab` / `1`–`7` | Move through the menu / jump to a screen |
| `Enter` / `Esc` | Enter a screen / back to the menu |
| `← →` | Previous / next month (dashboard, transactions, reports) |
| `/` | Search transactions by description |
| `e` | Export the current report (PDF, CSV or JSON) |
| `q` / `Ctrl+C` | Quit |

The TUI notices changes made by the CLI (or another process) and refreshes itself.

Data is stored in `~/.local/share/lampard/lampard.db` (override with `--banco` or `LAMPARD_BANCO`).

## Project structure

```text
src/
├── main.rs            # entry point: parses arguments and calls the library
├── lib.rs             # library root
├── cli/               # command-line interface (clap)
├── tui/               # interactive terminal interface (ratatui)
├── banco/             # SQLite: connection, migrations, backup, queries
├── modelos/           # domain types: transaction, category, money, period
├── importadores/      # CSV/Excel reading, column mapping, validation, duplicates
├── categorizacao.rs   # keyword-based categorization rules
├── processamento.rs   # totals, averages, categories, monthly evolution, comparison
├── relatorios/        # report generation and layout
└── exportadores/      # CSV, JSON and PDF export
migracoes/             # versioned SQL migrations (embedded in the binary)
tests/                 # integration and end-to-end tests
examples/              # fictitious sample data
scripts/               # verificar-privacidade.sh: blocks real data (hook and CI)
.githooks/             # pre-commit hook (enable with: git config core.hooksPath .githooks)
.github/               # CI (fmt, clippy, tests, privacy, cargo audit) and Dependabot
```

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our
[Code of Conduct](CODE_OF_CONDUCT.md) before opening an issue or pull request.

**Never include real financial data in issues, pull requests, tests or examples.**
Security issues are reported privately — see [SECURITY.md](SECURITY.md).

## License

Distributed under the [MIT License](LICENSE).
