# Lampard

**Local-first financial reports in your terminal — CLI and TUI, written in Rust.**

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Status: early development](https://img.shields.io/badge/status-early%20development-orange.svg)

🇧🇷 [Leia em português](README.pt-BR.md)

---

> ⚠️ **Early development.** Lampard is being built step by step and is not usable yet.
> The features below describe the planned scope of the first release.

## About

Lampard reads your bank statements and spreadsheets, organizes income and expenses,
categorizes transactions automatically and generates clear financial reports —
all **offline**, with your data stored **only on your machine**.

It offers two ways to work:

- **CLI** — fast, scriptable commands for import, reports and export.
- **TUI** — an interactive terminal dashboard to browse transactions, categories and reports.

The project is developed with Brazilian users in mind (e.g. `R$ 1.250,50` amounts),
so **the source code, commands and messages are written in Brazilian Portuguese**.

## Planned features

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
| TUI | [ratatui](https://crates.io/crates/ratatui) + [crossterm](https://crates.io/crates/crossterm) |
| Database | SQLite via [rusqlite](https://crates.io/crates/rusqlite) |
| Money | [rust_decimal](https://crates.io/crates/rust_decimal) |
| Import | [csv](https://crates.io/crates/csv), [calamine](https://crates.io/crates/calamine) |

The final list of dependencies will be documented as each one is added.

## Requirements

- Rust stable, installed via [rustup](https://www.rust-lang.org/tools/install)
- Linux (developed and tested on Linux Mint 22 / Ubuntu 24.04); other platforms are planned

## Installation

Not available yet. Once the first version is published, it will be possible to build from source:

```bash
git clone https://github.com/mayandev1/lampard.git
cd lampard
cargo build --release
```

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our
[Code of Conduct](CODE_OF_CONDUCT.md) before opening an issue or pull request.

**Never include real financial data in issues, pull requests, tests or examples.**

## License

Distributed under the [MIT License](LICENSE).
