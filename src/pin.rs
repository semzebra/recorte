// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Captura fixada na tela: uma janelinha sem borda, sempre por cima, que dá para arrastar
//! (botão esquerdo), ampliar (roda do mouse) e fechar (Esc, botão direito ou duplo clique).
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

struct Pin {
    img: RgbaImage,
    tex: Option<egui::TextureHandle>,
    zoom: f32,
    /// Tamanho da janela que já pedimos (para só repetir o pedido quando muda).
    asked: Option<egui::Vec2>,
}

impl Pin {
    fn logical_size(&self, ppp: f32) -> egui::Vec2 {
        egui::vec2(
            self.img.width() as f32 / ppp * self.zoom,
            self.img.height() as f32 / ppp * self.zoom,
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
        if scroll != 0.0 && !ctrl {
            self.zoom = zoom_after(self.zoom, scroll);
        }
        // O tamanho em pontos depende da escala da tela: ajusta no primeiro quadro e no zoom.
        let want = self.logical_size(ctx.pixels_per_point());
        if self.asked != Some(want) {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want));
            self.asked = Some(want);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                ui.painter().image(
                    tex_id,
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                ui.painter().rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(124, 92, 255)),
                    egui::StrokeKind::Inside,
                );
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if resp.secondary_clicked() || resp.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                resp.on_hover_cursor(egui::CursorIcon::Grab);
            });
    }
}

/// `recorte --pin ARQUIVO`. O arquivo é lido e apagado: é só um intermediário do editor.
pub fn run(path: &Path) -> eframe::Result<()> {
    let img = match image::open(path) {
        Ok(i) => i.to_rgba8(),
        Err(e) => {
            eprintln!("recorte: não consegui abrir {}: {e}", path.display());
            std::process::exit(1);
        }
    };
    let _ = std::fs::remove_file(path);
    let (w, h) = (img.width() as f32, img.height() as f32);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Recorte")
            .with_app_id("recorte-pin")
            .with_decorations(false)
            .with_always_on_top()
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
                asked: None,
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
}
