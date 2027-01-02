// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Lê o texto de uma imagem com o Tesseract, se ele estiver instalado. É um programa à parte
//! (opcional), chamado só quando preciso; a imagem vai pela entrada padrão, sem arquivo temporário.

use crate::i18n::t;
use crate::sensitive::Word;
use image::{GrayImage, RgbaImage, imageops};
use std::io::Write;
use std::process::{Command, Stdio};

/// O texto de tela é pequeno para o Tesseract, treinado com páginas digitalizadas.
const UPSCALE: u32 = 2;
/// Vão, em % da altura da linha, abaixo do qual dois pedaços são a mesma palavra.
const GLUE_GAP: u32 = 25;
/// Maior vão, em alturas de letra, entre trechos da mesma linha.
const MAX_GAP: u32 = 3;

/// Linhas de palavras, com posições em pixels de `img`.
pub fn read(img: &RgbaImage) -> Result<Vec<Vec<Word>>, String> {
    let lang = language()?;
    let gray: GrayImage = imageops::grayscale(img);
    let big = imageops::resize(
        &gray,
        gray.width() * UPSCALE,
        gray.height() * UPSCALE,
        imageops::FilterType::CatmullRom,
    );
    let mut png = std::io::Cursor::new(Vec::new());
    big.write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    crate::mark("imagem preparada para leitura");

    let mut child = Command::new("tesseract")
        // 11: texto esparso, sem supor o leiaute de uma página.
        .args(["stdin", "stdout", "-l", &lang, "--psm", "11", "tsv"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().ok_or("sem entrada padrão")?;
    // Noutra linha de execução: se os dois lados enchessem o pipe, ninguém andaria.
    let feed = std::thread::spawn(move || stdin.write_all(png.get_ref()));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let fed = feed.join().is_ok_and(|r| r.is_ok());
    if !out.status.success() || !fed {
        return Err(t("o Tesseract não conseguiu ler a imagem").to_string());
    }
    crate::mark("texto lido");
    Ok(join_rows(parse_tsv(
        &String::from_utf8_lossy(&out.stdout),
        UPSCALE,
    )))
}

/// Idioma da leitura. O inglês vem primeiro mesmo em telas em português: nas medições acertou
/// mais e-mails e tokens (o modelo português troca o @ por letras) e foi mais rápido.
fn language() -> Result<String, String> {
    let out = Command::new("tesseract")
        .arg("--list-langs")
        .output()
        .map_err(|_| {
            t("leitor de texto não encontrado: instale o pacote tesseract-ocr").to_string()
        })?;
    let list = String::from_utf8_lossy(&out.stdout).into_owned();
    pick_language(&list)
        .map(str::to_string)
        .ok_or_else(|| t("o Tesseract está sem idiomas: instale tesseract-ocr-eng").to_string())
}

fn pick_language(list: &str) -> Option<&'static str> {
    ["eng", "por", "spa"]
        .into_iter()
        .find(|l| list.lines().any(|x| x.trim() == *l))
}

/// Saída TSV: nível, página, bloco, parágrafo, linha, palavra, x, y, w, h, confiança, texto.
fn parse_tsv(tsv: &str, scale: u32) -> Vec<Vec<Word>> {
    let mut out: Vec<Vec<Word>> = vec![];
    let mut last = None;
    for row in tsv.lines() {
        let f: Vec<&str> = row.splitn(12, '\t').collect();
        if f.len() < 12 || f[0] != "5" || f[11].trim().is_empty() {
            continue;
        }
        let num = |i: usize| f[i].parse::<u32>().ok();
        let (Some(x), Some(y), Some(w), Some(h)) = (num(6), num(7), num(8), num(9)) else {
            continue;
        };
        // A confiança (f[10]) é ignorada: tokens e senhas não são palavras e saem com nota baixa.
        let line = Some((f[1], f[2], f[3], f[4]));
        if line != last {
            out.push(vec![]);
            last = line;
        }
        if let Some(l) = out.last_mut() {
            l.push(Word {
                text: f[11].trim().to_string(),
                rect: [
                    x / scale,
                    y / scale,
                    (x + w).div_ceil(scale),
                    (y + h).div_ceil(scale),
                ],
            });
        }
    }
    out
}

/// Une pedaços da mesma palavra: dentro de um token ou e-mail a leitura inventa espaços, mas o
/// vão ali é bem menor que o de um espaço de verdade.
fn glue(line: Vec<Word>) -> Vec<Word> {
    let height = line
        .iter()
        .map(|w| w.rect[3].saturating_sub(w.rect[1]))
        .max()
        .unwrap_or(0);
    let mut out: Vec<Word> = vec![];
    for w in line {
        match out.last_mut() {
            Some(p) if w.rect[0].saturating_sub(p.rect[2]) * 100 < height * GLUE_GAP => {
                p.text.push_str(&w.text);
                p.rect = [
                    p.rect[0].min(w.rect[0]),
                    p.rect[1].min(w.rect[1]),
                    p.rect[2].max(w.rect[2]),
                    p.rect[3].max(w.rect[3]),
                ];
            }
            _ => out.push(w),
        }
    }
    out
}

/// Junta trechos lado a lado na mesma altura. O Tesseract separa "Senha:" do valor quando há um
/// espaço maior entre eles; colunas de tabela, mais distantes, continuam separadas.
fn join_rows(mut parts: Vec<Vec<Word>>) -> Vec<Vec<Word>> {
    parts.retain(|p| !p.is_empty());
    parts.sort_by_key(|p| p[0].rect[0]);
    let mut rows: Vec<Vec<Word>> = vec![];
    for part in parts.into_iter().map(glue) {
        let [l, t, _, b] = part[0].rect;
        let h = b.saturating_sub(t);
        let row = rows.iter_mut().find(|r| {
            let [_, rt, rr, rb] = r[r.len() - 1].rect;
            let overlap = b.min(rb).saturating_sub(t.max(rt));
            let low = h.min(rb.saturating_sub(rt));
            overlap * 2 > low && l + low > rr && l <= rr + MAX_GAP * h.max(rb.saturating_sub(rt))
        });
        match row {
            Some(r) => r.extend(part),
            None => rows.push(part),
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const TSV: &str = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext
4\t1\t1\t1\t1\t0\t10\t10\t300\t21\t-1\t
5\t1\t1\t1\t1\t1\t10\t10\t81\t21\t96.1\tCPF:
5\t1\t1\t1\t1\t2\t101\t10\t200\t21\t91.0\t529.982.247-25
5\t1\t2\t1\t1\t1\t10\t90\t50\t20\t88.0\toi
";

    #[test]
    fn tsv_becomes_lines_in_image_pixels() {
        let l = parse_tsv(TSV, 2);
        assert_eq!(l.len(), 2, "uma linha por bloco");
        assert_eq!(l[0].len(), 2, "o ruído de baixa confiança sai");
        assert_eq!(l[0][0].rect, [5, 5, 46, 16], "arredonda para fora");
        let found = crate::sensitive::find(&l);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rect, [50, 5, 151, 16]);
    }

    #[test]
    fn nearby_parts_of_a_row_are_joined_but_not_columns() {
        let w = |text: &str, x: u32, y: u32| Word {
            text: text.into(),
            rect: [x, y, x + 40, y + 10],
        };
        let rows = join_rows(vec![
            vec![w("x9kk!Lm2", 60, 11)],
            vec![w("Senha:", 0, 10)],
            vec![w("coluna", 300, 10)],
            vec![w("abaixo", 0, 30)],
        ]);
        let text: Vec<String> = rows
            .iter()
            .map(|r| {
                r.iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        assert_eq!(text, ["Senha: x9kk!Lm2", "abaixo", "coluna"]);
    }

    #[test]
    fn english_is_preferred() {
        let list = "List of available languages (3):\neng\nosd\npor\n";
        assert_eq!(pick_language(list), Some("eng"));
        assert_eq!(pick_language("osd\npor\n"), Some("por"));
        assert_eq!(pick_language("osd\n"), None);
    }
}
