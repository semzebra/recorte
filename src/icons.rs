// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Ícones desenhados direto no painter (traço fino, grade 24×24).
//! Sem fontes nem SVG: ficam nítidos em qualquer escala e herdam a cor do tema.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Select,
    Pen,
    Line,
    Arrow,
    Rect,
    Ellipse,
    Highlight,
    Text,
    Number,
    Pixelate,
    Undo,
    Redo,
    Save,
    SaveAs,
    FullScreen,
    Eyedropper,
    Pin,
    OpenWith,
    Copy,
    Settings,
    Info,
    More,
    Sliders,
    Keyboard,
    Contrast,
    Folder,
    Code,
}

pub fn paint(p: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let k = rect.width() / 24.0;
    let pt = |x: f32, y: f32| Pos2::new(rect.left() + x * k, rect.top() + y * k);
    let stroke = Stroke::new(1.7 * k.max(0.8), color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|(x, y)| pt(*x, *y)).collect(),
            stroke,
        ));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(Shape::closed_line(
            pts.iter().map(|(x, y)| pt(*x, *y)).collect(),
            stroke,
        ));
    };
    let boxed = |l: f32, t: f32, r: f32, b: f32, rad: f32| {
        p.rect_stroke(
            Rect::from_min_max(pt(l, t), pt(r, b)),
            rad * k,
            stroke,
            StrokeKind::Middle,
        );
    };

    match icon {
        Icon::Select => {
            line(&[(12.0, 3.0), (12.0, 21.0)]);
            line(&[(3.0, 12.0), (21.0, 12.0)]);
            line(&[(9.0, 6.0), (12.0, 3.0), (15.0, 6.0)]);
            line(&[(9.0, 18.0), (12.0, 21.0), (15.0, 18.0)]);
            line(&[(6.0, 9.0), (3.0, 12.0), (6.0, 15.0)]);
            line(&[(18.0, 9.0), (21.0, 12.0), (18.0, 15.0)]);
        }
        Icon::Pen => {
            closed(&[
                (4.0, 20.0),
                (5.0, 15.0),
                (16.0, 4.0),
                (20.0, 8.0),
                (9.0, 19.0),
            ]);
            line(&[(13.0, 7.0), (17.0, 11.0)]);
        }
        Icon::Line => line(&[(5.0, 19.0), (19.0, 5.0)]),
        Icon::Arrow => {
            line(&[(5.0, 19.0), (19.0, 5.0)]);
            line(&[(9.0, 5.0), (19.0, 5.0), (19.0, 15.0)]);
        }
        Icon::Rect => boxed(4.0, 5.0, 20.0, 19.0, 2.5),
        Icon::Ellipse => {
            p.circle_stroke(pt(12.0, 12.0), 8.0 * k, stroke);
        }
        Icon::Highlight => {
            closed(&[(7.0, 15.0), (15.0, 7.0), (19.0, 11.0), (11.0, 19.0)]);
            line(&[(7.0, 15.0), (6.0, 19.0), (11.0, 19.0)]);
            line(&[(13.0, 21.5), (21.0, 21.5)]);
        }
        Icon::Text => {
            line(&[(5.0, 6.0), (19.0, 6.0)]);
            line(&[(12.0, 6.0), (12.0, 19.0)]);
            line(&[(9.0, 19.0), (15.0, 19.0)]);
        }
        Icon::Number => {
            p.circle_stroke(pt(12.0, 12.0), 9.0 * k, stroke);
            line(&[(9.8, 9.8), (12.6, 8.2), (12.6, 16.0)]);
        }
        Icon::Pixelate => {
            for i in 0..3 {
                for j in 0..3 {
                    let (x, y) = (4.0 + i as f32 * 6.0, 4.0 + j as f32 * 6.0);
                    let r = Rect::from_min_max(pt(x, y), pt(x + 4.0, y + 4.0));
                    if (i + j) % 2 == 0 {
                        p.rect_filled(r, 0.8 * k, color);
                    } else {
                        p.rect_stroke(
                            r,
                            0.8 * k,
                            Stroke::new(1.2 * k.max(0.8), color),
                            StrokeKind::Inside,
                        );
                    }
                }
            }
        }
        Icon::Undo | Icon::Redo => {
            let m = |x: f32| if icon == Icon::Redo { 24.0 - x } else { x };
            line(&[(m(9.0), 3.5), (m(5.0), 8.0), (m(9.0), 12.5)]);
            line(&[
                (m(5.0), 8.0),
                (m(14.0), 8.0),
                (m(18.2), 9.8),
                (m(20.0), 14.0),
                (m(18.2), 18.2),
                (m(14.0), 20.0),
                (m(8.0), 20.0),
            ]);
        }
        Icon::Save => {
            line(&[(12.0, 4.0), (12.0, 15.0)]);
            line(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            line(&[(4.0, 15.0), (4.0, 20.0), (20.0, 20.0), (20.0, 15.0)]);
        }
        Icon::SaveAs => {
            // folha com canto dobrado e uma seta para baixo: "gravar como arquivo"
            closed(&[
                (6.0, 3.0),
                (14.0, 3.0),
                (18.0, 7.0),
                (18.0, 21.0),
                (6.0, 21.0),
            ]);
            line(&[(14.0, 3.0), (14.0, 7.0), (18.0, 7.0)]);
            line(&[(12.0, 10.0), (12.0, 17.0)]);
            line(&[(9.0, 14.0), (12.0, 17.0), (15.0, 14.0)]);
        }
        Icon::FullScreen => {
            line(&[(4.0, 9.0), (4.0, 4.0), (9.0, 4.0)]);
            line(&[(15.0, 4.0), (20.0, 4.0), (20.0, 9.0)]);
            line(&[(20.0, 15.0), (20.0, 20.0), (15.0, 20.0)]);
            line(&[(9.0, 20.0), (4.0, 20.0), (4.0, 15.0)]);
        }
        Icon::Eyedropper => {
            // conta-gotas: bulbo, corpo inclinado e ponta
            closed(&[(14.0, 4.0), (20.0, 10.0), (17.0, 11.0), (13.0, 7.0)]);
            line(&[(15.5, 9.5), (6.5, 18.5)]);
            line(&[(6.5, 18.5), (4.0, 20.0), (4.0, 20.0)]);
            line(&[(11.0, 8.0), (16.0, 13.0)]);
            line(&[(12.5, 6.5), (17.5, 11.5)]);
            p.circle_filled(pt(4.5, 19.5), 1.6 * k, color);
        }
        Icon::Pin => {
            // alfinete: cabeça, haste e ponta
            closed(&[
                (9.0, 3.5),
                (15.0, 3.5),
                (14.0, 11.0),
                (17.5, 14.0),
                (6.5, 14.0),
                (10.0, 11.0),
            ]);
            line(&[(12.0, 14.0), (12.0, 21.0)]);
        }
        Icon::OpenWith => {
            // caixa com seta saindo pelo canto
            line(&[
                (10.0, 5.0),
                (5.0, 5.0),
                (5.0, 19.0),
                (19.0, 19.0),
                (19.0, 14.0),
            ]);
            line(&[(13.0, 4.0), (20.0, 4.0), (20.0, 11.0)]);
            line(&[(20.0, 4.0), (11.0, 13.0)]);
        }
        Icon::Info => {
            p.circle_stroke(pt(12.0, 12.0), 9.0 * k, stroke);
            line(&[(12.0, 11.0), (12.0, 17.0)]);
            p.circle_filled(pt(12.0, 7.5), 1.2 * k, color);
        }
        Icon::More => {
            for x in [5.5, 12.0, 18.5] {
                p.circle_filled(pt(x, 12.0), 1.9 * k, color);
            }
        }
        Icon::Settings => {
            p.circle_stroke(pt(12.0, 12.0), 3.2 * k, stroke);
            p.circle_stroke(pt(12.0, 12.0), 7.2 * k, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (c, s) = (a.cos(), a.sin());
                line(&[
                    (12.0 + 7.2 * c, 12.0 + 7.2 * s),
                    (12.0 + 10.2 * c, 12.0 + 10.2 * s),
                ]);
            }
        }
        Icon::Sliders => {
            for (y, x) in [(6.0, 9.0), (12.0, 15.0), (18.0, 8.0)] {
                line(&[(4.0, y), (20.0, y)]);
                p.circle_filled(pt(x, y), 2.6 * k, color);
            }
        }
        Icon::Keyboard => {
            boxed(2.5, 6.0, 21.5, 18.0, 2.5);
            for x in [6.5, 10.5, 14.5, 18.0] {
                p.circle_filled(pt(x, 10.0), 0.9 * k, color);
            }
            line(&[(8.0, 14.5), (16.0, 14.5)]);
        }
        Icon::Contrast => {
            p.circle_stroke(pt(12.0, 12.0), 9.0 * k, stroke);
            let half: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 / 16.0 * std::f32::consts::PI;
                    pt(12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin())
                })
                .collect();
            p.add(Shape::convex_polygon(half, color, Stroke::NONE));
        }
        Icon::Folder => closed(&[
            (3.0, 6.0),
            (9.0, 6.0),
            (11.0, 9.0),
            (21.0, 9.0),
            (21.0, 19.0),
            (3.0, 19.0),
        ]),
        Icon::Code => {
            line(&[(9.0, 7.0), (4.0, 12.0), (9.0, 17.0)]);
            line(&[(15.0, 7.0), (20.0, 12.0), (15.0, 17.0)]);
            line(&[(13.0, 5.0), (11.0, 19.0)]);
        }
        Icon::Copy => {
            boxed(9.0, 9.0, 21.0, 21.0, 2.5);
            line(&[
                (9.0, 15.0),
                (5.0, 15.0),
                (3.0, 13.0),
                (3.0, 5.0),
                (5.0, 3.0),
                (13.0, 3.0),
                (15.0, 5.0),
                (15.0, 9.0),
            ]);
        }
    }
}

