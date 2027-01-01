// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

use crate::text::{self, Anchor};
use image::RgbaImage;
use tiny_skia as sk;

pub type P = [f32; 2];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tool {
    Select,
    Pen,
    Line,
    Arrow,
    Rect,
    Ellipse,
    Highlight,
    Redact,
    Text,
    Number,
}

#[derive(Clone, Debug)]
pub enum Shape {
    Pen(Vec<P>),
    Line(P, P),
    Arrow(P, P),
    Rect(P, P),
    Ellipse(P, P),
    Highlight(P, P),
    /// Área oculta: tarja opaca (`filled`) ou pixelada, que é só efeito visual.
    Redact(P, P),
    /// Texto com o canto superior esquerdo em `pos`.
    Text {
        pos: P,
        text: String,
    },
    /// Marcador numerado centrado em `pos`.
    Number {
        pos: P,
        n: u32,
    },
}

/// Alça de redimensionar de uma anotação: onde está, o ponto que fica parado e, em linhas e
/// setas, se é a primeira ponta.
#[derive(Clone, Copy, Debug)]
pub struct AnnotHandle {
    pub pos: P,
    pub anchor: P,
    pub first: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

#[derive(Clone, Debug)]
pub struct Annot {
    pub shape: Shape,
    pub color: [u8; 4],
    pub width: f32,
    pub dash: Dash,
    pub shadow: bool,
    /// Texto: etiqueta colorida atrás. Formas: preenchidas. Ocultar: tarja em vez de pixelar.
    pub filled: bool,
}

impl Annot {
    #[cfg(test)]
    pub fn new(shape: Shape, color: [u8; 4], width: f32) -> Self {
        Self {
            shape,
            color,
            width,
            dash: Dash::Solid,
            shadow: false,
            filled: false,
        }
    }
}

/// (traço, vão) do tracejado, ou None se a linha é contínua.
pub fn dash_pattern(dash: Dash, w: f32) -> Option<(f32, f32)> {
    match dash {
        Dash::Solid => None,
        Dash::Dashed => Some((w * 3.0 + 4.0, w * 2.0 + 3.0)),
        Dash::Dotted => Some((w * 0.9 + 1.0, w * 1.8 + 2.0)),
    }
}

/// Camadas de sombra (de baixo para cima), já como anotações prontas para desenhar.
pub fn shadow_layers(a: &Annot) -> Vec<Annot> {
    let off = [1.5, 2.5];
    let layers: &[(f32, u8)] = match a.shape {
        Shape::Rect(..) | Shape::Ellipse(..) if a.filled => &[(0.0, 90)],
        Shape::Pen(_) | Shape::Line(..) | Shape::Rect(..) | Shape::Ellipse(..) => {
            &[(6.0, 16), (3.0, 22), (0.0, 34)]
        }
        // A cabeça da seta cresce com a espessura: várias camadas formariam degraus.
        Shape::Arrow(..) => &[(0.0, 70)],
        Shape::Text { .. } | Shape::Number { .. } => &[(0.0, 90)],
        Shape::Highlight(..) | Shape::Redact(..) => &[],
    };
    layers
        .iter()
        .map(|(extra, alpha)| {
            let mut s = a.clone();
            s.shadow = false;
            s.color = [0, 0, 0, *alpha];
            s.width += extra;
            s.translate(off);
            s
        })
        .collect()
}

/// Caixa do texto (com o respiro da etiqueta, se houver): [esquerda, topo, direita, base].
pub fn text_box(a: &Annot) -> Option<[f32; 4]> {
    let Shape::Text { pos, text: s } = &a.shape else {
        return None;
    };
    let px = text::size_for(a.width);
    let w = text::measure(s, px);
    let (px_pad, py_pad) = if a.filled {
        (px * 0.45, px * 0.25)
    } else {
        (0.0, 0.0)
    };
    Some([
        pos[0] - px_pad,
        pos[1] - py_pad,
        pos[0] + w + px_pad,
        pos[1] + px + py_pad,
    ])
}

pub const HIGHLIGHT_ALPHA: u8 = 110;
const PIXEL_BLOCK: u32 = 14;

pub fn norm(a: P, b: P) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[0].max(b[0]),
        a[1].max(b[1]),
    ]
}

/// Ponta da seta: devolve (ponto onde a haste termina, triângulo [ponta, canto1, canto2]).
pub fn arrow_head(a: P, b: P, w: f32) -> Option<(P, [P; 3])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if len < 2.0 {
        return None;
    }
    let u = [d[0] / len, d[1] / len];
    let n = [-u[1], u[0]];
    let hl = (w * 4.0 + 12.0).min(len);
    let hw = hl * 0.5;
    let base = [b[0] - u[0] * hl, b[1] - u[1] * hl];
    Some((
        base,
        [
            b,
            [base[0] + n[0] * hw, base[1] + n[1] * hw],
            [base[0] - n[0] * hw, base[1] - n[1] * hw],
        ],
    ))
}

fn seg_dist(p: P, a: P, b: P) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let l2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if l2 < 1e-6 {
        0.0
    } else {
        (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / l2).clamp(0.0, 1.0)
    };
    (p[0] - (a[0] + ab[0] * t)).hypot(p[1] - (a[1] + ab[1] * t))
}

fn shift(p: &mut P, d: [f32; 2]) {
    p[0] += d[0];
    p[1] += d[1];
}

fn inside(r: [f32; 4], p: P, tol: f32) -> bool {
    p[0] >= r[0] - tol && p[0] <= r[2] + tol && p[1] >= r[1] - tol && p[1] <= r[3] + tol
}

