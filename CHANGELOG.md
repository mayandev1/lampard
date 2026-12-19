# Changelog

Todas as mudanças relevantes do Lampard são registradas aqui.

O formato segue o [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o
projeto adota o [Versionamento Semântico](https://semver.org/lang/pt-BR/). Enquanto a
versão for `0.x`, mudanças incompatíveis podem ocorrer entre versões menores.

## [Não lançado]

## [0.1.2] - 2026-12-19

### Corrigido

- Médias mensais e evolução mensal de um período longo (ex.: `--ano 2026`)
  contam só do primeiro ao último mês com dados. Antes, quem começou a usar o
  Lampard em outubro via a média dividida por 12 meses, quatro vezes menor que
  a real, e nove meses zerados no relatório mensal. Meses vazios no meio do
  intervalo continuam aparecendo.

## [0.1.1] - 2026-12-18

### Alterado

- Dependências atualizadas: `rusqlite` 0.44, `chrono` 0.4.46 e
  `rust_xlsxwriter` 0.106.
- CI usa `actions/checkout@v7`, compatível com repositórios SHA-256.

### Corrigido

- Comandos de consulta (`relatorio`, `exportar`, listagens, `banco info`,
  `backup criar` etc.) não criam mais um banco vazio quando o caminho não existe:
  agora falham com uma mensagem clara. Antes, um `--banco` digitado errado
  mostrava tudo zerado, como se os dados tivessem sumido. Só `importar`,
  `categorias criar`, `regras criar`, `backup restaurar` e `tui` criam o banco.

## [0.1.0] - 2026-12-17

Primeira versão.

### Adicionado

- **Banco de dados SQLite local** com migrações versionadas embutidas no binário,
  modo WAL, chaves estrangeiras, backup consistente, restauração com cópia de
  segurança automática e verificação de integridade.
- **Importação de CSV e Excel** (`.xlsx`, `.xls`): detecção de separador e de
  codificação (UTF-8 ou Windows-1252), mapeamento automático e manual de colunas,
  prévia, validação linha a linha, detecção de duplicidades, colunas separadas de
  crédito e débito, sufixos D/C e linhas de saldo ignoradas.
- **Categorização automática** por palavras-chave, com prioridade, regras padrão
  para gastos comuns no Brasil e reclassificação manual preservada.
- **Processamento financeiro** com decimais exatos: totais, médias, despesas por
  categoria, evolução mensal com saldo acumulado e comparação entre períodos.
- **Relatórios**: resumo, receitas, despesas, categorias, mensal, comparação e histórico.
- **Exportação** em CSV (padrão brasileiro), JSON e PDF (gerador próprio, sem
  dependências extras).
- **CLI** completa em português: `importar`, `importacoes`, `transacoes`,
  `categorias`, `regras`, `relatorio`, `exportar`, `backup`, `banco` e `tui`.
- **TUI** com dashboard, transações (busca, filtros e recategorização), categorias e
  regras, relatórios com exportação, importação com prévia e configurações; ajuda
  de atalhos (`?`), restauração segura do terminal e atualização automática quando
  outro processo grava no banco.
- Testes de unidade, de integração e de ponta a ponta (jornada completa e
  equivalência entre TUI e CLI).

### Segurança

- Banco, backups e exportações criados com permissão `0600` (pasta `0700`);
  exportações sobrescritas voltam a `0600`.
- `secure_delete` do SQLite ativado: dados apagados são sobrescritos com zeros.
- Caracteres de controle e de direção de texto removidos das células importadas,
  impedindo que um extrato envie comandos ao terminal.
- Proteção contra injeção de fórmulas no CSV exportado.
- `unsafe` proibido no projeto; valores monetários nunca usam ponto flutuante.
- Verificador de dados reais (`scripts/verificar-privacidade.sh`) no hook de
  pre-commit e na CI: bloqueia bancos, extratos, CPF/CNPJ, cartões e contas.
- CI com formatação, clippy, testes, verificação de privacidade e `cargo audit`;
  Dependabot para atualizações.
- Política de segurança e modelo de ameaças em [SECURITY.md](SECURITY.md).

[Não lançado]: https://github.com/mayandev1/lampard/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/mayandev1/lampard/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/mayandev1/lampard/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/mayandev1/lampard/releases/tag/v0.1.0
