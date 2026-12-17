# Contributing to Lampard / Como contribuir com o Lampard

🇺🇸 English below · 🇧🇷 [Português abaixo](#português)

---

## English

Thanks for your interest in Lampard! This guide explains how to propose changes.

### Before you start

- Read the [Code of Conduct](CODE_OF_CONDUCT.md).
- For anything larger than a small fix, **open an issue first** to discuss the idea.
- The source code, identifiers, CLI commands and user messages are written in
  **Brazilian Portuguese**. Issues and pull requests may be written in English or Portuguese.

### 🔒 Never share real financial data

This is the most important rule of the project.

- Do **not** attach real bank statements, spreadsheets, databases or reports to issues or PRs.
- Test files and examples must contain **fictitious data only**
  (made-up names, descriptions, amounts and account numbers).
- Fixtures go in `tests/fixtures/`, examples go in `examples/` — these are the only
  folders where `.csv` and `.xlsx` files can be committed.
- Use obviously fake numbers for documents and accounts (`0000`, `00000-0`).
  A fictitious value that must look real can be allowed with the comment
  `privacidade: permitir` on the same line.
- When reporting a bug with a file, reproduce it with an anonymized or fictitious sample.

### Development setup

1. Install Rust stable via [rustup](https://www.rust-lang.org/tools/install).
2. Fork the repository and clone your fork:

   ```bash
   git clone https://github.com/<your-user>/lampard.git
   cd lampard
   ```

3. Create a branch from `main`:

   ```bash
   git switch -c feat/short-description
   ```

4. Enable the privacy hook, which blocks commits containing databases,
   statements, CPF/CNPJ, card or bank account numbers:

   ```bash
   git config core.hooksPath .githooks
   ```

### Quality checks

Every pull request must pass:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
scripts/verificar-privacidade.sh --todos
```

The same checks, plus `cargo audit`, run automatically in CI.
Security problems are reported privately — see [SECURITY.md](SECURITY.md).

Guidelines:

- Never use `f32`/`f64` for money; use the project's decimal type.
- Add or update tests for the behavior you change.
- Keep changes small and focused — one topic per pull request.
- Document public functions and modules.

### Commit messages

We follow [Conventional Commits](https://www.conventionalcommits.org/), with the type
in English and the description in Portuguese or English:

```text
feat: adiciona importação de arquivos XLSX
fix: corrige conversão de valores com separador de milhar
docs: atualiza exemplos de uso da CLI
test: adiciona testes de detecção de duplicidades
```

Common types: `feat`, `fix`, `docs`, `test`, `refactor`, `chore`, `ci`.

### Pull requests

1. Make sure all quality checks pass locally.
2. Describe **what** changed and **why**, and link the related issue.
3. Confirm that no real financial data is included.
4. Be patient and open to feedback — reviews are part of the process.

---

## Português

Obrigado pelo interesse no Lampard! Este guia explica como propor mudanças.

### Antes de começar

- Leia o [Código de Conduta](CODE_OF_CONDUCT.md).
- Para qualquer coisa maior que uma correção pequena, **abra uma issue antes** para discutir a ideia.
- O código-fonte, os identificadores, os comandos da CLI e as mensagens ao usuário são escritos em
  **português**. Issues e pull requests podem ser escritos em português ou inglês.

### 🔒 Nunca compartilhe dados financeiros reais

Esta é a regra mais importante do projeto.

- **Não** anexe extratos, planilhas, bancos de dados ou relatórios reais em issues ou PRs.
- Arquivos de teste e exemplos devem conter **somente dados fictícios**
  (nomes, descrições, valores e números de conta inventados).
- Fixtures ficam em `tests/fixtures/` e exemplos em `examples/` — são as únicas
  pastas onde arquivos `.csv` e `.xlsx` podem ser versionados.
- Use números claramente falsos para documentos e contas (`0000`, `00000-0`).
  Um valor fictício que precise parecer real pode ser liberado com o comentário
  `privacidade: permitir` na mesma linha.
- Ao relatar um bug envolvendo um arquivo, reproduza-o com uma amostra anonimizada ou fictícia.

### Ambiente de desenvolvimento

1. Instale o Rust estável via [rustup](https://www.rust-lang.org/tools/install).
2. Faça um fork do repositório e clone o seu fork:

   ```bash
   git clone https://github.com/<seu-usuario>/lampard.git
   cd lampard
   ```

3. Crie uma branch a partir da `main`:

   ```bash
   git switch -c feat/descricao-curta
   ```

4. Ative o hook de privacidade, que barra commits com bancos de dados,
   extratos, CPF/CNPJ, números de cartão ou de conta bancária:

   ```bash
   git config core.hooksPath .githooks
   ```

### Verificações de qualidade

Todo pull request precisa passar em:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
scripts/verificar-privacidade.sh --todos
```

As mesmas verificações, mais o `cargo audit`, rodam automaticamente na CI.
Problemas de segurança são relatados em privado — veja o [SECURITY.md](SECURITY.md).

Diretrizes:

- Nunca use `f32`/`f64` para valores monetários; use o tipo decimal do projeto.
- Adicione ou atualize testes para o comportamento alterado.
- Mantenha as mudanças pequenas e focadas — um assunto por pull request.
- Documente funções e módulos públicos.

### Mensagens de commit

Seguimos o [Conventional Commits](https://www.conventionalcommits.org/pt-br/), com o tipo
em inglês e a descrição em português ou inglês:

```text
feat: adiciona importação de arquivos XLSX
fix: corrige conversão de valores com separador de milhar
docs: atualiza exemplos de uso da CLI
test: adiciona testes de detecção de duplicidades
```

Tipos comuns: `feat`, `fix`, `docs`, `test`, `refactor`, `chore`, `ci`.

### Pull requests

1. Garanta que todas as verificações de qualidade passam localmente.
2. Descreva **o que** mudou e **por quê**, e vincule a issue relacionada.
3. Confirme que nenhum dado financeiro real foi incluído.
4. Tenha paciência e esteja aberto a sugestões — a revisão faz parte do processo.
