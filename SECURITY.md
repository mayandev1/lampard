# Security Policy / Política de Segurança

🇺🇸 English below · 🇧🇷 [Português abaixo](#português)

---

## English

### Supported versions

| Version | Supported |
|---|---|
| 0.1.x | ✅ |

### Reporting a vulnerability

**Do not open a public issue for security problems.** Use GitHub's private
reporting instead: go to the repository's **Security** tab and click
**Report a vulnerability**.

Please include the affected version, the steps to reproduce and the impact you
expect. **Never send real financial data** — reproduce the problem with a
fictitious file. You should receive a first answer within 7 days.

### What Lampard protects against

Lampard is an offline application that stores personal financial data on the
user's own machine. Its design assumes that **other users of the same computer**
and **files coming from outside** (bank statements) are not trustworthy.

| Risk | Protection |
|---|---|
| Other local users reading your data | Database, backups and exports are created with permission `0600`; the data folder with `0700`. Overwritten exports go back to `0600`. |
| Deleted data recovered from the database file | SQLite `secure_delete` is on: deleted rows are overwritten with zeros. |
| A statement with terminal escape sequences (`ESC`) or text-direction marks | Control and bidirectional characters are removed from every imported cell. |
| Formula injection when opening an exported CSV in a spreadsheet | Texts starting with `=`, `+`, `-` or `@` get a leading apostrophe. |
| SQL injection | Every query uses bound parameters. |
| Memory-safety bugs | `unsafe` code is forbidden (`unsafe_code = "forbid"`). |
| Rounding errors with money | Exact decimal types; never `f32`/`f64`. |
| Data leaving the machine | No network access, no telemetry, no external services. |
| Real data committed to the repository | `.gitignore`, a pre-commit hook and a CI job block databases, statements, CPF/CNPJ, card and bank account numbers. |
| Vulnerable dependencies | CI runs `cargo audit`; Dependabot proposes updates. |

### Out of scope

- An attacker with access to **your** user account or with root access: the
  database is **not encrypted**. Use full-disk encryption (e.g. LUKS) to protect
  data at rest.
- Exported files and backups you copy elsewhere: they contain your financial data.

### Known risks

- `chrono` is flagged as unmaintained ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)).
  There is no known vulnerability; a replacement will be evaluated in a future version.

---

## Português

### Versões com suporte

| Versão | Suporte |
|---|---|
| 0.1.x | ✅ |

### Como relatar uma vulnerabilidade

**Não abra uma issue pública para problemas de segurança.** Use o relato
privado do GitHub: na aba **Security** do repositório, clique em
**Report a vulnerability**.

Informe a versão afetada, os passos para reproduzir e o impacto esperado.
**Nunca envie dados financeiros reais** — reproduza o problema com um arquivo
fictício. A primeira resposta deve chegar em até 7 dias.

### Do que o Lampard protege

O Lampard é um aplicativo offline que guarda dados financeiros pessoais na
própria máquina do usuário. O projeto parte do princípio de que **outros
usuários do mesmo computador** e **arquivos vindos de fora** (extratos) não são
confiáveis.

| Risco | Proteção |
|---|---|
| Outros usuários locais lendo seus dados | Banco, backups e exportações são criados com permissão `0600`; a pasta de dados com `0700`. Exportações sobrescritas voltam a `0600`. |
| Dados apagados recuperados do arquivo do banco | `secure_delete` do SQLite ativado: linhas apagadas são sobrescritas com zeros. |
| Extrato com sequências de terminal (`ESC`) ou marcas de direção de texto | Caracteres de controle e bidirecionais são removidos de toda célula importada. |
| Injeção de fórmulas ao abrir um CSV exportado numa planilha | Textos que começam com `=`, `+`, `-` ou `@` recebem um apóstrofo na frente. |
| Injeção de SQL | Todas as consultas usam parâmetros. |
| Erros de memória | Código `unsafe` proibido (`unsafe_code = "forbid"`). |
| Arredondamento de dinheiro | Tipos decimais exatos; nunca `f32`/`f64`. |
| Dados saindo da máquina | Sem acesso à rede, sem telemetria, sem serviços externos. |
| Dados reais versionados no repositório | `.gitignore`, hook de pre-commit e verificação na CI barram bancos, extratos, CPF/CNPJ, números de cartão e de conta bancária. |
| Dependências vulneráveis | A CI roda `cargo audit`; o Dependabot propõe atualizações. |

### Fora do escopo

- Alguém com acesso à **sua** conta de usuário ou ao root: o banco **não é
  criptografado**. Use criptografia de disco (ex.: LUKS) para proteger os dados
  armazenados.
- Exportações e backups que você copiar para outro lugar: eles contêm seus dados financeiros.

### Riscos conhecidos

- O `chrono` foi marcado como sem manutenção ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)).
  Não há vulnerabilidade conhecida; uma substituição será avaliada numa próxima versão.