/// Símbolo do Recorte (dois cantos de corte, o contorno de onde a peça estava e a peça
/// violeta), desenhado na grade 48×48 do manual da marca dentro de `rect`.
pub fn logo(p: &Painter, rect: Rect) {
    let k = rect.width() / 48.0;
    let pt = |x: f32, y: f32| Pos2::new(rect.left() + x * k, rect.top() + y * k);
    let mist = Color32::from_rgb(236, 236, 241);
    let violet = Color32::from_rgb(124, 92, 255);
    let thick = Stroke::new(4.0 * k, mist);
    // Cantos de corte, com pontas arredondadas.
    for pts in [
        [(6.0, 18.0), (6.0, 6.0), (18.0, 6.0)],
        [(42.0, 30.0), (42.0, 42.0), (30.0, 42.0)],
    ] {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| pt(*x, *y)).collect();
        p.add(Shape::line(v.clone(), thick));
        for end in [v[0], v[1], v[2]] {
            p.circle_filled(end, 2.0 * k, mist);
        }
    }
    // Contorno de origem: quadrado tracejado a 45% de opacidade.
    let ghost = Stroke::new(1.6 * k, mist.gamma_multiply(0.45));
    let r = 3.0;
    let (l, t, rr, b) = (13.0, 17.0, 31.0, 35.0);
    let mut outline = Vec::new();
    for (cx, cy, a0) in [
        (rr - r, t + r, -90.0_f32),
        (rr - r, b - r, 0.0),
        (l + r, b - r, 90.0),
        (l + r, t + r, 180.0),
    ] {
        for i in 0..=6 {
            let a = (a0 + 90.0 * i as f32 / 6.0).to_radians();
            outline.push(pt(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    outline.push(outline[0]);
    p.extend(Shape::dashed_line(&outline, ghost, 2.6 * k, 2.4 * k));
    // A peça que saiu do lugar.
    p.rect_filled(
        Rect::from_min_max(pt(20.0, 9.0), pt(39.0, 28.0)),
        3.5 * k,
        violet,
    );
}
