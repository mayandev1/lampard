//! Gerador de PDF mínimo, sem dependências externas.
//!
//! Relatórios precisam apenas de texto, linhas e retângulos. Em vez de uma
//! biblioteca grande, geramos o PDF diretamente: usamos as fontes padrão
//! Helvetica e Helvetica-Bold (presentes em todo leitor de PDF, sem embutir
//! arquivos de fonte) com a codificação WinAnsi, que cobre todos os
//! caracteres do português.
//!
//! Coordenadas em pontos (1/72 de polegada), origem no canto inferior
//! esquerdo, página A4 (595 × 842). Toda a aritmética é inteira.

use std::io::Write;

use crate::relatorios::{Alinhamento, Coluna, Conteudo, Relatorio, Secao};

const LARGURA: i32 = 595;
const ALTURA: i32 = 842;
const MARGEM: i32 = 48;
const LARGURA_UTIL: i32 = LARGURA - 2 * MARGEM;
const RODAPE: i32 = 40;

/// Gera o PDF do relatório.
pub fn gerar(relatorio: &Relatorio) -> Vec<u8> {
    let mut doc = Documento::novo();
    doc.cabecalho(relatorio);
    for secao in relatorio.secoes() {
        doc.secao(&secao);
    }
    doc.finalizar(&relatorio.titulo, relatorio.gerado_em)
}

struct Documento {
    paginas: Vec<Vec<u8>>,
    atual: Vec<u8>,
    y: i32,
}

#[derive(Clone, Copy)]
enum Fonte {
    Normal,
    Negrito,
}

impl Fonte {
    fn nome(self) -> &'static str {
        match self {
            Fonte::Normal => "F1",
            Fonte::Negrito => "F2",
        }
    }
}

impl Documento {
    fn novo() -> Self {
        Self {
            paginas: Vec::new(),
            atual: Vec::new(),
            y: ALTURA - MARGEM,
        }
    }

    fn nova_pagina(&mut self) {
        self.paginas.push(std::mem::take(&mut self.atual));
        self.y = ALTURA - MARGEM;
    }

    /// Quebra a página se não couber `altura` pontos acima do rodapé.
    fn garantir(&mut self, altura: i32) -> bool {
        if self.y - altura < MARGEM + RODAPE {
            self.nova_pagina();
            return true;
        }
        false
    }

    fn texto(&mut self, x: i32, y: i32, fonte: Fonte, tamanho: i32, cinza: bool, texto: &str) {
        let cor = if cinza { "0.45" } else { "0" };
        let _ = write!(
            self.atual,
            "BT /{} {tamanho} Tf {cor} g {x} {y} Td (",
            fonte.nome()
        );
        self.atual.extend(codificar(texto));
        self.atual.extend_from_slice(b") Tj ET\n");
    }

    /// Texto alinhado à direita, terminando em `x_final`.
    fn texto_direita(&mut self, x_final: i32, y: i32, fonte: Fonte, tamanho: i32, texto: &str) {
        let x = x_final - largura_texto(texto, fonte, tamanho);
        self.texto(x, y, fonte, tamanho, false, texto);
    }

    fn linha(&mut self, x1: i32, x2: i32, y: i32) {
        let _ = writeln!(self.atual, "0.5 w 0.8 G {x1} {y} m {x2} {y} l S");
    }

    fn faixa(&mut self, x: i32, y: i32, largura: i32, altura: i32) {
        let _ = writeln!(self.atual, "0.93 g {x} {y} {largura} {altura} re f 0 g");
    }

    fn cabecalho(&mut self, r: &Relatorio) {
        let titulo = cortar(&r.titulo, Fonte::Negrito, 16, LARGURA_UTIL);
        self.texto(MARGEM, self.y - 16, Fonte::Negrito, 16, false, &titulo);
        self.y -= 32;
        let subtitulo = format!(
            "Gerado em {} às {} · Período: {}",
            r.gerado_em.format("%d/%m/%Y"),
            r.gerado_em.format("%H:%M"),
            r.descricao_periodo()
        );
        self.texto(MARGEM, self.y, Fonte::Normal, 9, true, &subtitulo);
        self.y -= 10;
        self.linha(MARGEM, LARGURA - MARGEM, self.y);
        self.y -= 14;
    }

    fn secao(&mut self, secao: &Secao) {
        self.garantir(60);
        self.y -= 14;
        self.texto(MARGEM, self.y, Fonte::Negrito, 12, false, &secao.titulo);
        self.y -= 10;
        match &secao.conteudo {
            Conteudo::Pares(pares) => {
                self.pares(pares);
                self.y -= 8;
            }
            Conteudo::Tabela { colunas, linhas } => self.tabela(colunas, linhas),
        }
        self.y -= 6;
    }

    fn pares(&mut self, pares: &[(String, String)]) {
        const COLUNA_VALOR: i32 = MARGEM + 330;
        for (rotulo, valor) in pares {
            self.garantir(14);
            self.y -= 14;
            let rotulo = cortar(rotulo, Fonte::Normal, 10, 250);
            self.texto(MARGEM, self.y, Fonte::Normal, 10, false, &rotulo);
            self.texto_direita(COLUNA_VALOR, self.y, Fonte::Negrito, 10, valor);
        }
    }

