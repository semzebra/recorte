// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! `recorte --scan IMAGEM` (experimental): procura dados sensíveis num arquivo de imagem e diz o
//! que achou, sem repetir os valores. Com `-o`, grava uma cópia com tarjas. Serve para medir a
//! detecção em capturas reais antes de levá-la ao editor.

use crate::annot::{self, Annot, Dash};
use crate::app::detect::bar_shape;
use crate::cli::OutputTarget;
use crate::i18n::{t, tf};
use crate::sensitive::{self, Finding};
use crate::{config, files, ocr};
use image::RgbaImage;
use std::path::Path;

pub fn run(path: &Path, output: Option<&OutputTarget>) -> Result<(), String> {
    let img = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8();
    let found = sensitive::find(&ocr::read(&img)?);
    // No stderr: com --stdout, a saída padrão leva a imagem.
    for f in &found {
        let [l, tp, r, b] = f.rect;
        eprintln!("{} ({l}, {tp}) {}x{}", t(f.kind.name()), r - l, b - tp);
    }
    let count = found.len().to_string();
    eprintln!(
        "{}",
        tf(
            "Achados: {n}. Confira a imagem: a leitura pode deixar passar dados.",
            &[("n", &count)]
        )
    );
    match output {
        None => Ok(()),
        Some(OutputTarget::Stdout) => crate::write_png_stdout(&cover(&img, &found)?),
        Some(OutputTarget::File(out)) => {
            let same = |a: &Path| a.canonicalize().ok();
            if same(out).is_some() && same(out) == same(path) {
                return Err(t("o arquivo de saída é a própria imagem de entrada").to_string());
            }
            files::save_to(&cover(&img, &found)?, out, 100, config::Format::Png).map(|_| ())
        }
    }
}

/// Cópia da imagem com uma tarja sobre cada achado.
fn cover(img: &RgbaImage, found: &[Finding]) -> Result<RgbaImage, String> {
    let (w, h) = img.dimensions();
    let bars: Vec<Annot> = found
        .iter()
        .map(|f| Annot {
            shape: bar_shape(f),
            color: [0, 0, 0, 255],
            width: 1.0,
            dash: Dash::Solid,
            shadow: false,
            filled: true,
        })
        .collect();
    annot::render(img, [0, 0, w, h], &bars).ok_or_else(|| "imagem inválida".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annot::Shape;
    use crate::sensitive::Kind;
    use image::Rgba;

    #[test]
    fn bars_cover_the_findings_even_at_the_edge() {
        let img = RgbaImage::from_pixel(50, 30, Rgba([255; 4]));
        let f = Finding {
            kind: Kind::Cpf,
            rect: [0, 0, 20, 10],
        };
        let out = cover(&img, &[f]).unwrap();
        for (x, y, p) in out.enumerate_pixels() {
            let inside = x < 23 && y < 13;
            assert_eq!(p.0 == [0, 0, 0, 255], inside, "({x}, {y})");
        }
    }

    /// Mede a leitura de ponta a ponta com texto desenhado (precisa do Tesseract):
    /// `cargo test --release measure_detection -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn measure_detection() {
        use crate::text::{self, Anchor};
        let samples = [
            ("CPF 529.982.247-25", Kind::Cpf),
            ("CNPJ 11.222.333/0001-81", Kind::Cnpj),
            ("ana.souza@exemplo.com.br", Kind::Email),
            ("Cartão 4111 1111 1111 1111", Kind::Card),
            ("Tel (11) 98765-4321", Kind::Phone),
            ("Servidor 192.168.0.12", Kind::Ip),
            ("ghp_aB3dE6gH9jK2mN5pQ8sT1vW4xY7z", Kind::Token),
            ("Senha: x9kk!Lm2", Kind::Password),
        ];
        let themes = [
            ("claro", [250u8, 250, 250], [30u8, 30, 34]),
            ("escuro", [24, 24, 28], [225, 225, 230]),
        ];
        for (theme, bg, fg) in themes {
            for px in [11.0f32, 13.0, 16.0, 20.0] {
                let mut img = RgbaImage::from_pixel(
                    900,
                    60 * samples.len() as u32,
                    Rgba([bg[0], bg[1], bg[2], 255]),
                );
                for (i, (s, _)) in samples.iter().enumerate() {
                    let c = [fg[0], fg[1], fg[2], 255];
                    let label = Annot {
                        shape: Shape::Text {
                            pos: [30.0, 20.0 + 60.0 * i as f32],
                            text: s.to_string(),
                        },
                        color: c,
                        width: (px - 8.0) / 4.0,
                        dash: Dash::Solid,
                        shadow: false,
                        filled: false,
                    };
                    assert!(text::render(s, px, c, Anchor::TopLeft).is_some());
                    let (w, h) = img.dimensions();
                    img = annot::render(&img, [0, 0, w, h], &[label]).unwrap();
                }
                let start = std::time::Instant::now();
                let found = sensitive::find(&ocr::read(&img).unwrap());
                let missed: Vec<&str> = samples
                    .iter()
                    .enumerate()
                    .filter(|(i, (_, k))| {
                        let (top, bottom) = (60 * *i as u32, 60 * (*i as u32 + 1));
                        !found
                            .iter()
                            .any(|f| f.kind == *k && f.rect[1] >= top && f.rect[3] <= bottom)
                    })
                    .map(|(_, (s, _))| *s)
                    .collect();
                println!(
                    "{theme} {px} px: {}/{} em {} ms; faltou {missed:?}",
                    samples.len() - missed.len(),
                    samples.len(),
                    start.elapsed().as_millis()
                );
            }
        }
    }
}
