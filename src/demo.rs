// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Modo de demonstração (`RECORTE_DEMO=1`): imagem sintética em vez da captura real.
//! Serve para testar e fotografar a interface sem expor nada da área de trabalho.

use image::{Rgba, RgbaImage};

fn fill(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, c: [u8; 3]) {
    let (iw, ih) = img.dimensions();
    for yy in (y.max(0.0) as u32)..((y + h) as u32).min(ih) {
        for xx in (x.max(0.0) as u32)..((x + w) as u32).min(iw) {
            img.put_pixel(xx, yy, Rgba([c[0], c[1], c[2], 255]));
        }
    }
}

pub fn image(w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::from_fn(w, h, |x, y| {
        let t = (x + y) as f32 / (w + h) as f32;
        Rgba([
            (18.0 + 20.0 * t) as u8,
            (22.0 + 14.0 * t) as u8,
            (40.0 + 30.0 * t) as u8,
            255,
        ])
    });
    let (w, h) = (w as f32, h as f32);
    // "janela" clara com cartões e gráfico de barras
    fill(
        &mut img,
        w * 0.08,
        h * 0.10,
        w * 0.80,
        h * 0.78,
        [244, 245, 249],
    );
    fill(
        &mut img,
        w * 0.08,
        h * 0.10,
        w * 0.80,
        h * 0.05,
        [214, 217, 226],
    );
    for (i, label) in [0.0f32, 1.0, 2.0].iter().enumerate() {
        let x = w * (0.13 + label * 0.25);
        fill(&mut img, x, h * 0.20, w * 0.22, h * 0.16, [255, 255, 255]);
        fill(
            &mut img,
            x + w * 0.015,
            h * 0.23,
            w * 0.07,
            h * 0.012,
            [160, 165, 180],
        );
        fill(
            &mut img,
            x + w * 0.015,
            h * 0.27,
            w * 0.13 + i as f32 * w * 0.01,
            h * 0.04,
            [40, 42, 52],
        );
    }
    let bars = [0.3, 0.45, 0.8, 0.5, 0.6, 0.35, 0.55, 0.65, 0.4];
    for (i, b) in bars.iter().enumerate() {
        let bh = h * 0.28 * b;
        let c = if i == 2 {
            [74, 122, 196]
        } else {
            [200, 210, 228]
        };
        fill(
            &mut img,
            w * (0.14 + i as f32 * 0.075),
            h * 0.82 - bh,
            w * 0.05,
            bh,
            c,
        );
    }
    for k in 0..3 {
        fill(
            &mut img,
            w * 0.13,
            h * 0.42 + k as f32 * h * 0.03,
            w * (0.30 - k as f32 * 0.05),
            h * 0.012,
            [175, 180, 195],
        );
    }
    img
}