    fn tabela(&mut self, colunas: &[Coluna], linhas: &[Vec<String>]) {
        const ALTURA_LINHA: i32 = 14;
        const RESPIRO: i32 = 4;
        let soma_pesos: i32 = colunas
            .iter()
            .map(|c| i32::from(c.peso))
            .sum::<i32>()
            .max(1);
        let mut x = MARGEM;
        let posicoes: Vec<(i32, i32)> = colunas
            .iter()
            .map(|c| {
                let largura = LARGURA_UTIL * i32::from(c.peso) / soma_pesos;
                let inicio = x;
                x += largura;
                (inicio, largura)
            })
            .collect();

        let desenhar_cabecalho = |doc: &mut Self| {
            doc.y -= ALTURA_LINHA + 2;
            doc.faixa(MARGEM, doc.y - 4, LARGURA_UTIL, ALTURA_LINHA + 2);
            for (coluna, &(inicio, largura)) in colunas.iter().zip(&posicoes) {
                doc.celula(
                    coluna,
                    inicio,
                    largura,
                    Fonte::Negrito,
                    coluna.nome,
                    RESPIRO,
                );
            }
        };

        self.garantir(ALTURA_LINHA * 3);
        desenhar_cabecalho(self);
        if linhas.is_empty() {
            self.y -= ALTURA_LINHA;
            self.texto(
                MARGEM + RESPIRO,
                self.y,
                Fonte::Normal,
                9,
                true,
                "Nenhum registro.",
            );
        }
        for linha in linhas {
            if self.garantir(ALTURA_LINHA) {
                desenhar_cabecalho(self);
            }
            self.y -= ALTURA_LINHA;
            for ((coluna, &(inicio, largura)), valor) in colunas.iter().zip(&posicoes).zip(linha) {
                self.celula(coluna, inicio, largura, Fonte::Normal, valor, RESPIRO);
            }
            self.linha(MARGEM, LARGURA - MARGEM, self.y - 4);
        }
    }

    fn celula(
        &mut self,
        coluna: &Coluna,
        inicio: i32,
        largura: i32,
        fonte: Fonte,
        valor: &str,
        respiro: i32,
    ) {
        let cabe = largura - 2 * respiro;
        let valor = cortar(valor, fonte, 9, cabe);
        match coluna.alinhamento {
            Alinhamento::Esquerda => self.texto(inicio + respiro, self.y, fonte, 9, false, &valor),
            Alinhamento::Direita => {
                self.texto_direita(inicio + largura - respiro, self.y, fonte, 9, &valor)
            }
        }
    }

    /// Fecha a última página, acrescenta rodapés e monta o arquivo.
    fn finalizar(mut self, titulo: &str, gerado_em: chrono::NaiveDateTime) -> Vec<u8> {
        self.paginas.push(std::mem::take(&mut self.atual));
        let total = self.paginas.len();
        for (i, pagina) in self.paginas.iter_mut().enumerate() {
            let mut rodape = Documento::novo();
            rodape.linha(MARGEM, LARGURA - MARGEM, MARGEM - 8);
            rodape.texto(
                MARGEM,
                MARGEM - 22,
                Fonte::Normal,
                8,
                true,
                "Documento confidencial — gerado localmente pelo Lampard",
            );
            let numero = format!("Página {} de {total}", i + 1);
            let x = LARGURA - MARGEM - largura_texto(&numero, Fonte::Normal, 8);
            rodape.texto(x, MARGEM - 22, Fonte::Normal, 8, true, &numero);
            pagina.extend(rodape.atual);
        }
        montar_arquivo(&self.paginas, titulo, gerado_em)
    }
}

/// Monta a estrutura do PDF: objetos, tabela de referências (xref) e trailer.
fn montar_arquivo(paginas: &[Vec<u8>], titulo: &str, gerado_em: chrono::NaiveDateTime) -> Vec<u8> {
    let mut objetos: Vec<Vec<u8>> = Vec::new();
    let kids: Vec<String> = (0..paginas.len())
        .map(|i| format!("{} 0 R", 6 + 2 * i))
        .collect();

    objetos.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objetos.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            paginas.len()
        )
        .into_bytes(),
    );
    objetos.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    objetos.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    // Metadados usam outra codificação que o conteúdo; UTF-16BE (com BOM)
    // representa qualquer caractere corretamente.
    let titulo_utf16: String = std::iter::once(0xFEFF_u16)
        .chain(titulo.encode_utf16())
        .map(|u| format!("{u:04X}"))
        .collect();
    let info = format!(
        "<< /Title <{titulo_utf16}> /Producer (Lampard {}) /CreationDate (D:{}) >>",
        crate::versao(),
        gerado_em.format("%Y%m%d%H%M%S")
    )
    .into_bytes();
    objetos.push(info);

    for (i, conteudo) in paginas.iter().enumerate() {
        objetos.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {LARGURA} {ALTURA}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                7 + 2 * i
            )
            .into_bytes(),
        );
        let mut fluxo = format!("<< /Length {} >>\nstream\n", conteudo.len()).into_bytes();
        fluxo.extend(conteudo);
        fluxo.extend_from_slice(b"\nendstream");
        objetos.push(fluxo);
    }

    let mut saida: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut deslocamentos = Vec::with_capacity(objetos.len());
    for (i, objeto) in objetos.iter().enumerate() {
        deslocamentos.push(saida.len());
        saida.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        saida.extend(objeto);
        saida.extend_from_slice(b"\nendobj\n");
    }
    let inicio_xref = saida.len();
    saida.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).into_bytes());
    for d in deslocamentos {
        saida.extend(format!("{d:010} 00000 n \n").into_bytes());
    }
    saida.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{inicio_xref}\n%%EOF\n",
            objetos.len() + 1
        )
        .into_bytes(),
    );
    saida
}