impl Annot {
    pub fn translate(&mut self, d: [f32; 2]) {
        match &mut self.shape {
            Shape::Pen(v) => v.iter_mut().for_each(|p| shift(p, d)),
            Shape::Line(a, b)
            | Shape::Arrow(a, b)
            | Shape::Rect(a, b)
            | Shape::Ellipse(a, b)
            | Shape::Highlight(a, b)
            | Shape::Redact(a, b) => {
                shift(a, d);
                shift(b, d);
            }
            Shape::Text { pos, .. } | Shape::Number { pos, .. } => shift(pos, d),
        }
    }

    /// Ferramenta que cria este tipo de anotação (para mostrar suas opções ao editá-la).
    pub fn tool(&self) -> Tool {
        match self.shape {
            Shape::Pen(_) => Tool::Pen,
            Shape::Line(..) => Tool::Line,
            Shape::Arrow(..) => Tool::Arrow,
            Shape::Rect(..) => Tool::Rect,
            Shape::Ellipse(..) => Tool::Ellipse,
            Shape::Highlight(..) => Tool::Highlight,
            Shape::Redact(..) => Tool::Redact,
            Shape::Text { .. } => Tool::Text,
            Shape::Number { .. } => Tool::Number,
        }
    }

    /// Alças para redimensionar: pontas de linha e seta, cantos das demais formas
    /// (texto e número não têm alças: o tamanho vem da espessura).
    pub fn handles(&self) -> Vec<AnnotHandle> {
        let corners = |r: [f32; 4]| {
            let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
            (0..4)
                .map(|i| AnnotHandle {
                    pos: c[i],
                    anchor: c[(i + 2) % 4],
                    first: false,
                })
                .collect::<Vec<_>>()
        };
        match &self.shape {
            Shape::Line(a, b) | Shape::Arrow(a, b) => vec![
                AnnotHandle {
                    pos: *a,
                    anchor: *b,
                    first: true,
                },
                AnnotHandle {
                    pos: *b,
                    anchor: *a,
                    first: false,
                },
            ],
            Shape::Rect(a, b)
            | Shape::Ellipse(a, b)
            | Shape::Highlight(a, b)
            | Shape::Redact(a, b) => corners(norm(*a, *b)),
            Shape::Pen(v) if v.len() > 1 => {
                let r = v
                    .iter()
                    .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, p| {
                        [
                            r[0].min(p[0]),
                            r[1].min(p[1]),
                            r[2].max(p[0]),
                            r[3].max(p[1]),
                        ]
                    });
                corners(r)
            }
            _ => vec![],
        }
    }

    /// Arrasta a alça `h` (calculada sobre `orig`, a anotação antes do arrasto) até `to`.
    pub fn resize_from(&mut self, orig: &Annot, h: AnnotHandle, to: P) {
        self.shape = match &orig.shape {
            Shape::Line(..) | Shape::Arrow(..) => {
                let (a, b) = if h.first {
                    (to, h.anchor)
                } else {
                    (h.anchor, to)
                };
                match orig.shape {
                    Shape::Line(..) => Shape::Line(a, b),
                    _ => Shape::Arrow(a, b),
                }
            }
            Shape::Rect(..) => Shape::Rect(h.anchor, to),
            Shape::Ellipse(..) => Shape::Ellipse(h.anchor, to),
            Shape::Highlight(..) => Shape::Highlight(h.anchor, to),
            Shape::Redact(..) => Shape::Redact(h.anchor, to),
            Shape::Pen(v) => {
                // Escala o traço: a âncora fica parada e a alça vai até `to`.
                let k = |from: f32, anchor: f32, to: f32| {
                    if (from - anchor).abs() < 1e-3 {
                        1.0
                    } else {
                        (to - anchor) / (from - anchor)
                    }
                };
                let (kx, ky) = (
                    k(h.pos[0], h.anchor[0], to[0]),
                    k(h.pos[1], h.anchor[1], to[1]),
                );
                Shape::Pen(
                    v.iter()
                        .map(|p| {
                            [
                                h.anchor[0] + (p[0] - h.anchor[0]) * kx,
                                h.anchor[1] + (p[1] - h.anchor[1]) * ky,
                            ]
                        })
                        .collect(),
                )
            }
            other => other.clone(),
        };
    }

    /// Caixa que envolve a anotação: [esquerda, topo, direita, base].
    pub fn bounds(&self) -> [f32; 4] {
        let h = self.width / 2.0;
        match &self.shape {
            Shape::Pen(v) => {
                let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for p in v {
                    r = [
                        r[0].min(p[0]),
                        r[1].min(p[1]),
                        r[2].max(p[0]),
                        r[3].max(p[1]),
                    ];
                }
                [r[0] - h, r[1] - h, r[2] + h, r[3] + h]
            }
            Shape::Line(a, b) | Shape::Rect(a, b) | Shape::Ellipse(a, b) => {
                let r = norm(*a, *b);
                [r[0] - h, r[1] - h, r[2] + h, r[3] + h]
            }
            Shape::Arrow(a, b) => {
                let (r, e) = (norm(*a, *b), h + self.width * 2.0);
                [r[0] - e, r[1] - e, r[2] + e, r[3] + e]
            }
            Shape::Highlight(a, b) | Shape::Redact(a, b) => norm(*a, *b),
            Shape::Text { .. } => text_box(self).unwrap_or([0.0; 4]),
            Shape::Number { pos, n } => {
                let (r, _) = number_geometry(*n, self.width);
                [pos[0] - r, pos[1] - r, pos[0] + r, pos[1] + r]
            }
        }
    }

    /// `p` está sobre a anotação? Linhas e contornos aceitam `tol` pixels de folga;
    /// áreas preenchidas e textos valem pelo interior.
    pub fn hit(&self, p: P, tol: f32) -> bool {
        let h = self.width / 2.0 + tol;
        match &self.shape {
            Shape::Pen(v) => match v.as_slice() {
                [] => false,
                [a] => (p[0] - a[0]).hypot(p[1] - a[1]) <= h,
                _ => v.windows(2).any(|w| seg_dist(p, w[0], w[1]) <= h),
            },
            Shape::Line(a, b) => seg_dist(p, *a, *b) <= h,
            Shape::Arrow(a, b) => seg_dist(p, *a, *b) <= h + self.width * 1.5,
            Shape::Rect(a, b) => {
                if self.filled {
                    inside(self.bounds(), p, tol)
                } else {
                    let [l, t, r, bt] = norm(*a, *b);
                    let edges = [
                        ([l, t], [r, t]),
                        ([r, t], [r, bt]),
                        ([r, bt], [l, bt]),
                        ([l, bt], [l, t]),
                    ];
                    edges.iter().any(|(e0, e1)| seg_dist(p, *e0, *e1) <= h)
                }
            }
            Shape::Ellipse(a, b) => {
                let [l, t, r, bt] = norm(*a, *b);
                let (rx, ry) = (((r - l) / 2.0).max(0.5), ((bt - t) / 2.0).max(0.5));
                let f = (((p[0] - (l + r) / 2.0) / rx).powi(2)
                    + ((p[1] - (t + bt) / 2.0) / ry).powi(2))
                .sqrt();
                if self.filled {
                    f <= 1.0 + h / rx.min(ry)
                } else {
                    (f - 1.0).abs() * rx.min(ry) <= h
                }
            }
            Shape::Highlight(..) | Shape::Redact(..) | Shape::Text { .. } => {
                inside(self.bounds(), p, tol)
            }
            Shape::Number { pos, n } => {
                let (r, _) = number_geometry(*n, self.width);
                (p[0] - pos[0]).hypot(p[1] - pos[1]) <= r + tol
            }
        }
    }
}

