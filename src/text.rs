// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Rasterização de texto com a mesma fonte do egui.
//!
//! O preview e o PNG exportado usam o mesmo bitmap, então o que se vê na tela
//! é exatamente o que sai no arquivo.

use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont, point};
use std::sync::OnceLock;

/// Texto já rasterizado, com cores pré-multiplicadas.
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    pub premul: Vec<u8>,
    /// Posição do canto superior esquerdo do bitmap em relação à âncora.
    pub ox: i32,
    pub oy: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    /// A âncora é o canto superior esquerdo da linha de texto.
    TopLeft,
    /// A âncora é o centro dos glifos (usado nos marcadores numerados).
    Center,
}

/// Tamanho da fonte (em pixels da imagem) para uma dada espessura.
pub fn size_for(width: f32) -> f32 {
    width * 4.0 + 8.0
}

fn font() -> Option<&'static FontArc> {
    static FONT: OnceLock<Option<FontArc>> = OnceLock::new();
    FONT.get_or_init(|| FontArc::try_from_slice(crate::theme::INTER_SEMIBOLD).ok())
        .as_ref()
}

fn layout(font: &FontArc, text: &str, px: f32) -> Vec<(GlyphId, f32)> {
    let sf = font.as_scaled(PxScale::from(px));
    let mut x = 0.0;
    let mut prev: Option<GlyphId> = None;
    let mut out = vec![];
    for c in text.chars() {
        let id = sf.glyph_id(c);
        if let Some(p) = prev {
            x += sf.kern(p, id);
        }
        out.push((id, x));
        x += sf.h_advance(id);
        prev = Some(id);
    }
    out
}

/// Largura do texto em pixels.
pub fn measure(text: &str, px: f32) -> f32 {
    let Some(font) = font() else { return 0.0 };
    let sf = font.as_scaled(PxScale::from(px));
    let g = layout(font, text, px);
    g.last().map_or(0.0, |(id, x)| x + sf.h_advance(*id))
}

pub fn render(text: &str, px: f32, color: [u8; 4], anchor: Anchor) -> Option<Bitmap> {
    let font = font()?;
    let scale = PxScale::from(px);
    let glyphs = layout(font, text, px);
    let bold = 0.0;

    let outlines = |dx: f32, sx: f32, sy: f32| {
        glyphs
            .iter()
            .filter_map(|(id, gx)| {
                font.outline_glyph(id.with_scale_and_position(scale, point(gx + dx + sx, sy)))
            })
            .collect::<Vec<_>>()
    };

    let probe = outlines(0.0, 0.0, 0.0);
    if probe.is_empty() {
        return None;
    }
    let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for og in &probe {
        let b = og.px_bounds();
        minx = minx.min(b.min.x);
        miny = miny.min(b.min.y);
        maxx = maxx.max(b.max.x);
        maxy = maxy.max(b.max.y);
    }
    let (sx, sy) = match anchor {
        Anchor::TopLeft => (0.0, font.as_scaled(scale).ascent()),
        Anchor::Center => (-(minx + maxx) / 2.0, -(miny + maxy) / 2.0),
    };

    let pad = 2;
    let x0 = (minx + sx).floor() as i32 - pad;
    let y0 = (miny + sy).floor() as i32 - pad;
    let x1 = (maxx + sx + bold).ceil() as i32 + pad;
    let y1 = (maxy + sy).ceil() as i32 + pad;
    let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);

    let mut alpha = vec![0f32; (w * h) as usize];
    for dx in [0.0, bold] {
        for og in outlines(dx, sx, sy) {
            let b = og.px_bounds();
            let (bx, by) = (b.min.x as i32, b.min.y as i32);
            og.draw(|x, y, cov| {
                let (gx, gy) = (bx + x as i32 - x0, by + y as i32 - y0);
                if gx >= 0 && gy >= 0 && (gx as u32) < w && (gy as u32) < h {
                    let i = (gy as u32 * w + gx as u32) as usize;
                    alpha[i] = alpha[i].max(cov);
                }
            });
        }
    }

    let mut premul = Vec::with_capacity(alpha.len() * 4);
    for a in alpha {
        let a = a * color[3] as f32 / 255.0;
        for c in &color[..3] {
            premul.push((*c as f32 * a).round() as u8);
        }
        premul.push((a * 255.0).round() as u8);
    }
    Some(Bitmap {
        w,
        h,
        premul,
        ox: x0,
        oy: y0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_visible_pixels() {
        let b = render("Olá", 24.0, [255, 0, 0, 255], Anchor::TopLeft).expect("fonte disponível");
        assert!(b.w > 10 && b.h > 10);
        assert!(
            b.premul.chunks(4).any(|p| p[3] > 200),
            "deveria ter pixels opacos"
        );
    }

    #[test]
    fn spaces_only_renders_nothing() {
        assert!(render("   ", 24.0, [0, 0, 0, 255], Anchor::TopLeft).is_none());
    }

    #[test]
    fn center_anchor_is_centered() {
        let b = render("8", 30.0, [0, 0, 0, 255], Anchor::Center).unwrap();
        let (l, r) = (-b.ox, b.ox + b.w as i32);
        let (t, bt) = (-b.oy, b.oy + b.h as i32);
        assert!((l - r).abs() <= 2, "horizontal: {l} vs {r}");
        assert!((t - bt).abs() <= 2, "vertical: {t} vs {bt}");
    }

    #[test]
    fn wider_text_measures_wider() {
        assert!(measure("WWWW", 20.0) > measure("W", 20.0) * 3.0);
        assert_eq!(measure("", 20.0), 0.0);
    }

    #[test]
    fn size_grows_with_width() {
        assert!(size_for(10.0) > size_for(2.0));
    }
}
