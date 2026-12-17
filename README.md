# Lampard

**Local-first financial reports in your terminal — CLI and TUI, written in Rust.**

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Status: early development](https://img.shields.io/badge/status-early%20development-orange.svg)

🇧🇷 [Leia em português](README.pt-BR.md)

---

> ⚠️ **Early development.** The command-line interface (CLI) already works; the
> interactive terminal interface (TUI) is in progress. Expect breaking changes until v0.1.0.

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
- The repository's `.gitignore` blocks databases, statements, spreadsheets and reports by default.
- Examples and tests use **fictitious data only**.

## Tech stack

| Purpose | Technology |
|---|---|
| Language | [Rust](https://www.rust-lang.org/) (stable) |
| CLI | [clap](https://crates.io/crates/clap) |
| TUI (in progress) | [ratatui](https://crates.io/crates/ratatui) + [crossterm](https://crates.io/crates/crossterm) |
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

# Interactive terminal interface (work in progress: dashboard, transactions, categories, rules and reports)
lampard tui
```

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
```

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our
[Code of Conduct](CODE_OF_CONDUCT.md) before opening an issue or pull request.

**Never include real financial data in issues, pull requests, tests or examples.**

## License

Distributed under the [MIT License](LICENSE).