/// Raio do círculo e tamanho da fonte de um marcador numerado.
pub fn number_geometry(n: u32, width: f32) -> (f32, f32) {
    let r0 = width * 2.0 + 11.0;
    let px = r0 * 1.15;
    let tw = text::measure(&n.to_string(), px);
    (r0.max(tw / 2.0 + 5.0), px)
}

/// Cor do número que contrasta com o fundo do marcador.
pub fn contrast_color(c: [u8; 4]) -> [u8; 4] {
    if c[3] < 255 {
        return c; // sombra ou cor translúcida: mantém
    }
    let lum = 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32;
    if lum > 150.0 {
        [0, 0, 0, 255]
    } else {
        [255, 255, 255, 255]
    }
}

/// Área pixelada? (A tarja é desenhada junto com as outras anotações, não na imagem base.)
pub fn is_pixelated(a: &Annot) -> bool {
    matches!(a.shape, Shape::Redact(..)) && !a.filled
}

/// Retângulo da tarja em pixels inteiros, arredondado para fora: nenhum pixel da borda
/// fica só parcialmente coberto.
pub fn bar_rect(a: P, b: P) -> [f32; 4] {
    let [l, t, r, bt] = norm(a, b);
    [l.floor(), t.floor(), r.ceil(), bt.ceil()]
}

/// Aplica as áreas pixeladas sobre a imagem original.
pub fn bake(original: &RgbaImage, annots: &[Annot]) -> RgbaImage {
    let mut img = original.clone();
    for a in annots {
        match a.shape {
            Shape::Redact(p, q) if is_pixelated(a) => pixelate(&mut img, p, q),
            _ => {}
        }
    }
    img
}

fn pixelate(img: &mut RgbaImage, a: P, b: P) {
    let [l, t, r, bt] = bar_rect(a, b);
    let (w, h) = img.dimensions();
    let l = l.max(0.0) as u32;
    let t = t.max(0.0) as u32;
    let r = (r.max(0.0) as u32).min(w);
    let bt = (bt.max(0.0) as u32).min(h);
    let mut y = t;
    while y < bt {
        let y2 = (y + PIXEL_BLOCK).min(bt);
        let mut x = l;
        while x < r {
            let x2 = (x + PIXEL_BLOCK).min(r);
            let mut sum = [0u32; 4];
            for yy in y..y2 {
                for xx in x..x2 {
                    let p = img.get_pixel(xx, yy).0;
                    for c in 0..4 {
                        sum[c] += p[c] as u32;
                    }
                }
            }
            let n = (x2 - x) * (y2 - y);
            let avg = image::Rgba([
                (sum[0] / n) as u8,
                (sum[1] / n) as u8,
                (sum[2] / n) as u8,
                (sum[3] / n) as u8,
            ]);
            for yy in y..y2 {
                for xx in x..x2 {
                    img.put_pixel(xx, yy, avg);
                }
            }
            x = x2;
        }
        y = y2;
    }
}

fn paint(c: [u8; 4], alpha: Option<u8>) -> sk::Paint<'static> {
    let mut p = sk::Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], alpha.unwrap_or(c[3]));
    p.anti_alias = true;
    p
}

fn stroke(w: f32) -> sk::Stroke {
    sk::Stroke {
        width: w,
        line_cap: sk::LineCap::Round,
        line_join: sk::LineJoin::Round,
        ..Default::default()
    }
}

fn blit(pm: &mut sk::Pixmap, bmp: text::Bitmap, x: i32, y: i32) {
    if let Some(src) =
        sk::IntSize::from_wh(bmp.w, bmp.h).and_then(|s| sk::Pixmap::from_vec(bmp.premul, s))
    {
        pm.draw_pixmap(
            x,
            y,
            src.as_ref(),
            &sk::PixmapPaint::default(),
            sk::Transform::identity(),
            None,
        );
    }
}

fn rounded_rect(l: f32, t: f32, r: f32, b: f32, rad: f32) -> Option<sk::Path> {
    let rad = rad.min((r - l) / 2.0).min((b - t) / 2.0).max(0.0);
    let mut pb = sk::PathBuilder::new();
    pb.move_to(l + rad, t);
    pb.line_to(r - rad, t);
    pb.quad_to(r, t, r, t + rad);
    pb.line_to(r, b - rad);
    pb.quad_to(r, b, r - rad, b);
    pb.line_to(l + rad, b);
    pb.quad_to(l, b, l, b - rad);
    pb.line_to(l, t + rad);
    pb.quad_to(l, t, l + rad, t);
    pb.close();
    pb.finish()
}