/// Converte para WinAnsi e escapa os caracteres especiais de strings PDF.
fn codificar(texto: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(texto.len());
    for c in texto.chars() {
        let b = win_ansi(c);
        if matches!(b, b'(' | b')' | b'\\') {
            bytes.push(b'\\');
        }
        bytes.push(b);
    }
    bytes
}

fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' | '\u{A0}'..='\u{FF}' => c as u8,
        '€' => 0x80,
        '‚' => 0x82,
        '„' => 0x84,
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '™' => 0x99,
        c if c.is_whitespace() => b' ',
        _ => b'?',
    }
}

/// Larguras (em milésimos do tamanho da fonte) dos caracteres 32 a 126,
/// conforme as métricas padrão (AFM) da Helvetica.
const LARGURAS_NORMAL: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
    278, // espaço a /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0 a 9
    278, 278, 584, 584, 584, 556, 1015, // : a @
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667,
    611, 722, 667, 944, 667, 667, 611, // A a Z
    278, 278, 278, 469, 556, 333, // [ a `
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500,
    278, 556, 500, 722, 500, 500, 500, // a a z
    334, 260, 334, 584, // { a ~
];

const LARGURAS_NEGRITO: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278,
    278, // espaço a /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0 a 9
    333, 333, 584, 584, 584, 611, 975, // : a @
    722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667,
    611, 722, 667, 944, 667, 667, 611, // A a Z
    333, 278, 333, 584, 556, 333, // [ a `
    556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556,
    333, 611, 556, 778, 556, 556, 500, // a a z
    389, 280, 389, 584, // { a ~
];

fn largura_caractere(c: char, fonte: Fonte) -> i32 {
    let tabela = match fonte {
        Fonte::Normal => &LARGURAS_NORMAL,
        Fonte::Negrito => &LARGURAS_NEGRITO,
    };
    let base = match c {
        ' '..='~' => c,
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' => 'O',
        'Ù'..='Ü' => 'U',
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'l', // 278 na Helvetica, como o "l"
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        '…' | '—' | '€' => return 1000,
        _ => '0',
    };
    i32::from(tabela[(base as usize) - 32])
}

/// Largura do texto em pontos.
fn largura_texto(texto: &str, fonte: Fonte, tamanho: i32) -> i32 {
    texto
        .chars()
        .map(|c| largura_caractere(c, fonte))
        .sum::<i32>()
        * tamanho
        / 1000
}

/// Corta o texto com reticências para caber em `largura` pontos.
fn cortar(texto: &str, fonte: Fonte, tamanho: i32, largura: i32) -> String {
    if largura_texto(texto, fonte, tamanho) <= largura {
        return texto.to_string();
    }
    let limite = largura * 1000 - largura_caractere('…', fonte) * tamanho;
    let mut usado = 0;
    let mut cortado: String = texto
        .chars()
        .take_while(|&c| {
            usado += largura_caractere(c, fonte) * tamanho;
            usado <= limite
        })
        .collect();
    cortado.truncate(cortado.trim_end().len());
    cortado.push('…');
    cortado
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn codifica_acentos_e_escapa_parenteses() {
        assert_eq!(codificar("Pão (R$ 1,00)"), b"P\xe3o \\(R$ 1,00\\)".to_vec());
        assert_eq!(codificar("— ✓"), b"\x97 ?".to_vec());
    }

    #[test]
    fn mede_e_corta_texto() {
        // "0" tem 556/1000 do tamanho; 10 zeros em corpo 10 = 55 pt.
        assert_eq!(largura_texto("0000000000", Fonte::Normal, 10), 55);
        let cortado = cortar("Descrição muito longa de uma compra", Fonte::Normal, 9, 60);
        assert!(cortado.ends_with('…'));
        assert!(largura_texto(&cortado, Fonte::Normal, 9) <= 60);
        assert_eq!(cortar("Curto", Fonte::Normal, 9, 60), "Curto");
    }

    #[test]
    fn tabela_de_larguras_tem_um_valor_por_caractere() {
        assert_eq!(LARGURAS_NORMAL.len(), ('~' as usize) - (' ' as usize) + 1);
        assert_eq!(largura_caractere('A', Fonte::Normal), 667);
        assert_eq!(largura_caractere('z', Fonte::Negrito), 500);
        assert_eq!(largura_caractere('~', Fonte::Normal), 584);
    }
}
