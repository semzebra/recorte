// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Captura fixada na tela: uma janela comum, com moldura, que dá para mover (barra de título),
//! redimensionar (a imagem se ajusta mantendo a proporção), ampliar (roda do mouse) e fechar
//! (botão da barra ou Esc).
//!
//! Roda como processo próprio (`recorte --pin ARQUIVO`), então sobrevive ao editor.
//! No GNOME com Wayland o sistema ignora "sempre por cima"; use o menu da janela (Alt+Espaço).

use eframe::egui;
use image::RgbaImage;
use std::path::Path;

const MIN_ZOOM: f32 = 0.15;
const MAX_ZOOM: f32 = 4.0;

/// Novo zoom depois de `scroll` (pontos de rolagem; positivo amplia), preso a [MIN, MAX].
pub fn zoom_after(zoom: f32, scroll: f32) -> f32 {
    (zoom * (scroll * 0.0025).exp()).clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Maior tamanho com a proporção de `img` que cabe em `avail`.
pub fn fit(avail: egui::Vec2, img: egui::Vec2) -> egui::Vec2 {
    if img.x <= 0.0 || img.y <= 0.0 || avail.x <= 0.0 || avail.y <= 0.0 {
        return egui::Vec2::ZERO;
    }
    img * (avail.x / img.x).min(avail.y / img.y)
}

struct Pin {
    img: RgbaImage,
    tex: Option<egui::TextureHandle>,
    /// Escala atual da imagem na janela (1.0 = tamanho original).
    zoom: f32,
    /// Já pedimos o tamanho inicial? Ele depende da escala da tela, só conhecida no 1º quadro.
    sized: bool,
}

impl Pin {
    /// Tamanho original da imagem em pontos.
    fn natural(&self, ppp: f32) -> egui::Vec2 {
        egui::vec2(
            self.img.width() as f32 / ppp,
            self.img.height() as f32 / ppp,
        )
    }
}

impl eframe::App for Pin {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let tex = self.tex.get_or_insert_with(|| {
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [self.img.width() as usize, self.img.height() as usize],
                self.img.as_raw(),
            );
            ctx.load_texture("pin", ci, egui::TextureOptions::LINEAR)
        });
        let tex_id = tex.id();

        let (esc, scroll, ctrl) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.smooth_scroll_delta.y,
                i.modifiers.command,
            )
        });
        if esc {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let natural = self.natural(ctx.pixels_per_point());
        if !self.sized {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(natural));
            self.sized = true;
        } else if scroll != 0.0 && !ctrl {
            // A roda muda o tamanho da janela, a partir do tamanho que ela tem agora.
            self.zoom = zoom_after(self.zoom, scroll);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(natural * self.zoom));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(14, 14, 18)))
            .show(ui, |ui| {
                let avail = ui.max_rect();
                let size = fit(avail.size(), natural);
                if natural.x > 0.0 && size.x > 0.0 {
                    self.zoom = size.x / natural.x;
                }
                let rect = egui::Rect::from_center_size(avail.center(), size);
                ui.painter().image(
                    tex_id,
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            });
    }
}

/// `recorte --pin ARQUIVO`. O temporário que o editor cria é apagado depois de lido; qualquer
/// outro arquivo passado na linha de comando fica intacto.
pub fn run(path: &Path) -> eframe::Result<()> {
    let img = match image::open(path) {
        Ok(i) => i.to_rgba8(),
        Err(e) => {
            eprintln!("recorte: não consegui abrir {}: {e}", path.display());
            std::process::exit(1);
        }
    };
    if crate::external::is_temp(path, "fixada") {
        let _ = std::fs::remove_file(path);
    }
    let (w, h) = (img.width() as f32, img.height() as f32);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Recorte")
            .with_app_id("recorte-pin")
            .with_always_on_top()
            .with_resizable(true)
            .with_min_inner_size([120.0, 80.0])
            .with_inner_size([w, h]),
        ..Default::default()
    };
    eframe::run_native(
        "recorte-pin",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(Pin {
                img,
                tex: None,
                zoom: 1.0,
                sized: false,
            }))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_follows_scroll_within_limits() {
        assert!(zoom_after(1.0, 40.0) > 1.0);
        assert!(zoom_after(1.0, -40.0) < 1.0);
        assert_eq!(zoom_after(1.0, 0.0), 1.0);
        assert_eq!(zoom_after(3.9, 10_000.0), MAX_ZOOM);
        assert_eq!(zoom_after(0.2, -10_000.0), MIN_ZOOM);
    }

    #[test]
    fn fit_keeps_aspect_ratio() {
        let img = egui::vec2(200.0, 100.0);
        assert_eq!(fit(egui::vec2(400.0, 400.0), img), egui::vec2(400.0, 200.0));
        assert_eq!(fit(egui::vec2(100.0, 400.0), img), egui::vec2(100.0, 50.0));
        assert_eq!(fit(egui::vec2(0.0, 400.0), img), egui::Vec2::ZERO);
    }
}
