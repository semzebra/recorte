// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Peças de interface do overlay: barra de ferramentas, popover, etiquetas, legenda e lupa.

use super::*;
use crate::i18n::{n, t};
use eframe::egui::{Align2, FontFamily, FontId, RichText, Sense, vec2};

fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn bold(size: f32) -> FontId {
    FontId::new(size, theme::bold())
}

fn panel_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(theme::panel())
        .stroke(Stroke::new(1.0, theme::panel_border()))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(8))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(120),
        })
}

/// Separador vertical fino entre grupos de botões.
fn separator(ui: &mut egui::Ui) {
    ui.add_space(5.0);
    let (r, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, theme::panel_border());
    ui.add_space(5.0);
}

fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    selected: bool,
    enabled: bool,
    tip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    let hovered = resp.hovered() && enabled;
    if selected {
        ui.painter().rect_filled(rect, 8.0, theme::accent());
    } else if hovered {
        ui.painter().rect_filled(rect, 8.0, theme::hover());
    }
    let color = if selected {
        Color32::WHITE
    } else if enabled {
        theme::text()
    } else {
        theme::disabled()
    };
    crate::icons::paint(
        ui.painter(),
        icon,
        Rect::from_center_size(rect.center(), vec2(20.0, 20.0)),
        color,
    );
    let resp = resp.on_hover_text(tip);
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Bolinha com a cor atual; abre e fecha o popover.
fn color_swatch(ui: &mut egui::Ui, color: Color32, open: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    if resp.hovered() || open {
        ui.painter().rect_filled(rect, 8.0, theme::hover());
    }
    ui.painter().circle_filled(rect.center(), 10.0, color);
    ui.painter().circle_stroke(
        rect.center(),
        12.5,
        Stroke::new(2.0, Color32::from_white_alpha(230)),
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Ícone, nome e atalho de cada ação principal possível.
fn action_info(a: Primary) -> (Icon, &'static str, &'static str) {
    match a {
        Primary::Copy => (Icon::Copy, n("Copiar"), "Ctrl+C"),
        Primary::Save => (Icon::Save, n("Salvar"), "Ctrl+S"),
        Primary::SaveAs => (Icon::SaveAs, n("Salvar como…"), "Ctrl+Shift+S"),
        Primary::Pin => (Icon::Pin, n("Fixar na tela"), "Ctrl+P"),
        Primary::OpenWith => (Icon::OpenWith, n("Abrir com…"), "Ctrl+O"),
    }
}

/// Botão em destaque da barra: a ação principal (Enter).
fn primary_button(ui: &mut egui::Ui, action: Primary) -> egui::Response {
    let (icon, label, key) = action_info(action);
    let label = t(label);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), bold(14.0), Color32::WHITE);
    let (rect, resp) =
        ui.allocate_exact_size(vec2(38.0 + galley.size().x + 44.0, 36.0), Sense::click());
    let bg = if resp.hovered() {
        theme::accent_hover()
    } else {
        theme::accent()
    };
    ui.painter().rect_filled(rect, 8.0, bg);
    crate::icons::paint(
        ui.painter(),
        icon,
        Rect::from_center_size(
            Pos2::new(rect.left() + 22.0, rect.center().y),
            vec2(18.0, 18.0),
        ),
        Color32::WHITE,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        bold(14.0),
        Color32::WHITE,
    );
    ui.painter().text(
        Pos2::new(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        "↵",
        font(13.0),
        Color32::from_white_alpha(170),
    );
    let tip = if action == Primary::Copy {
        t("Copiar e sair  (Enter ou Ctrl+C)").to_string()
    } else {
        format!("{}  ({} {key})", label, t("Enter ou"))
    };
    resp.on_hover_text(tip)
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// Tecla desenhada como um pequeno botão.
fn key_chip(painter: &egui::Painter, pos: Pos2, text: &str) -> f32 {
    let galley = painter.layout_no_wrap(
        text.to_string(),
        FontId::monospace(11.0),
        Color32::from_gray(210),
    );
    let rect = Rect::from_min_size(pos, galley.size() + vec2(14.0, 6.0));
    painter.rect_filled(rect, 5.0, Color32::from_rgb(40, 42, 54));
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, Color32::from_rgb(74, 77, 96)),
        StrokeKind::Inside,
    );
    painter.galley(pos + vec2(7.0, 3.0), galley, Color32::WHITE);
    rect.width()
}

