// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Peças de interface compartilhadas (janela de configurações e painéis do editor).

use crate::theme;
use eframe::egui::{
    self, Align, Color32, FontFamily, FontId, Layout, Pos2, RichText, Sense, Stroke, StrokeKind,
    vec2,
};

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, theme::bold())
}

/// Cartão com título opcional.
pub fn card(ui: &mut egui::Ui, title: Option<&str>, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme::panel())
        .stroke(Stroke::new(1.0, theme::panel_border()))
        .corner_radius(12)
        .inner_margin(egui::Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(t) = title {
                ui.label(RichText::new(t).font(bold(15.0)).color(theme::text()));
                ui.add_space(6.0);
            }
            add(ui);
        });
}

/// Linha fina entre configurações de um cartão.
pub fn divider(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(r, 0.0, theme::panel_border().gamma_multiply(0.6));
    ui.add_space(8.0);
}

/// Uma configuração: texto (e dica) à esquerda, controle à direita.
pub fn row(ui: &mut egui::Ui, label: &str, hint: Option<&str>, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 34.0;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if hint.is_none() {
                ui.add_space(8.0); // centraliza o rótulo de uma linha ao lado de controles mais altos
            }
            ui.label(RichText::new(label).color(theme::text()));
            if let Some(h) = hint {
                ui.label(RichText::new(h).font(font(11.5)).color(theme::muted()));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), add);
    });
}

/// Interruptor liga/desliga.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let track = if *on {
        theme::accent()
    } else if theme::get().dark {
        Color32::from_rgb(58, 60, 76)
    } else {
        Color32::from_rgb(196, 199, 212)
    };
    ui.painter().rect_filled(rect, 11.0, track);
    let x = if *on {
        rect.right() - 11.0
    } else {
        rect.left() + 11.0
    };
    ui.painter()
        .circle_filled(Pos2::new(x, rect.center().y), 8.0, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Controle segmentado (uma opção por vez).
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    items: &[(T, &str)],
) -> bool {
    let mut changed = false;
    egui::Frame::NONE
        .fill(theme::input())
        .corner_radius(8)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                for (v, label) in items {
                    let selected = *value == *v;
                    let color = if selected {
                        theme::text()
                    } else {
                        theme::muted()
                    };
                    let galley = ui
                        .painter()
                        .layout_no_wrap(label.to_string(), font(12.5), color);
                    let (rect, resp) =
                        ui.allocate_exact_size(galley.size() + vec2(20.0, 10.0), Sense::click());
                    if selected {
                        ui.painter().rect_filled(rect, 6.0, theme::segment());
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 6.0, theme::hover());
                    }
                    ui.painter()
                        .galley(rect.center() - galley.size() / 2.0, galley, color);
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                        && !selected
                    {
                        *value = *v;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Igual a `segmented`, para usar dentro de `row` (layout da direita para a esquerda,
/// que inverteria a ordem das opções).
pub fn segmented_rtl<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    items: &[(T, &str)],
) -> bool {
    let reversed: Vec<(T, &str)> = items.iter().rev().copied().collect();
    segmented(ui, value, &reversed)
}

/// Lista suspensa (uma opção por vez) no estilo dos campos do tema.
pub fn dropdown<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut T,
    items: &[(T, &str)],
) -> bool {
    let mut changed = false;
    let current = items
        .iter()
        .find(|(v, _)| v == value)
        .map_or("", |(_, l)| *l);
    egui::ComboBox::from_id_salt(id)
        .selected_text(RichText::new(current).color(theme::text()))
        .width(170.0)
        .show_ui(ui, |ui| {
            for (v, label) in items {
                if ui.selectable_label(*value == *v, *label).clicked() {
                    *value = *v;
                    changed = true;
                }
            }
        });
    changed
}

/// Bolinha de cor selecionável.
pub fn swatch(ui: &mut egui::Ui, color: Color32, selected: bool, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let r = size / 2.0 - 3.0;
    ui.painter().circle_filled(rect.center(), r, color);
    let lum = 0.299 * color.r() as f32 + 0.587 * color.g() as f32 + 0.114 * color.b() as f32;
    if lum > 225.0 || lum < 30.0 {
        ui.painter()
            .circle_stroke(rect.center(), r, Stroke::new(1.0, theme::panel_border()));
    }
    if selected {
        ui.painter()
            .circle_stroke(rect.center(), r + 2.5, Stroke::new(2.0, theme::text()));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Botão de texto: o principal (cor de destaque) ou o discreto.
pub fn button(ui: &mut egui::Ui, text: &str, primary: bool) -> egui::Response {
    button_sized(ui, text, primary, false)
}

/// Botão que ocupa toda a largura disponível.
pub fn button_wide(ui: &mut egui::Ui, text: &str) -> egui::Response {
    button_sized(ui, text, false, true)
}

fn button_sized(ui: &mut egui::Ui, text: &str, primary: bool, wide: bool) -> egui::Response {
    let color = if primary {
        Color32::WHITE
    } else {
        theme::text()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font(13.0), color);
    let mut size = galley.size() + vec2(28.0, 14.0);
    if wide {
        size.x = ui.available_width();
    }
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = match (primary, resp.hovered()) {
        (true, true) => theme::accent_hover(),
        (true, false) => theme::accent(),
        (false, true) => theme::hover(),
        (false, false) => theme::input(),
    };
    ui.painter().rect_filled(rect, 8.0, bg);
    if !primary {
        ui.painter().rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, theme::panel_border()),
            StrokeKind::Inside,
        );
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Etiqueta clicável com fonte monoespaçada (como `{data}`).
pub fn chip(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_string(), FontId::monospace(12.0), theme::text());
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(18.0, 10.0), Sense::click());
    let bg = if resp.hovered() {
        theme::hover()
    } else {
        theme::input()
    };
    ui.painter().rect_filled(rect, 6.0, bg);
    ui.painter().rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, theme::panel_border()),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, theme::text());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Tecla desenhada como um pequeno botão (só para exibir).
pub fn key_cap(ui: &mut egui::Ui, text: &str) {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_string(), FontId::monospace(11.5), theme::text());
    let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(16.0, 8.0), Sense::hover());
    ui.painter().rect_filled(rect, 6.0, theme::input());
    ui.painter().rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, theme::panel_border()),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, theme::text());
}

/// Campo de texto de uma linha com o visual do tema.
pub fn text_field(ui: &mut egui::Ui, text: &mut String, width: f32) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .font(FontId::monospace(12.5))
            .desired_width(width)
            .margin(vec2(10.0, 8.0)),
    )
}