/// Raio dos cantos da etiqueta de texto.
pub fn label_radius(px: f32) -> f32 {
    px * 0.3
}

fn stroke_for(a: &Annot) -> sk::Stroke {
    let mut st = stroke(a.width);
    if let Some((on, off)) = dash_pattern(a.dash, a.width) {
        st.line_cap = sk::LineCap::Butt;
        st.dash = sk::StrokeDash::new(vec![on, off], 0.0);
    }
    st
}

/// Desenha uma anotação (sem sombra) no pixmap. `origin` é o canto da seleção na imagem.
fn draw_one(pm: &mut sk::Pixmap, a: &Annot, ts: sk::Transform, origin: (i32, i32)) {
    let st = stroke_for(a);
    let pt = paint(a.color, None);
    match &a.shape {
        Shape::Pen(pts) => {
            if pts.len() < 2 {
                return;
            }
            let mut pb = sk::PathBuilder::new();
            pb.move_to(pts[0][0], pts[0][1]);
            for p in &pts[1..] {
                pb.line_to(p[0], p[1]);
            }
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &pt, &stroke(a.width), ts, None);
            }
        }
        Shape::Line(p, q) => {
            let mut pb = sk::PathBuilder::new();
            pb.move_to(p[0], p[1]);
            pb.line_to(q[0], q[1]);
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &pt, &st, ts, None);
            }
        }
        Shape::Arrow(p, q) => {
            if let Some((base, tri)) = arrow_head(*p, *q, a.width) {
                let mut pb = sk::PathBuilder::new();
                pb.move_to(p[0], p[1]);
                pb.line_to(base[0], base[1]);
                if let Some(path) = pb.finish() {
                    pm.stroke_path(&path, &pt, &st, ts, None);
                }
                let mut pb = sk::PathBuilder::new();
                pb.move_to(tri[0][0], tri[0][1]);
                pb.line_to(tri[1][0], tri[1][1]);
                pb.line_to(tri[2][0], tri[2][1]);
                pb.close();
                if let Some(path) = pb.finish() {
                    pm.fill_path(&path, &pt, sk::FillRule::Winding, ts, None);
                }
            }
        }
        Shape::Rect(p, q) => {
            let [l, t, r, b] = norm(*p, *q);
            if let Some(rc) = sk::Rect::from_ltrb(l, t, r, b) {
                let path = sk::PathBuilder::from_rect(rc);
                if a.filled {
                    pm.fill_path(&path, &pt, sk::FillRule::Winding, ts, None);
                } else {
                    pm.stroke_path(&path, &pt, &st, ts, None);
                }
            }
        }
        Shape::Ellipse(p, q) => {
            let [l, t, r, b] = norm(*p, *q);
            if let Some(path) = sk::Rect::from_ltrb(l, t, r, b).and_then(sk::PathBuilder::from_oval)
            {
                if a.filled {
                    pm.fill_path(&path, &pt, sk::FillRule::Winding, ts, None);
                } else {
                    pm.stroke_path(&path, &pt, &st, ts, None);
                }
            }
        }
        Shape::Highlight(p, q) => {
            let [l, t, r, b] = norm(*p, *q);
            if let Some(rc) = sk::Rect::from_ltrb(l, t, r, b) {
                let hp = paint(a.color, Some(HIGHLIGHT_ALPHA));
                pm.fill_path(
                    &sk::PathBuilder::from_rect(rc),
                    &hp,
                    sk::FillRule::Winding,
                    ts,
                    None,
                );
            }
        }
        Shape::Redact(p, q) => {
            // Pixelado: já está na imagem base (`bake`).
            if !a.filled {
                return;
            }
            // Recorta na borda antes de desenhar: com coordenadas negativas o tiny-skia
            // arredonda e pinta um pixel a mais do outro lado.
            let [l, t, r, b] = bar_rect(*p, *q);
            let (ox, oy) = (origin.0 as f32, origin.1 as f32);
            let (w, h) = (pm.width() as f32, pm.height() as f32);
            let (l, r) = ((l - ox).clamp(0.0, w), (r - ox).clamp(0.0, w));
            let (t, b) = ((t - oy).clamp(0.0, h), (b - oy).clamp(0.0, h));
            if let Some(rc) = sk::Rect::from_ltrb(l, t, r, b) {
                let mut bar = paint(a.color, Some(255));
                bar.anti_alias = false;
                pm.fill_rect(rc, &bar, sk::Transform::identity(), None);
            }
        }
        Shape::Text { pos, text: s } => {
            let px = text::size_for(a.width);
            let mut color = a.color;
            if a.filled {
                if let Some([l, t, r, b]) = text_box(a) {
                    if let Some(path) =
                        rounded_rect(l.round(), t.round(), r.round(), b.round(), label_radius(px))
                    {
                        pm.fill_path(&path, &pt, sk::FillRule::Winding, ts, None);
                    }
                }
                color = contrast_color(a.color);
            }
            if let Some(bmp) = text::render(s, px, color, Anchor::TopLeft) {
                let (bx, by) = (
                    pos[0].round() as i32 + bmp.ox - origin.0,
                    pos[1].round() as i32 + bmp.oy - origin.1,
                );
                blit(pm, bmp, bx, by);
            }
        }
        Shape::Number { pos, n } => {
            let (r, px) = number_geometry(*n, a.width);
            if let Some(path) = sk::PathBuilder::from_circle(pos[0].round(), pos[1].round(), r) {
                pm.fill_path(&path, &pt, sk::FillRule::Winding, ts, None);
            }
            if let Some(bmp) =
                text::render(&n.to_string(), px, contrast_color(a.color), Anchor::Center)
            {
                let (bx, by) = (
                    pos[0].round() as i32 + bmp.ox - origin.0,
                    pos[1].round() as i32 + bmp.oy - origin.1,
                );
                blit(pm, bmp, bx, by);
            }
        }
    }
}