/// Etiqueta arredondada com texto; devolve a largura.
fn pill(painter: &egui::Painter, pos: Pos2, text: String, bg: Color32, fg: Color32) -> f32 {
    let galley = painter.layout_no_wrap(text, FontId::monospace(12.0), fg);
    let rect = Rect::from_min_size(pos, galley.size() + vec2(16.0, 8.0));
    painter.rect_filled(rect, 6.0, bg);
    painter.galley(pos + vec2(8.0, 4.0), galley, fg);
    rect.width()
}

/// Rótulo de uma linha do popover, alinhado à esquerda numa coluna fixa.
fn row_label(ui: &mut egui::Ui, text: &str) {
    ui.allocate_ui_with_layout(
        vec2(74.0, 24.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(RichText::new(text).color(theme::muted()));
        },
    );
}

fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str)]) {
    crate::widgets::segmented(ui, value, items);
}

impl App {
    /// Barra de ferramentas; devolve o retângulo que ocupou.
    pub(super) fn toolbar(&mut self, ctx: &egui::Context, screen: Rect, sel: Rect) -> Rect {
        let sz = self.toolbar_size;
        let gap = 14.0;
        let mut pos = Pos2::new(sel.right() - sz.x, sel.bottom() + gap);
        if pos.y + sz.y > screen.bottom() - 4.0 {
            pos.y = sel.top() - sz.y - gap;
        }
        if pos.y < screen.top() + 4.0 {
            pos.y = (sel.bottom() - sz.y - gap).max(screen.top() + 4.0);
        }
        pos.x = pos.x.clamp(
            screen.left() + 4.0,
            (screen.right() - sz.x - 4.0).max(screen.left()),
        );

        let primary = self.cfg.after.primary;
        let (mut do_primary, mut do_save, mut do_undo, mut do_redo, mut do_settings) =
            (false, false, false, false, false);
        let mut toggle_drop = false;
        let exposed = self.exposed();
        let (mut do_cover, mut do_ignore) = (false, false);
        let mut more_rect = Rect::NOTHING;
        let dropper = self.eyedropper;
        let can_undo = !self.history.is_empty();
        let can_redo = !self.redo.is_empty();
        let show_swatch = options(self.panel_tool()).is_some_and(|o| o.color);
        let swatch_color = self.current_style().color;

        #[allow(deprecated)]
        let out = egui::Area::new(egui::Id::new("toolbar"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                panel_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                        for (i, info) in TOOLS.iter().enumerate() {
                            let tip = format!("{}  ({})", t(info.name), t(info.key_label));
                            if icon_button(ui, info.icon, self.tool == info.tool, true, &tip)
                                .clicked()
                            {
                                self.commit_text();
                                self.eyedropper = false;
                                self.tool = info.tool;
                            }
                            if i == 0 {
                                separator(ui);
                            }
                        }
                        separator(ui);
                        if show_swatch {
                            if color_swatch(ui, swatch_color, self.popover_open)
                                .on_hover_text(t("Cor e estilo"))
                                .clicked()
                            {
                                self.popover_open = !self.popover_open;
                            }
                            separator(ui);
                        }
                        toggle_drop = icon_button(
                            ui,
                            Icon::Eyedropper,
                            dropper,
                            true,
                            t("Conta-gotas: clique para copiar a cor  (C)"),
                        )
                        .clicked();
                        separator(ui);
                        do_undo =
                            icon_button(ui, Icon::Undo, false, can_undo, t("Desfazer  (Ctrl+Z)"))
                                .clicked()
                                && can_undo;
                        do_redo = icon_button(
                            ui,
                            Icon::Redo,
                            false,
                            can_redo,
                            t("Refazer  (Ctrl+Shift+Z)"),
                        )
                        .clicked()
                            && can_redo;
                        separator(ui);
                        if primary != Primary::Save {
                            do_save = icon_button(
                                ui,
                                Icon::Save,
                                false,
                                true,
                                t("Salvar arquivo  (Ctrl+S)"),
                            )
                            .clicked();
                        }
                        let more =
                            icon_button(ui, Icon::More, self.more_open, true, t("Mais ações"));
                        more_rect = more.rect;
                        if more.clicked() {
                            self.more_open = !self.more_open;
                        }
                        do_settings =
                            icon_button(ui, Icon::Settings, false, true, t("Configurações"))
                                .clicked();
                        ui.add_space(4.0);
                        do_primary = primary_button(ui, primary).clicked();
                    });
                    if !exposed.is_empty() {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.set_min_height(30.0); // texto centrado com os botões
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    t("Dados sensíveis:"),
                                    super::detect::summary(&exposed)
                                ))
                                .font(font(13.5))
                                .color(theme::text()),
                            );
                            do_cover = crate::widgets::button(ui, t("Cobrir  (T)"), true)
                                .on_hover_text(t(
                                    "Põe tarjas no que foi encontrado. Confira: a leitura pode deixar passar dados.",
                                ))
                                .clicked();
                            do_ignore = crate::widgets::button(ui, t("Ignorar"), false).clicked();
                        });
                    }
                    if let Some(m) = &self.message {
                        ui.colored_label(theme::PINK, m);
                    }
                });
            });
        let rect = out.response.rect;
        self.toolbar_size = rect.size();
        self.more_btn = more_rect;
        if do_cover {
            self.commit_text();
            self.cover_exposed();
        }
        if do_ignore {
            self.ignore_exposed();
        }
        if do_undo {
            self.undo();
        }
        if do_redo {
            self.redo_action();
        }
        if do_save {
            self.do_save(ctx);
        }
        if toggle_drop {
            self.commit_text();
            self.eyedropper = !self.eyedropper;
        }
        if do_settings {
            self.open_settings(ctx);
        }
        if do_primary {
            self.do_primary(ctx);
        }
        rect
    }

    /// Menu "Mais": as ações menos frequentes, com o atalho ao lado de cada uma.
    #[allow(deprecated)]
    pub(super) fn more_menu(&mut self, ctx: &egui::Context, screen: Rect, toolbar: Rect) {
        if !self.more_open {
            return;
        }
        // Tudo o que não é a ação principal; Salvar já tem botão próprio na barra.
        let mut items: Vec<(Option<Primary>, Icon, &str, &str)> = [
            Primary::Copy,
            Primary::SaveAs,
            Primary::Pin,
            Primary::OpenWith,
        ]
        .into_iter()
        .filter(|a| *a != self.cfg.after.primary)
        .map(|a| {
            let (icon, label, key) = action_info(a);
            (Some(a), icon, t(label), key)
        })
        .collect();
        items.push((None, Icon::FullScreen, t("Monitor inteiro"), "Ctrl+A"));
        let (w, h) = (270.0, items.len() as f32 * 34.0 + 12.0);
        let btn = self.more_btn;
        let x = (btn.right() - w).clamp(
            screen.left() + 4.0,
            (screen.right() - w - 4.0).max(screen.left()),
        );
        let below = toolbar.bottom() + 8.0;
        let y = if below + h <= screen.bottom() - 4.0 {
            below
        } else {
            (toolbar.top() - h - 8.0).max(screen.top() + 4.0)
        };
        let mut chosen = None;
        let out = egui::Area::new(egui::Id::new("more_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(x, y))
            .show(ctx, |ui| {
                panel_frame().show(ui, |ui| {
                    ui.set_width(w - 16.0);
                    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                    for (i, (_, icon, label, key)) in items.iter().enumerate() {
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(w - 16.0, 32.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(rect, 8.0, theme::hover());
                        }
                        crate::icons::paint(
                            ui.painter(),
                            *icon,
                            Rect::from_center_size(
                                Pos2::new(rect.left() + 20.0, rect.center().y),
                                vec2(18.0, 18.0),
                            ),
                            theme::text(),
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 40.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            *label,
                            font(14.0),
                            theme::text(),
                        );
                        ui.painter().text(
                            Pos2::new(rect.right() - 10.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            *key,
                            FontId::monospace(11.0),
                            theme::muted(),
                        );
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            chosen = Some(i);
                        }
                    }
                });
            });
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !out.response.rect.contains(p) && !self.more_btn.contains(p))
        });
        if chosen.is_some() || outside {
            self.more_open = false;
        }
        match chosen.map(|i| items[i].0) {
            Some(Some(Primary::Copy)) => self.do_copy(ctx),
            Some(Some(Primary::Save)) => self.do_save(ctx),
            Some(Some(Primary::SaveAs)) => self.do_save_as(ctx),
            Some(Some(Primary::Pin)) => self.do_pin(ctx),
            Some(Some(Primary::OpenWith)) => self.do_open_with(ctx),
            Some(None) => self.select_all(self.active.unwrap_or(0)),
            None => {}
        }
    }

    /// Opções da ferramenta atual (cor, tamanho, estilo, sombra), logo abaixo da barra.
    pub(super) fn popover(&mut self, ctx: &egui::Context, screen: Rect, sel: Rect, toolbar: Rect) {
        let tool = self.panel_tool();
        let Some(o) = options(tool).filter(|_| self.popover_open) else {
            return;
        };
        let editing_picked = self.tool == Tool::Select;
        let name = TOOLS
            .iter()
            .find(|i| i.tool == tool)
            .map_or("", |i| t(i.name));
        let key = TOOLS
            .iter()
            .find(|i| i.tool == tool)
            .map_or("", |i| t(i.key_label));
        let sz = self.popover_size;
        // Abaixo da barra, se couber; senão acima dela. Nunca por cima da barra.
        let toolbar_above = toolbar.center().y < sel.center().y;
        let fits = |y: f32| y >= screen.top() + 4.0 && y + sz.y <= screen.bottom() - 4.0;
        let below = toolbar.bottom() + 8.0;
        let above = toolbar.top() - sz.y - 8.0;
        let y = match (toolbar_above, fits(below), fits(above)) {
            (true, _, true) => above,
            (true, true, false) | (false, true, _) => below,
            (false, false, true) => above,
            _ => above.max(screen.top() + 4.0),
        };
        let x = toolbar.left().clamp(
            screen.left() + 4.0,
            (screen.right() - sz.x - 4.0).max(screen.left()),
        );
        let pos = Pos2::new(x, y);

        let mut picked_style = self.current_style();
        let before = picked_style;
        let st = if editing_picked {
            &mut picked_style
        } else {
            match self.styles.get_mut(&tool) {
                Some(st) => st,
                None => return,
            }
        };
        #[allow(deprecated)]
        let out = egui::Area::new(egui::Id::new("popover"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                panel_frame()
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(300.0);
                        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(name).font(bold(14.0)).color(theme::text()));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let galley = ui.painter().layout_no_wrap(
                                        key.to_string(),
                                        FontId::monospace(11.0),
                                        theme::muted(),
                                    );
                                    let (rect, _) = ui.allocate_exact_size(
                                        galley.size() + vec2(14.0, 6.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_stroke(
                                        rect,
                                        5.0,
                                        Stroke::new(1.0, theme::panel_border()),
                                        StrokeKind::Inside,
                                    );
                                    ui.painter().galley(
                                        rect.center() - galley.size() / 2.0,
                                        galley,
                                        theme::muted(),
                                    );
                                },
                            );
                        });

                        if o.color {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                                for c in theme::PALETTE {
                                    let (rect, resp) =
                                        ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                                    ui.painter().circle_filled(rect.center(), 10.0, c);
                                    if c == Color32::WHITE || c.r() < 30 {
                                        ui.painter().circle_stroke(
                                            rect.center(),
                                            10.0,
                                            Stroke::new(1.0, theme::panel_border()),
                                        );
                                    }
                                    if st.color == c {
                                        ui.painter().circle_stroke(
                                            rect.center(),
                                            12.5,
                                            Stroke::new(2.0, Color32::WHITE),
                                        );
                                    }
                                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                        st.color = c;
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.color_edit_button_srgba(&mut st.color)
                                    .on_hover_text(t("Cor personalizada"));
                                ui.label(
                                    RichText::new(format!(
                                        "#{:02X}{:02X}{:02X}",
                                        st.color.r(),
                                        st.color.g(),
                                        st.color.b()
                                    ))
                                    .monospace()
                                    .color(theme::muted()),
                                );
                            });
                            st.color = Color32::from_rgb(st.color.r(), st.color.g(), st.color.b());
                        }

                        if let Some(label) = o.size {
                            ui.horizontal(|ui| {
                                row_label(ui, t(label));
                                ui.add(
                                    egui::Slider::new(&mut st.width, 1.0..=24.0).show_value(false),
                                );
                                let shown = if o.label {
                                    text::size_for(st.width)
                                } else {
                                    st.width
                                };
                                ui.label(
                                    RichText::new(format!("{} px", shown.round()))
                                        .monospace()
                                        .color(theme::text()),
                                );
                            });
                        }

                        if o.dash {
                            ui.horizontal(|ui| {
                                row_label(ui, t("Estilo"));
                                segmented(
                                    ui,
                                    &mut st.dash,
                                    &[
                                        (Dash::Solid, t("Sólida")),
                                        (Dash::Dashed, t("Tracejada")),
                                        (Dash::Dotted, t("Pontilhada")),
                                    ],
                                );
                            });
                        }
                        if o.fill {
                            ui.horizontal(|ui| {
                                row_label(ui, t("Estilo"));
                                segmented(
                                    ui,
                                    &mut st.filled,
                                    &[(false, t("Contorno")), (true, t("Preenchido"))],
                                );
                            });
                        }
                        if o.redact {
                            ui.horizontal(|ui| {
                                row_label(ui, t("Estilo"));
                                segmented(
                                    ui,
                                    &mut st.filled,
                                    &[(true, t("Tarja")), (false, t("Pixelar"))],
                                );
                            });
                            if !st.filled {
                                ui.label(
                                    RichText::new(t(
                                        "Texto pixelado pode ser recuperado. Para dados sensíveis, use a tarja.",
                                    ))
                                    .font(font(12.5))
                                    .color(theme::muted()),
                                );
                            }
                        }
                        if o.label {
                            ui.horizontal(|ui| {
                                row_label(ui, t("Estilo"));
                                segmented(
                                    ui,
                                    &mut st.filled,
                                    &[(false, t("Texto")), (true, t("Etiqueta"))],
                                );
                            });
                        }
                        if o.shadow {
                            ui.horizontal(|ui| {
                                row_label(ui, t("Efeito"));
                                ui.checkbox(&mut st.shadow, t("Sombra"));
                            });
                        }
                    });
            });
        self.popover_size = out.response.rect.size();
        if editing_picked {
            let now = picked_style;
            if now.color != before.color
                || now.width != before.width
                || now.dash != before.dash
                || now.shadow != before.shadow
                || now.filled != before.filled
            {
                self.restyle_picked(now);
            }
        }
    }

    /// Dimensões e posição da seleção, acima do canto superior esquerdo.
    pub(super) fn badges(&self, painter: &egui::Painter, screen: Rect, sr: Rect, sel: Sel) {
        let [l, t, r, b] = sel;
        let mut y = sr.top() - 30.0;
        if y < screen.top() + 4.0 {
            y = sr.top() + 8.0;
        }
        let mut x = sr.left();
        if y > sr.top() {
            x += 8.0;
        }
        let w = pill(
            painter,
            Pos2::new(x, y),
            format!("{} × {}", (r - l).round() as i32, (b - t).round() as i32),
            theme::accent(),
            Color32::WHITE,
        );
        pill(
            painter,
            Pos2::new(x + w + 6.0, y),
            format!("x {} · y {}", l.round() as i32, t.round() as i32),
            Color32::from_rgba_unmultiplied(20, 21, 27, 230),
            Color32::from_gray(225),
        );
    }

    /// Legenda de teclas no canto inferior direito.
    pub(super) fn legend(&self, painter: &egui::Painter, screen: Rect) {
        let items = [
            ("Enter", t("copiar")),
            ("Ctrl S", t("salvar")),
            ("Ctrl Shift S", t("salvar como")),
            ("Ctrl A", t("monitor inteiro")),
            ("C", t("copiar cor")),
            (t("Espaço"), t("mover seleção")),
            ("Shift", t("manter proporção")),
            ("Esc", t("cancelar")),
        ];
        let label_font = font(13.0);
        let measure = |key: &str, label: &str| {
            let k = painter
                .layout_no_wrap(key.to_string(), FontId::monospace(11.0), Color32::WHITE)
                .size()
                .x
                + 14.0;
            let l = painter
                .layout_no_wrap(label.to_string(), label_font.clone(), Color32::WHITE)
                .size()
                .x;
            k + 6.0 + l
        };
        let gap = 18.0;
        let total: f32 = items.iter().map(|(k, l)| measure(k, l)).sum::<f32>()
            + gap * (items.len() as f32 - 1.0);
        let (x0, y) = (screen.right() - 28.0 - total, screen.bottom() - 44.0);
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x0 - 14.0, y - 8.0), vec2(total + 28.0, 36.0)),
            10.0,
            Color32::from_black_alpha(150),
        );
        let mut x = x0;
        for (k, l) in items {
            let kw = key_chip(painter, Pos2::new(x, y), k);
            let g =
                painter.layout_no_wrap(l.to_string(), label_font.clone(), Color32::from_gray(205));
            let lw = g.size().x;
            painter.galley(Pos2::new(x + kw + 6.0, y + 2.0), g, Color32::WHITE);
            x += kw + 6.0 + lw + gap;
        }
    }

    /// Instrução ou aviso no alto do monitor.
    pub(super) fn hint(&self, painter: &egui::Painter, screen: Rect, text: &str) {
        let g = painter.layout_no_wrap(text.into(), font(15.0), Color32::from_gray(235));
        let rect = Rect::from_center_size(
            Pos2::new(screen.center().x, screen.top() + 56.0),
            g.size() + vec2(36.0, 20.0),
        );
        painter.rect_filled(rect, 12.0, Color32::from_rgba_unmultiplied(24, 25, 32, 235));
        painter.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0, theme::panel_border()),
            StrokeKind::Inside,
        );
        painter.galley(rect.center() - g.size() / 2.0, g, Color32::WHITE);
    }

    /// Lupa circular com a cor do pixel sob o cursor.
    pub(super) fn loupe(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        m: usize,
        screen: Rect,
        scale: f32,
        ptr: Pos2,
    ) {
        const N: usize = 15; // células por lado
        const CELL: usize = 10; // pixels de textura por célula
        const D: usize = N * CELL;

        let img = &self.screens[m].original;
        let (iw, ih) = img.dimensions();
        let cx = (((ptr.x - screen.left()) * scale).floor() as i32).clamp(0, iw as i32 - 1);
        let cy = (((ptr.y - screen.top()) * scale).floor() as i32).clamp(0, ih as i32 - 1);

        let r = D as f32 / 2.0;
        let mut px = vec![0u8; D * D * 4];
        for oy in 0..D {
            for ox in 0..D {
                let (gx, gy) = (ox / CELL, oy / CELL);
                let (sx, sy) = (
                    cx + gx as i32 - (N / 2) as i32,
                    cy + gy as i32 - (N / 2) as i32,
                );
                let mut c = if sx >= 0 && sy >= 0 && (sx as u32) < iw && (sy as u32) < ih {
                    img.get_pixel(sx as u32, sy as u32).0
                } else {
                    [20, 21, 26, 255]
                };
                if ox % CELL == 0 || oy % CELL == 0 {
                    for ch in &mut c[..3] {
                        *ch = (*ch as f32 * 0.8) as u8;
                    }
                }
                if gx == N / 2 && gy == N / 2 {
                    let (mx, my) = (ox % CELL, oy % CELL);
                    if mx <= 1 || mx >= CELL - 2 || my <= 1 || my >= CELL - 2 {
                        c = [255, 77, 109, 255];
                    }
                }
                let d = ((ox as f32 + 0.5 - r).powi(2) + (oy as f32 + 0.5 - r).powi(2)).sqrt();
                let a = (r - d).clamp(0.0, 1.0);
                let i = (oy * D + ox) * 4;
                px[i..i + 3].copy_from_slice(&c[..3]);
                px[i + 3] = (a * 255.0) as u8;
            }
        }
        let ci = egui::ColorImage::from_rgba_unmultiplied([D, D], &px);
        let tex = match &mut self.loupe_tex {
            Some(t) => {
                t.set(ci, egui::TextureOptions::NEAREST);
                t.id()
            }
            None => {
                let t = ctx.load_texture("loupe", ci, egui::TextureOptions::NEAREST);
                let id = t.id();
                self.loupe_tex = Some(t);
                id
            }
        };

        let size = 140.0;
        let mut pos = ptr + vec2(28.0, 28.0);
        if pos.x + size > screen.right() - 8.0 {
            pos.x = ptr.x - 28.0 - size;
        }
        if pos.y + size + 34.0 > screen.bottom() - 8.0 {
            pos.y = ptr.y - 28.0 - size - 34.0;
        }
        let rect = Rect::from_min_size(pos, vec2(size, size));
        painter.circle_filled(
            rect.center(),
            size / 2.0 + 2.0,
            Color32::from_black_alpha(170),
        );
        painter.image(
            tex,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.circle_stroke(
            rect.center(),
            size / 2.0 - 1.5,
            Stroke::new(3.0, Color32::WHITE),
        );

        let c = img.get_pixel(cx as u32, cy as u32).0;
        let label = format!("#{:02X}{:02X}{:02X} · {}, {}", c[0], c[1], c[2], cx, cy);
        let g = painter.layout_no_wrap(label.clone(), FontId::monospace(12.0), Color32::WHITE);
        let w = g.size().x + 16.0;
        let sw = Rect::from_min_size(
            Pos2::new(rect.center().x - (w + 24.0) / 2.0, rect.bottom() + 10.0),
            vec2(18.0, 18.0),
        );
        painter.rect_filled(sw, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
        painter.rect_stroke(
            sw,
            4.0,
            Stroke::new(1.5, Color32::WHITE),
            StrokeKind::Outside,
        );
        pill(
            painter,
            Pos2::new(sw.right() + 6.0, rect.bottom() + 8.0),
            label,
            Color32::from_rgba_unmultiplied(20, 21, 27, 235),
            Color32::WHITE,
        );
    }
}
