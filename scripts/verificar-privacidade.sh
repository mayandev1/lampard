#!/usr/bin/env bash
# Verifica se há dados financeiros ou pessoais reais prestes a entrar no Git.
#
# Uso:
#   scripts/verificar-privacidade.sh              # arquivos preparados (git add) — usado no pre-commit
#   scripts/verificar-privacidade.sh --todos      # todos os arquivos versionados — usado na CI
#   scripts/verificar-privacidade.sh ARQUIVO...   # arquivos indicados (caminhos relativos)
#
# Bloqueia:
#   - bancos SQLite, extratos (.ofx, .qif), planilhas e PDFs fora das pastas
#     de dados fictícios (examples/ e tests/fixtures/), relatórios exportados
#     e arquivos .env;
#   - CPF e CNPJ com dígitos verificadores válidos, números de cartão que
#     passam no algoritmo de Luhn e números de agência ou conta bancária.
#     Números com todos os dígitos iguais (0000, 00000-0) são tidos como
#     fictícios — é a convenção do projeto para exemplos.
#
# Um dado fictício que precise ficar no código pode ser liberado com o
# comentário "privacidade: permitir" na mesma linha.
#
# Os valores encontrados nunca são exibidos por inteiro: a saída da CI é
# pública, e mostrar o dado seria justamente vazá-lo.

set -euo pipefail

raiz=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
modo=preparados
arquivos=()

case "${1:-}" in
    --todos) modo=todos ;;
    -h | --help)
        sed -n '2,22p' "$0" | sed 's/^# \{0,1\}//'
        exit 0
        ;;
    "") ;;
    *)
        modo=indicados
        arquivos=("$@")
        ;;
esac

# Pasta de onde o conteúdo é lido. No modo "preparados", lemos o que está no
# índice do Git (o que vai de fato para o commit), não a cópia de trabalho.
origem=.
temporaria=""
trap 'if [[ -n "$temporaria" ]]; then rm -rf "$temporaria"; fi' EXIT

case "$modo" in
    todos)
        cd "$raiz"
        mapfile -t arquivos < <(git ls-files)
        ;;
    preparados)
        cd "$raiz"
        mapfile -t arquivos < <(git diff --cached --name-only --diff-filter=ACMR)
        temporaria=$(mktemp -d)
        for arquivo in "${arquivos[@]}"; do
            mkdir -p "$temporaria/$(dirname "$arquivo")"
            git show ":$arquivo" >"$temporaria/$arquivo"
        done
        origem=$temporaria
        ;;
esac

problemas=0
relatar() {
    printf '  %s\n' "$1" >&2
    problemas=$((problemas + 1))
}