/// Recorta a seleção [x, y, largura, altura] da imagem (já com pixelados) e desenha as anotações.
pub fn render(baked: &RgbaImage, sel: [u32; 4], annots: &[Annot]) -> Option<RgbaImage> {
    let [x, y, w, h] = sel;
    if x + w > baked.width() || y + h > baked.height() {
        return None;
    }
    let mut pm = sk::Pixmap::new(w, h)?;
    let src = baked.as_raw();
    let stride = baked.width() as usize * 4;
    let dst = pm.data_mut();
    for row in 0..h as usize {
        let s = (y as usize + row) * stride + x as usize * 4;
        dst[row * w as usize * 4..(row + 1) * w as usize * 4]
            .copy_from_slice(&src[s..s + w as usize * 4]);
    }
    let ts = sk::Transform::from_translate(-(x as f32), -(y as f32));
    let origin = (x as i32, y as i32);

    for a in annots {
        if a.shadow {
            for s in shadow_layers(a) {
                draw_one(&mut pm, &s, ts, origin);
            }
        }
        draw_one(&mut pm, a, ts, origin);
    }
    RgbaImage::from_raw(w, h, pm.take())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const RED: [u8; 4] = [255, 0, 0, 255];

    fn white(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]))
    }

    fn annot(shape: Shape, width: f32) -> Annot {
        Annot::new(shape, RED, width)
    }

    fn is_red(p: &Rgba<u8>) -> bool {
        p[0] > 200 && p[1] < 80 && p[2] < 80
    }

    #[test]
    fn norm_orders_corners() {
        assert_eq!(norm([10.0, 50.0], [3.0, 7.0]), [3.0, 7.0, 10.0, 50.0]);
    }

    #[test]
    fn arrow_head_points_at_target() {
        let (base, tri) = arrow_head([0.0, 0.0], [100.0, 0.0], 4.0).unwrap();
        assert_eq!(tri[0], [100.0, 0.0]);
        assert!(
            base[0] < 100.0 && base[1].abs() < 1e-3,
            "a haste termina antes da ponta, na mesma linha"
        );
        assert!((tri[1][1] + tri[2][1]).abs() < 1e-3, "cantos simétricos");
        assert!(tri[1][1].abs() > 1.0);
    }

    #[test]
    fn arrow_head_none_when_too_short() {
        assert!(arrow_head([5.0, 5.0], [5.5, 5.5], 4.0).is_none());
    }

    #[test]
    fn contrast_picks_readable_color() {
        assert_eq!(contrast_color([255, 255, 0, 255]), [0, 0, 0, 255]);
        assert_eq!(contrast_color([0, 0, 120, 255]), [255, 255, 255, 255]);
    }

    #[test]
    fn number_circle_grows_with_digits() {
        let (r1, _) = number_geometry(1, 4.0);
        let (r3, _) = number_geometry(888, 4.0);
        assert!(r3 > r1);
    }

    #[test]
    fn pixelate_makes_uniform_blocks_and_spares_outside() {
        let mut img = white(60, 60);
        for y in 0..60 {
            for x in 0..30 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        let a = annot(Shape::Redact([0.0, 0.0], [28.0, 28.0]), 4.0);
        let out = bake(&img, &[a]);
        for y in 0..14 {
            for x in 0..14 {
                assert_eq!(out.get_pixel(x, y), out.get_pixel(0, 0), "bloco uniforme");
            }
        }
        assert_eq!(
            out.get_pixel(50, 50),
            img.get_pixel(50, 50),
            "fora da área fica igual"
        );
        assert_eq!(out.get_pixel(40, 5), img.get_pixel(40, 5));
    }

    #[test]
    fn bar_leaves_no_trace_of_what_is_below() {
        // Duas imagens com conteúdo diferente só sob a tarja precisam sair idênticas,
        // inclusive com cantos em posições fracionárias.
        let a = white(60, 40);
        let mut b = a.clone();
        for y in 10..21 {
            for x in 10..41 {
                b.put_pixel(x, y, Rgba([(x * 5) as u8, (y * 9) as u8, 30, 255]));
            }
        }
        let mut bar = annot(Shape::Redact([10.4, 10.6], [40.2, 20.3]), 4.0);
        bar.filled = true;
        let bars = [bar];
        let sel = [5, 5, 55, 35];
        let (ra, rb) = (
            render(&bake(&a, &bars), sel, &bars).unwrap(),
            render(&bake(&b, &bars), sel, &bars).unwrap(),
        );
        assert_ne!(a, b);
        assert_eq!(ra, rb);
        assert_eq!(ra.get_pixel(0, 0), a.get_pixel(5, 5), "fora fica igual");
    }

    #[test]
    fn bar_covers_earlier_annotations() {
        let text = annot(Shape::Line([0.0, 20.0], [60.0, 20.0]), 6.0);
        let mut bar = annot(Shape::Redact([0.0, 0.0], [60.0, 40.0]), 4.0);
        bar.filled = true;
        bar.color = [0, 0, 0, 255];
        let out = render(&white(60, 40), [0, 0, 60, 40], &[text, bar]).unwrap();
        assert!(out.pixels().all(|p| p.0 == [0, 0, 0, 255]));
    }

    #[test]
    fn render_crops_to_selection() {
        let out = render(&white(100, 80), [10, 20, 30, 40], &[]).unwrap();
        assert_eq!(out.dimensions(), (30, 40));
    }

    #[test]
    fn render_rejects_selection_outside_image() {
        assert!(render(&white(100, 80), [90, 0, 30, 10], &[]).is_none());
    }

    #[test]
    fn rect_stroke_lands_on_edges_and_respects_crop_offset() {
        let a = annot(Shape::Rect([20.0, 20.0], [60.0, 60.0]), 4.0);
        let full = render(&white(100, 100), [0, 0, 100, 100], std::slice::from_ref(&a)).unwrap();
        assert!(is_red(full.get_pixel(20, 40)), "borda esquerda");
        assert!(is_red(full.get_pixel(40, 60)), "borda inferior");
        assert_eq!(
            full.get_pixel(40, 40).0,
            [255, 255, 255, 255],
            "interior intacto"
        );

        // Recortando a partir de (10, 10) o mesmo traço se desloca.
        let crop = render(&white(100, 100), [10, 10, 80, 80], &[a]).unwrap();
        assert!(is_red(crop.get_pixel(10, 30)));
    }

    #[test]
    fn highlight_blends_instead_of_covering() {
        let a = annot(Shape::Highlight([0.0, 0.0], [20.0, 20.0]), 4.0);
        let out = render(&white(40, 40), [0, 0, 40, 40], &[a]).unwrap();
        let p = out.get_pixel(10, 10);
        assert!(
            p[0] > 200 && p[1] > 60 && p[1] < 200,
            "mistura com o fundo branco: {p:?}"
        );
        assert_eq!(out.get_pixel(30, 30).0, [255, 255, 255, 255]);
    }

    #[test]
    fn arrow_paints_shaft_and_head() {
        let a = annot(Shape::Arrow([10.0, 50.0], [90.0, 50.0]), 4.0);
        let out = render(&white(100, 100), [0, 0, 100, 100], &[a]).unwrap();
        assert!(is_red(out.get_pixel(30, 50)), "haste");
        assert!(is_red(out.get_pixel(85, 50)), "ponta");
        assert_eq!(out.get_pixel(30, 80).0, [255, 255, 255, 255]);
    }

    #[test]
    fn text_draws_pixels_near_anchor() {
        let a = annot(
            Shape::Text {
                pos: [10.0, 10.0],
                text: "Oi".into(),
            },
            4.0,
        );
        let out = render(&white(120, 60), [0, 0, 120, 60], &[a]).unwrap();
        let changed: Vec<_> = out
            .enumerate_pixels()
            .filter(|(_, _, p)| p.0 != [255, 255, 255, 255])
            .collect();
        assert!(!changed.is_empty());
        assert!(
            changed.iter().all(|(x, y, _)| *x >= 5 && *y >= 5),
            "nada acima/à esquerda da âncora"
        );
    }

    #[test]
    fn number_marker_is_filled_circle_with_digit() {
        let a = annot(
            Shape::Number {
                pos: [50.0, 50.0],
                n: 3,
            },
            4.0,
        );
        let out = render(&white(100, 100), [0, 0, 100, 100], &[a]).unwrap();
        let (r, _) = number_geometry(3, 4.0);
        assert!(
            is_red(out.get_pixel(50 - r as u32 + 3, 50)),
            "borda do círculo preenchida"
        );
        let center_white = (45..56)
            .flat_map(|y| (45..56).map(move |x| (x, y)))
            .any(|(x, y)| {
                let p = out.get_pixel(x, y);
                p[0] > 200 && p[1] > 200 && p[2] > 200
            });
        assert!(center_white, "o dígito (branco) aparece sobre o vermelho");
        assert_eq!(out.get_pixel(5, 5).0, [255, 255, 255, 255]);
    }

    #[test]
    fn rect_handles_resize_from_the_opposite_corner() {
        let orig = Annot::new(Shape::Rect([10.0, 10.0], [50.0, 30.0]), [0, 0, 0, 255], 2.0);
        let hs = orig.handles();
        assert_eq!(hs.len(), 4);
        let br = hs.iter().find(|h| h.pos == [50.0, 30.0]).unwrap();
        assert_eq!(br.anchor, [10.0, 10.0]);
        let mut a = orig.clone();
        a.resize_from(&orig, *br, [80.0, 60.0]);
        let Shape::Rect(p, q) = a.shape else { panic!() };
        assert_eq!(norm(p, q), [10.0, 10.0, 80.0, 60.0]);
    }

    #[test]
    fn line_handle_moves_only_its_end() {
        let orig = Annot::new(Shape::Arrow([0.0, 0.0], [10.0, 10.0]), [0, 0, 0, 255], 2.0);
        let h = orig.handles()[0];
        let mut a = orig.clone();
        a.resize_from(&orig, h, [-5.0, 2.0]);
        let Shape::Arrow(p, q) = a.shape else {
            panic!()
        };
        assert_eq!((p, q), ([-5.0, 2.0], [10.0, 10.0]));
    }

    #[test]
    fn pen_scales_around_the_anchor() {
        let orig = Annot::new(
            Shape::Pen(vec![[0.0, 0.0], [10.0, 5.0], [20.0, 10.0]]),
            [0, 0, 0, 255],
            2.0,
        );
        let h = *orig
            .handles()
            .iter()
            .find(|h| h.pos == [20.0, 10.0])
            .unwrap();
        let mut a = orig.clone();
        a.resize_from(&orig, h, [40.0, 10.0]);
        let Shape::Pen(v) = a.shape else { panic!() };
        assert_eq!(v, vec![[0.0, 0.0], [20.0, 5.0], [40.0, 10.0]]);
    }

    #[test]
    fn text_and_number_have_no_handles() {
        let t = Annot::new(
            Shape::Text {
                pos: [0.0; 2],
                text: "a".into(),
            },
            [0; 4],
            4.0,
        );
        let n = Annot::new(
            Shape::Number {
                pos: [0.0; 2],
                n: 1,
            },
            [0; 4],
            4.0,
        );
        assert!(t.handles().is_empty() && n.handles().is_empty());
    }

    #[test]
    fn translate_moves_every_shape() {
        let shapes = vec![
            Shape::Pen(vec![[0.0, 0.0], [5.0, 5.0]]),
            Shape::Line([0.0, 0.0], [5.0, 5.0]),
            Shape::Arrow([0.0, 0.0], [5.0, 5.0]),
            Shape::Rect([0.0, 0.0], [5.0, 5.0]),
            Shape::Ellipse([0.0, 0.0], [5.0, 5.0]),
            Shape::Highlight([0.0, 0.0], [5.0, 5.0]),
            Shape::Redact([0.0, 0.0], [5.0, 5.0]),
            Shape::Text {
                pos: [0.0, 0.0],
                text: "a".into(),
            },
            Shape::Number {
                pos: [0.0, 0.0],
                n: 1,
            },
        ];
        for sh in shapes {
            let mut a = annot(sh, 4.0);
            let before = a.bounds();
            a.translate([10.0, -3.0]);
            let after = a.bounds();
            for (i, d) in [10.0, -3.0, 10.0, -3.0].iter().enumerate() {
                assert!((after[i] - before[i] - d).abs() < 1e-3, "{:?}", a.shape);
            }
        }
    }

    #[test]
    fn move_then_render_draws_at_new_place() {
        let mut a = annot(Shape::Rect([10.0, 10.0], [40.0, 40.0]), 4.0);
        a.translate([30.0, 20.0]);
        let out = render(&white(100, 100), [0, 0, 100, 100], &[a]).unwrap();
        assert!(
            is_red(out.get_pixel(40, 40)),
            "borda esquerda nova (10+30, meio do lado)"
        );
        assert_eq!(
            out.get_pixel(10, 25).0,
            [255, 255, 255, 255],
            "lugar antigo ficou vazio"
        );
    }

    #[test]
    fn hit_line_and_arrow_use_distance() {
        let l = annot(Shape::Line([0.0, 0.0], [100.0, 0.0]), 4.0);
        assert!(l.hit([50.0, 5.0], 4.0));
        assert!(!l.hit([50.0, 12.0], 4.0));
        assert!(!l.hit([130.0, 0.0], 4.0), "além da ponta");
        let a = annot(Shape::Arrow([0.0, 0.0], [100.0, 0.0]), 4.0);
        assert!(
            a.hit([90.0, 9.0], 4.0),
            "a cabeça da seta é mais larga que a haste"
        );
    }

    #[test]
    fn hit_rect_is_outline_only() {
        let r = annot(Shape::Rect([0.0, 0.0], [100.0, 100.0]), 4.0);
        assert!(r.hit([0.0, 50.0], 4.0));
        assert!(r.hit([50.0, 101.0], 4.0));
        assert!(
            !r.hit([50.0, 50.0], 4.0),
            "o interior não conta, senão cobriria tudo"
        );
    }

    #[test]
    fn hit_ellipse_follows_the_curve() {
        let e = annot(Shape::Ellipse([0.0, 0.0], [200.0, 100.0]), 4.0);
        assert!(e.hit([200.0, 50.0], 4.0), "ponta direita");
        assert!(e.hit([100.0, 0.0], 4.0), "topo");
        assert!(!e.hit([100.0, 50.0], 4.0), "centro");
        assert!(
            !e.hit([2.0, 2.0], 4.0),
            "canto do retângulo fica fora da curva"
        );
    }

    #[test]
    fn hit_filled_rect_and_ellipse_use_interior() {
        let mut r = annot(Shape::Rect([0.0, 0.0], [100.0, 100.0]), 4.0);
        r.filled = true;
        assert!(r.hit([50.0, 50.0], 4.0));
        assert!(!r.hit([120.0, 50.0], 4.0));

        let mut e = annot(Shape::Ellipse([0.0, 0.0], [200.0, 100.0]), 4.0);
        e.filled = true;
        assert!(e.hit([100.0, 50.0], 4.0));
        assert!(!e.hit([195.0, 5.0], 4.0));
    }

    #[test]
    fn filled_rect_and_ellipse_render_interior() {
        let base = RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255]));
        let mut r = annot(Shape::Rect([10.0, 10.0], [40.0, 40.0]), 2.0);
        r.filled = true;
        let mut e = annot(Shape::Ellipse([50.0, 50.0], [90.0, 90.0]), 2.0);
        e.filled = true;
        let out = render(&base, [0, 0, 100, 100], &[r, e]).unwrap();
        assert_eq!(out.get_pixel(25, 25).0, [255, 0, 0, 255]);
        assert_eq!(out.get_pixel(70, 70).0, [255, 0, 0, 255]);
        assert_eq!(out.get_pixel(5, 5).0, [255, 255, 255, 255]);
    }

    #[test]
    fn hit_filled_shapes_use_interior() {
        let h = annot(Shape::Highlight([0.0, 0.0], [50.0, 20.0]), 4.0);
        assert!(h.hit([25.0, 10.0], 0.0));
        assert!(!h.hit([60.0, 10.0], 4.0));
        let n = annot(
            Shape::Number {
                pos: [100.0, 100.0],
                n: 5,
            },
            4.0,
        );
        assert!(n.hit([100.0, 100.0], 0.0));
        assert!(!n.hit([140.0, 100.0], 4.0));
        let t = annot(
            Shape::Text {
                pos: [10.0, 10.0],
                text: "Olá".into(),
            },
            4.0,
        );
        assert!(t.hit([20.0, 20.0], 0.0));
        assert!(!t.hit([300.0, 20.0], 4.0));
    }

    #[test]
    fn hit_pen_follows_the_stroke() {
        let p = annot(Shape::Pen(vec![[0.0, 0.0], [50.0, 0.0], [50.0, 50.0]]), 4.0);
        assert!(p.hit([25.0, 3.0], 4.0));
        assert!(p.hit([50.0, 30.0], 4.0));
        assert!(!p.hit([20.0, 30.0], 4.0));
    }

    #[test]
    fn dash_patterns() {
        assert_eq!(dash_pattern(Dash::Solid, 4.0), None);
        let (on, off) = dash_pattern(Dash::Dashed, 4.0).unwrap();
        assert!(on > 4.0 && off > 2.0);
        let (don, doff) = dash_pattern(Dash::Dotted, 4.0).unwrap();
        assert!(
            don < on && doff > don,
            "pontilhado é mais curto que tracejado"
        );
    }

    #[test]
    fn dashed_line_has_gaps_and_solid_does_not() {
        let mut a = annot(Shape::Line([5.0, 20.0], [95.0, 20.0]), 4.0);
        let row = |a: &Annot| {
            let out = render(&white(100, 40), [0, 0, 100, 40], std::slice::from_ref(a)).unwrap();
            (5..95)
                .map(|x| is_red(out.get_pixel(x, 20)))
                .collect::<Vec<_>>()
        };
        assert!(row(&a).iter().all(|r| *r), "contínua");
        a.dash = Dash::Dashed;
        let r = row(&a);
        assert!(
            r.iter().any(|v| *v) && r.iter().any(|v| !*v),
            "tracejada tem traços e vãos"
        );
        a.dash = Dash::Dotted;
        let d = row(&a);
        let changes = |v: &[bool]| v.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(changes(&d) > changes(&r), "pontilhada alterna mais vezes");
    }

    #[test]
    fn shadow_layers_are_offset_dark_and_below() {
        let a = annot(Shape::Rect([20.0, 20.0], [60.0, 60.0]), 4.0);
        let layers = shadow_layers(&a);
        assert_eq!(layers.len(), 3);
        assert!(
            layers
                .iter()
                .all(|l| l.color[..3] == [0, 0, 0] && !l.shadow)
        );
        assert!(
            layers[0].width > layers[2].width,
            "a de baixo é a mais larga e suave"
        );
        assert!(shadow_layers(&annot(Shape::Highlight([0.0; 2], [5.0; 2]), 4.0)).is_empty());
        assert_eq!(
            shadow_layers(&annot(
                Shape::Number {
                    pos: [5.0; 2],
                    n: 1
                },
                4.0
            ))
            .len(),
            1
        );
        assert_eq!(
            shadow_layers(&annot(Shape::Arrow([0.0; 2], [9.0; 2]), 4.0)).len(),
            1,
            "seta: sombra única, sem degraus"
        );
    }

    #[test]
    fn shadow_darkens_just_outside_the_shape() {
        let mut a = annot(Shape::Rect([20.0, 20.0], [60.0, 60.0]), 4.0);
        let plain = render(&white(100, 100), [0, 0, 100, 100], std::slice::from_ref(&a)).unwrap();
        a.shadow = true;
        let shaded = render(&white(100, 100), [0, 0, 100, 100], &[a]).unwrap();
        assert_eq!(plain.get_pixel(40, 64).0, [255, 255, 255, 255]);
        assert!(
            shaded.get_pixel(40, 64)[0] < 250,
            "abaixo da borda inferior há sombra"
        );
        assert!(
            is_red(shaded.get_pixel(20, 40)),
            "a forma continua por cima"
        );
    }

    #[test]
    fn filled_text_draws_a_label_and_grows_the_box() {
        let mut a = annot(
            Shape::Text {
                pos: [20.0, 20.0],
                text: "Pico".into(),
            },
            4.0,
        );
        let plain_box = text_box(&a).unwrap();
        a.filled = true;
        let label_box = text_box(&a).unwrap();
        assert!(label_box[0] < plain_box[0] && label_box[2] > plain_box[2]);
        let out = render(&white(140, 80), [0, 0, 140, 80], &[a]).unwrap();
        let [l, t, ..] = label_box;
        assert!(
            is_red(out.get_pixel(l as u32 + 3, t as u32 + 3)),
            "fundo da etiqueta na cor escolhida"
        );
        assert_eq!(out.get_pixel(1, 1).0, [255, 255, 255, 255]);
    }

    /// Gera uma imagem de amostra para inspeção visual:
    /// `RECORTE_SAMPLE=/caminho/amostra.png cargo test dump_sample -- --ignored`
    #[test]
    #[ignore]
    fn dump_sample() {
        let Some(path) = std::env::var_os("RECORTE_SAMPLE") else {
            return;
        };
        let bg = RgbaImage::from_pixel(520, 240, Rgba([40, 42, 54, 255]));
        let yellow = [250, 204, 21, 255];
        let blue = [59, 130, 246, 255];
        let list = vec![
            Annot::new(
                Shape::Text {
                    pos: [20.0, 20.0],
                    text: "Texto: ação, coração, 123".into(),
                },
                [255, 255, 255, 255],
                4.0,
            ),
            Annot::new(
                Shape::Text {
                    pos: [20.0, 70.0],
                    text: "Grande".into(),
                },
                yellow,
                10.0,
            ),
            annot(
                Shape::Number {
                    pos: [40.0, 170.0],
                    n: 1,
                },
                4.0,
            ),
            annot(
                Shape::Number {
                    pos: [100.0, 170.0],
                    n: 2,
                },
                4.0,
            ),
            annot(
                Shape::Number {
                    pos: [170.0, 170.0],
                    n: 12,
                },
                4.0,
            ),
            Annot::new(
                Shape::Number {
                    pos: [240.0, 170.0],
                    n: 7,
                },
                yellow,
                4.0,
            ),
            Annot::new(
                Shape::Number {
                    pos: [300.0, 170.0],
                    n: 3,
                },
                blue,
                8.0,
            ),
            annot(Shape::Arrow([340.0, 200.0], [480.0, 120.0]), 5.0),
            annot(Shape::Ellipse([330.0, 20.0], [500.0, 90.0]), 3.0),
        ];
        render(&bg, [0, 0, 520, 240], &list)
            .unwrap()
            .save(path)
            .unwrap();
    }
}
