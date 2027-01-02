// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Roda o editor sem janela e grava o que apareceria, para conferir a interface sem abrir nada na
//! tela. Precisa do Tesseract:
//! `RECORTE_SNAPSHOT=/pasta cargo test --release editor_snapshot -- --ignored`

use super::App;
use crate::config::Config;
use eframe::egui::{self, Color32, Event, Key, Modifiers, TextureId};
use image::{Rgba, RgbaImage};
use std::collections::HashMap;
use std::time::Duration;

struct Headless {
    ctx: egui::Context,
    app: App,
    size: [usize; 2],
    textures: HashMap<TextureId, ([usize; 2], Vec<Color32>)>,
    time: f64,
}

impl Headless {
    fn frame(&mut self, events: Vec<Event>) -> RgbaImage {
        self.time += 0.05;
        let [w, h] = self.size;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w as f32, h as f32),
            )),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let out = self.ctx.run_ui(input, |ui| app.draw_window(ui, 0));
        let set = out.textures_delta.set.iter();
        for (id, delta) in set.flat_map(|(id, ds)| ds.iter().map(move |d| (*id, d))) {
            let egui::ImageData::Color(img) = &delta.image;
            let (size, pixels) = (img.resolution(), img.pixels());
            match (delta.pos, self.textures.get_mut(&id)) {
                (Some([x, y]), Some((ts, tex))) => {
                    for row in 0..size[1] {
                        let to = (y + row) * ts[0] + x;
                        tex[to..to + size[0]]
                            .copy_from_slice(&pixels[row * size[0]..(row + 1) * size[0]]);
                    }
                }
                _ => {
                    self.textures.insert(id, (size, pixels.to_vec()));
                }
            }
        }
        let mut canvas = vec![[0.0f32; 4]; w * h];
        for p in self.ctx.tessellate(out.shapes, out.pixels_per_point) {
            if let egui::epaint::Primitive::Mesh(mesh) = p.primitive {
                self.draw(&mut canvas, &mesh, p.clip_rect);
            }
        }
        RgbaImage::from_fn(w as u32, h as u32, |x, y| {
            let c = canvas[y as usize * w + x as usize];
            Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255])
        })
    }

    /// Triângulos com textura, em cor pré-multiplicada, como o egui faz na placa de vídeo.
    fn draw(&self, canvas: &mut [[f32; 4]], mesh: &egui::Mesh, clip: egui::Rect) {
        let [w, h] = self.size;
        let Some((ts, tex)) = self.textures.get(&mesh.texture_id) else {
            return;
        };
        for tri in mesh.indices.chunks_exact(3) {
            let v = [0, 1, 2].map(|k| mesh.vertices[tri[k] as usize]);
            let [a, b, c] = v.map(|v| v.pos);
            let area = (b - a).rot90().dot(c - a);
            if area == 0.0 {
                continue;
            }
            let bounds = egui::Rect::from_points(&[a, b, c]).intersect(clip);
            for y in
                bounds.top().max(0.0) as usize..(bounds.bottom().ceil().max(0.0) as usize).min(h)
            {
                for x in bounds.left().max(0.0) as usize
                    ..(bounds.right().ceil().max(0.0) as usize).min(w)
                {
                    let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let k = [
                        (c - b).rot90().dot(p - b) / area,
                        (a - c).rot90().dot(p - c) / area,
                        (b - a).rot90().dot(p - a) / area,
                    ];
                    if !clip.contains(p) || k.iter().any(|k| *k < 0.0) {
                        continue;
                    }
                    let mix = |f: fn(&egui::epaint::Vertex) -> f32| {
                        k[0] * f(&v[0]) + k[1] * f(&v[1]) + k[2] * f(&v[2])
                    };
                    let (u, t) = (mix(|v| v.uv.x), mix(|v| v.uv.y));
                    let tx = ((u * ts[0] as f32) as usize).min(ts[0] - 1);
                    let ty = ((t * ts[1] as f32) as usize).min(ts[1] - 1);
                    let texel = tex[ty * ts[0] + tx].to_array();
                    let color = [
                        mix(|v| v.color.r() as f32),
                        mix(|v| v.color.g() as f32),
                        mix(|v| v.color.b() as f32),
                        mix(|v| v.color.a() as f32),
                    ];
                    let src = [0, 1, 2, 3].map(|i| color[i] * texel[i] as f32 / 255.0);
                    let dst = &mut canvas[y * w + x];
                    for i in 0..4 {
                        dst[i] = src[i] + dst[i] * (1.0 - src[3] / 255.0);
                    }
                }
            }
        }
    }

    fn press(&mut self, key: Key) -> RgbaImage {
        let ev = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![ev(true), ev(false)]);
        self.frame(vec![])
    }
}

/// Tela de mentira com dados de mentira.
fn screen() -> RgbaImage {
    use crate::annot::{self, Annot, Dash, Shape};
    let lines = [
        "Cadastro do cliente",
        "Nome: Maria Exemplo",
        "CPF: 529.982.247-25",
        "Contato: maria@exemplo.com.br",
        "Telefone: (11) 98765-4321",
        "Senha: x9kk!Lm2",
        "Plano anual, renova em 12/03/2027",
    ];
    let annots: Vec<Annot> = lines
        .iter()
        .enumerate()
        .map(|(i, s)| Annot {
            shape: Shape::Text {
                pos: [300.0, 140.0 + 40.0 * i as f32],
                text: s.to_string(),
            },
            color: [40, 40, 46, 255],
            width: 2.0,
            dash: Dash::Solid,
            shadow: false,
            filled: false,
        })
        .collect();
    let bg = RgbaImage::from_pixel(1280, 720, Rgba([248, 248, 250, 255]));
    annot::render(&bg, [0, 0, 1280, 720], &annots).unwrap()
}

#[test]
#[ignore]
fn editor_snapshot() {
    let dir = std::env::var_os("RECORTE_SNAPSHOT").map(std::path::PathBuf::from);
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, vec![(screen(), None)], Config::default(), None);
    app.active = Some(0);
    app.sel = Some([260.0, 110.0, 1000.0, 470.0]);
    let mut h = Headless {
        ctx,
        app,
        size: [1280, 720],
        textures: HashMap::new(),
        time: 0.0,
    };
    let save = |img: &RgbaImage, name: &str| {
        if let Some(d) = &dir {
            img.save(d.join(name)).unwrap();
        }
    };
    for _ in 0..100 {
        h.frame(vec![]);
        if !h.app.exposed().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(h.app.exposed().len(), 4, "CPF, e-mail, telefone e senha");
    save(&h.frame(vec![]), "1-aviso.png");

    save(&h.press(Key::T), "2-coberto.png");
    assert!(h.app.exposed().is_empty());
    assert_eq!(h.app.annots.len(), 4);
    let out = h.app.export().unwrap();
    save(&out, "3-exportado.png");
    // Onde estava o CPF só resta a cor da tarja.
    let black = |x: u32, y: u32| out.get_pixel(x, y).0 == [0, 0, 0, 255];
    assert!((90..180).all(|x| black(x, 119)), "a tarja cobre o CPF");

    h.press(Key::Escape);
    save(&h.frame(vec![]), "4-esc.png");
    assert!(h.app.message.is_some());
}