for arquivo in "${arquivos[@]}"; do
    nome=$(basename "$arquivo")
    minusculo=$(printf '%s' "$nome" | tr '[:upper:]' '[:lower:]')

    # 1. Tipos de arquivo que só contêm dados reais.
    case "$minusculo" in
        *.db | *.db-journal | *.db-wal | *.db-shm | *.sqlite | *.sqlite3)
            relatar "$arquivo: banco de dados SQLite"
            continue
            ;;
        *.ofx | *.qif | *.ods | *.pdf)
            relatar "$arquivo: extrato, planilha ou relatório"
            continue
            ;;
        .env.example) ;;
        .env | .env.*)
            relatar "$arquivo: arquivo de ambiente (pode conter segredos)"
            continue
            ;;
        lampard-*.json)
            relatar "$arquivo: relatório exportado pelo Lampard"
            continue
            ;;
        *.csv | *.xlsx | *.xls)
            case "$arquivo" in
                examples/* | tests/fixtures/*) ;;
                *)
                    relatar "$arquivo: planilha fora de examples/ ou tests/fixtures/"
                    continue
                    ;;
            esac
            ;;
    esac

    # 2. Conteúdo: só arquivos de texto. O Cargo.lock tem apenas hashes.
    caminho="$origem/$arquivo"
    [[ -f "$caminho" ]] || continue
    [[ "$nome" == "Cargo.lock" ]] && continue
    grep -Iq . "$caminho" 2>/dev/null || continue

    # Se o awk falhar, o arquivo NÃO foi verificado: paramos com erro em vez
    # de deixar passar (uma verificação de privacidade falha fechada).
    if ! achados=$(LC_ALL=C awk -v arquivo="$arquivo" '
        function digitos(t) { gsub(/[^0-9]/, "", t); return t }

        function repetido(d,    i) {
            for (i = 2; i <= length(d); i++)
                if (substr(d, i, 1) != substr(d, 1, 1)) return 0
            return 1
        }

        function cpf_valido(d,    i, s, dv) {
            if (length(d) != 11 || repetido(d)) return 0
            s = 0
            for (i = 1; i <= 9; i++) s += substr(d, i, 1) * (11 - i)
            dv = (s * 10) % 11 % 10
            if (dv != substr(d, 10, 1)) return 0
            s = 0
            for (i = 1; i <= 10; i++) s += substr(d, i, 1) * (12 - i)
            dv = (s * 10) % 11 % 10
            return dv == substr(d, 11, 1)
        }

        function cnpj_dv(d, n,    i, s, peso, r) {
            peso = n - 7
            s = 0
            for (i = 1; i <= n; i++) {
                s += substr(d, i, 1) * peso
                peso = (peso == 2) ? 9 : peso - 1
            }
            r = s % 11
            return (r < 2) ? 0 : 11 - r
        }

        function cnpj_valido(d) {
            if (length(d) != 14 || repetido(d)) return 0
            return cnpj_dv(d, 12) == substr(d, 13, 1) && cnpj_dv(d, 13) == substr(d, 14, 1)
        }

        function luhn_valido(d,    i, s, x, par) {
            if (length(d) < 13 || length(d) > 19 || repetido(d)) return 0
            s = 0
            par = 0
            for (i = length(d); i >= 1; i--) {
                x = substr(d, i, 1) + 0
                if (par) { x *= 2; if (x > 9) x -= 9 }
                s += x
                par = !par
            }
            return s % 10 == 0
        }

        # Agência ou conta, salvo números claramente fictícios (0000, 00000-0).
        function bancario(linha, re) {
            if (!match(linha, re)) return 0
            return !repetido(digitos(substr(linha, RSTART, RLENGTH)))
        }

        # Mostra só o fim do número, para localizar sem vazar.
        function mascarar(d) { return "…" substr(d, length(d) - 1) }

        # Procura `re` na linha e testa cada trecho isolado (sem dígitos,
        # ponto ou vírgula colados: assim partes de decimais longos não contam).
        function procurar(linha, re, tipo,    resto, inicio, antes, depois, d, desloc) {
            resto = linha
            desloc = 0
            while (match(resto, re)) {
                inicio = desloc + RSTART
                # substr(linha, 0, 1) devolve o 1º caractere no mawk: tratamos à parte.
                antes = (inicio > 1) ? substr(linha, inicio - 1, 1) : ""
                depois = substr(linha, inicio + RLENGTH, 1)
                d = digitos(substr(resto, RSTART, RLENGTH))
                if (antes !~ /[0-9.,]/ && depois !~ /[0-9]/ && !(depois ~ /[.,]/ && substr(linha, inicio + RLENGTH + 1, 1) ~ /[0-9]/)) {
                    if ((tipo == "CPF" && cpf_valido(d)) ||
                        (tipo == "CNPJ" && cnpj_valido(d)) ||
                        (tipo == "cartão" && luhn_valido(d))) {
                        printf "%s:%d: possível %s (%s)\n", arquivo, NR, tipo, mascarar(d)
                        return 1
                    }
                }
                desloc += RSTART
                resto = substr(resto, RSTART + 1)
            }
            return 0
        }

        BEGIN {
            n = "[0-9]"
            n3 = n n n
            n4 = n3 n
            cpf = n3 "[.]?" n3 "[.]?" n3 "-?" n n
            cnpj = n n "[.]?" n3 "[.]?" n3 "/?" n4 "-?" n n
            cartao_agrupado = n4 "[ -]" n4 "[ -]" n4 "[ -]" n "+"
            cartao_corrido = n4 n4 n4 n "+"
            conta = "(conta|c/c)( corrente)?( n(o|º|°)[.]?)?[ :]*" n "+-[0-9x]([^0-9]|$)"
            agencia = "(ag..?ncia|ag[.])( n(o|º|°)[.]?)?[ :]*" n4
        }

        /privacidade: permitir/ { next }

        {
            if (procurar($0, cpf, "CPF")) next
            if (procurar($0, cnpj, "CNPJ")) next
            if (procurar($0, cartao_agrupado, "cartão")) next
            if (procurar($0, cartao_corrido, "cartão")) next
            minusc = tolower($0)
            if (bancario(minusc, conta) || bancario(minusc, agencia))
                printf "%s:%d: possível número de agência ou conta bancária\n", arquivo, NR
        }
    ' "$caminho"); then
        echo "erro: não foi possível verificar $arquivo" >&2
        exit 2
    fi
    while IFS= read -r achado; do
        [[ -n "$achado" ]] && relatar "$achado"
    done <<<"$achados"
done

if ((problemas > 0)); then
    {
        echo
        echo "✗ $problemas possível(is) dado(s) real(is) encontrado(s) (acima)."
        echo "  O Lampard nunca versiona dados financeiros reais."
        echo "  Remova o arquivo do commit (git restore --staged <arquivo>) ou troque"
        echo "  o dado por um fictício. Se ele JÁ for fictício, acrescente o comentário"
        echo "  \"privacidade: permitir\" na mesma linha."
    } >&2
    exit 1
fi

echo "✓ Privacidade: nenhum dado sensível encontrado em ${#arquivos[@]} arquivo(s)."
