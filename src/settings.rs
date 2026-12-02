// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Janela de configurações (`recorte --settings`). Salva sozinha a cada alteração.

use crate::annot::Dash;
use crate::config::{self, Config, Format, STYLED_TOOLS, ThemeMode};
use crate::files;
use crate::icons::{self, Icon};
use crate::shortcut::{self, Slot};
use crate::theme::{self, Palette};
use crate::tools::{info, options};
use crate::widgets::{self, bold, font};
use eframe::egui::{
    self, Align, Align2, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, vec2,
};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Shortcuts,
    Tools,
    Appearance,
    Files,
    Advanced,
}

const PAGES: [(Page, Icon, &str); 6] = [
    (Page::General, Icon::Sliders, "Geral"),
    (Page::Shortcuts, Icon::Keyboard, "Atalhos de teclado"),
    (Page::Tools, Icon::Pen, "Ferramentas"),
    (Page::Appearance, Icon::Contrast, "Aparência"),
    (Page::Files, Icon::Folder, "Arquivos"),
    (Page::Advanced, Icon::Code, "Avançado"),
];

const REPO_URL: &str = "https://github.com/valdecirdev/recorte";

/// Atalhos globais sugeridos (formato do GNOME).
const PRESETS: [&str; 6] = [
    "Print",
    "<Shift>Print",
    "<Control>Print",
    "<Control><Shift>s",
    "<Control><Alt>s",
    "<Super><Shift>s",
];

const EDITOR_KEYS: [(&str, &str); 10] = [
    ("Enter  ·  Ctrl+C", "Copiar e sair"),
    ("Ctrl+S", "Salvar em arquivo"),
    ("Ctrl+Z", "Desfazer"),
    ("Ctrl+Shift+Z  ·  Ctrl+Y", "Refazer"),
    ("Esc", "Cancelar"),
    ("1 … 0", "Escolher a ferramenta"),
    ("M", "Mover elementos (e a seleção)"),
    ("Delete", "Apagar o elemento escolhido"),
    ("Espaço (ao arrastar)", "Mover a seleção inteira"),
    ("Shift (ao arrastar)", "Manter proporção ou ângulos de 45°"),
];

pub fn run() -> eframe::Result<()> {
    let cfg = config::load();
    theme::set(Palette::from_config(&cfg.appearance));
    let demo = std::env::var_os("RECORTE_DEMO").is_some();

    let mut vp = egui::ViewportBuilder::default()
        .with_title("Recorte — Configurações")
        .with_app_id("recorte")
        .with_inner_size([1080.0, 740.0])
        .with_min_inner_size([880.0, 560.0]);
    if demo {
        vp = vp
            .with_decorations(false)
            .with_fullscreen(true)
            .with_monitor(0);
    }
    eframe::run_native(
        "Recorte — Configurações",
        eframe::NativeOptions {
            viewport: vp,
            ..Default::default()
        },
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let mut s = Settings::new(cfg);
            s.page = match std::env::var("RECORTE_PAGE").as_deref() {
                Ok("shortcuts") => Page::Shortcuts,
                Ok("tools") => Page::Tools,
                Ok("appearance") => Page::Appearance,
                Ok("files") => Page::Files,
                Ok("advanced") => Page::Advanced,
                _ => Page::General,
            };
            Ok(Box::new(s))
        }),
    )
}

struct Settings {
    cfg: Config,
    page: Page,
    picking: Option<Receiver<Option<PathBuf>>>,
    /// Atalho atual de cada vaga (região, tela inteira, atraso).
    slots: [Option<String>; 3],
    accel_text: [String; 3],
    /// (deu certo?, mensagem) da última troca de atalho.
    shortcut_status: [Option<(bool, String)>; 3],
    confirm_reset: bool,
    save_error: Option<String>,
}

impl Settings {
    fn new(cfg: Config) -> Self {
        let gnome = shortcut::available();
        Self {
            cfg,
            page: Page::General,
            picking: None,
            slots: Slot::ALL.map(|s| if gnome { shortcut::current(s) } else { None }),
            accel_text: Default::default(),
            shortcut_status: Default::default(),
            confirm_reset: false,
            save_error: None,
        }
    }

    fn poll_picker(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.picking else { return };
        match rx.try_recv() {
            Ok(path) => {
                if let Some(p) = path {
                    self.cfg.files.dir = shorten_home(&p);
                }
                self.picking = None;
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100))
            }
            Err(TryRecvError::Disconnected) => self.picking = None,
        }
    }

    fn on_change(&mut self, ctx: &egui::Context, before: &Config) {
        self.save_error = config::save(&self.cfg).err();
        if before.appearance.theme != self.cfg.appearance.theme
            || before.appearance.accent != self.cfg.appearance.accent
        {
            theme::set(Palette::from_config(&self.cfg.appearance));
            theme::apply_style(ctx);
        }
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
            ui.painter().rect_filled(rect, 10.0, theme::accent());
            let st = Stroke::new(2.2, Color32::WHITE);
            let (l, t, r, b, n) = (
                rect.left() + 10.0,
                rect.top() + 10.0,
                rect.right() - 10.0,
                rect.bottom() - 10.0,
                6.0,
            );
            for (cx, cy, dx, dy) in [
                (l, t, 1.0, 1.0),
                (r, t, -1.0, 1.0),
                (l, b, 1.0, -1.0),
                (r, b, -1.0, -1.0),
            ] {
                ui.painter()
                    .line_segment([Pos2::new(cx, cy), Pos2::new(cx + dx * n, cy)], st);
                ui.painter()
                    .line_segment([Pos2::new(cx, cy), Pos2::new(cx, cy + dy * n)], st);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new("Recorte")
                        .font(bold(16.0))
                        .color(theme::text()),
                );
                ui.label(
                    RichText::new(format!("v{} · Configurações", env!("CARGO_PKG_VERSION")))
                        .font(font(11.5))
                        .color(theme::muted()),
                );
            });
        });
        ui.add_space(20.0);

        ui.spacing_mut().item_spacing.y = 4.0;
        for (page, icon, label) in PAGES {
            let (rect, resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            let selected = self.page == page;
            if selected {
                ui.painter()
                    .rect_filled(rect, 10.0, theme::accent().gamma_multiply(0.22));
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, 10.0, theme::hover());
            }
            let (ic, tc) = if selected {
                (theme::accent_hover(), theme::text())
            } else {
                (theme::muted(), theme::text().gamma_multiply(0.85))
            };
            icons::paint(
                ui.painter(),
                icon,
                Rect::from_center_size(
                    Pos2::new(rect.left() + 22.0, rect.center().y),
                    vec2(18.0, 18.0),
                ),
                ic,
            );
            ui.painter().text(
                Pos2::new(rect.left() + 44.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                if selected { bold(14.0) } else { font(14.0) },
                tc,
            );
            if resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.page = page;
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let mut close = false;
            egui::Frame::NONE
                .fill(theme::panel())
                .stroke(Stroke::new(1.0, theme::panel_border()))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match &self.save_error {
                        Some(e) => ui.label(
                            RichText::new(format!("Não consegui salvar: {e}"))
                                .font(font(12.0))
                                .color(theme::PINK),
                        ),
                        None => ui.label(
                            RichText::new("As alterações são salvas automaticamente.")
                                .font(font(12.0))
                                .color(theme::muted()),
                        ),
                    };
                });
            ui.add_space(8.0);
            if widgets::button(ui, "Fechar  (Esc)", false).clicked() {
                close = true;
            }
            if close {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (title, subtitle) = match self.page {
            Page::General => (
                "Geral",
                "O que acontece quando você captura e como o editor se comporta.",
            ),
            Page::Shortcuts => (
                "Atalhos de teclado",
                "O atalho que abre o Recorte e as teclas do editor.",
            ),
            Page::Tools => (
                "Ferramentas",
                "Cor, espessura e estilo com que cada ferramenta começa.",
            ),
            Page::Appearance => ("Aparência", "Tema, cor de destaque e o visual da seleção."),
            Page::Files => (
                "Arquivos",
                "Onde os arquivos ficam, como se chamam e em que formato.",
            ),
            Page::Advanced => ("Avançado", "Manutenção e informações do aplicativo."),
        };
        ui.label(RichText::new(title).font(bold(26.0)).color(theme::text()));
        ui.label(RichText::new(subtitle).color(theme::muted()));
        ui.add_space(18.0);

        match self.page {
            Page::General => self.general(ui),
            Page::Shortcuts => self.shortcuts(ui),
            Page::Tools => self.tools(ui),
            Page::Appearance => self.appearance(ui),
            Page::Files => self.files(ui, ctx),
            Page::Advanced => self.advanced(ui),
        }
        ui.add_space(24.0);
    }

    fn general(&mut self, ui: &mut egui::Ui) {
        let cfg = &mut self.cfg;
        let dir = cfg.files.resolved_dir().display().to_string();
        widgets::card(ui, Some("Depois de capturar"), |ui| {
            widgets::row(
                ui,
                "Copiar para a área de transferência",
                Some("Ao confirmar com Enter ou com o botão Copiar"),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.copy);
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                "Salvar arquivo automaticamente",
                Some(&format!("Grava em {dir} ao confirmar")),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.save);
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                "Abrir o editor de anotações",
                Some("Desligado: copia e sai assim que você solta a seleção"),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.open_editor);
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                "Notificação com prévia e ações rápidas",
                Some("Botões para abrir a pasta ou salvar, logo depois de capturar"),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.notify);
                },
            );
            widgets::divider(ui);
            let notify_on = cfg.after.notify;
            widgets::row(
                ui,
                "Miniatura na notificação",
                Some("Desligue se não quiser que a imagem apareça na tela"),
                |ui| {
                    ui.add_enabled_ui(notify_on, |ui| {
                        widgets::toggle(ui, &mut cfg.after.notify_preview);
                    });
                },
            );
            if !cfg.after.copy && !cfg.after.save {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "Nenhuma ação ligada: o Recorte vai copiar para a área de transferência.",
                    )
                    .font(font(12.0))
                    .color(theme::ORANGE),
                );
            }
        });
        ui.add_space(14.0);
        widgets::card(ui, Some("Captura"), |ui| {
            widgets::row(
                ui,
                "Atraso antes de capturar",
                Some("Vale para toda captura (Print, tela inteira). 0 = capturar na hora"),
                |ui| {
                    let shown = if cfg.capture.delay == 0 {
                        "Sem atraso".to_string()
                    } else {
                        format!("{} s", cfg.capture.delay)
                    };
                    ui.label(RichText::new(shown).monospace().color(theme::text()));
                    let mut d = cfg.capture.delay as f32;
                    if ui
                        .add(
                            egui::Slider::new(&mut d, 0.0..=10.0)
                                .step_by(1.0)
                                .show_value(false),
                        )
                        .changed()
                    {
                        cfg.capture.delay = d.round() as u8;
                    }
                },
            );
        });
        ui.add_space(14.0);
        widgets::card(ui, Some("Sobre"), |ui| {
            ui.label(
                RichText::new(format!("Recorte {}", env!("CARGO_PKG_VERSION")))
                    .color(theme::text()),
            );
            ui.label(
                RichText::new("Captura de tela leve, sem processo em segundo plano.")
                    .color(theme::muted()),
            );
        });
    }

    fn shortcuts(&mut self, ui: &mut egui::Ui) {
        if shortcut::available() {
            for (i, slot) in Slot::ALL.into_iter().enumerate() {
                if i > 0 {
                    ui.add_space(14.0);
                }
                self.slot_card(ui, i, slot);
            }
        } else {
            widgets::card(ui, Some("Atalhos para capturar"), |ui| {
                ui.label(
                    RichText::new("Só dá para configurar os atalhos globais automaticamente no GNOME. Em outros ambientes, associe teclas aos comandos «recorte», «recorte --fullscreen» e «recorte --delay» nas configurações do seu sistema.")
                        .color(theme::muted()),
                );
            });
        }
        ui.add_space(14.0);
        widgets::card(ui, Some("Dentro do editor"), |ui| {
            egui::Grid::new("editor_keys")
                .num_columns(2)
                .spacing([28.0, 10.0])
                .show(ui, |ui| {
                    for (keys, what) in EDITOR_KEYS {
                        widgets::key_cap(ui, keys);
                        ui.label(RichText::new(what).color(theme::text()));
                        ui.end_row();
                    }
                });
        });
    }

    /// Cartão de um atalho global (região, tela inteira ou atraso).
    fn slot_card(&mut self, ui: &mut egui::Ui, i: usize, slot: Slot) {
        let mut apply: Option<String> = None;
        let mut remove = false;
        widgets::card(ui, Some(slot.title()), |ui| {
            ui.label(
                RichText::new(slot.description())
                    .font(font(12.5))
                    .color(theme::muted()),
            );
            ui.add_space(8.0);
            widgets::row(ui, "Atalho atual", None, |ui| match &self.slots[i] {
                Some(a) => {
                    for part in shortcut::pretty(a)
                        .split(" + ")
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                    {
                        widgets::key_cap(ui, part);
                    }
                }
                None => {
                    ui.label(RichText::new("Não configurado").color(theme::muted()));
                }
            });
            if self.slots[i].is_none() {
                ui.add_space(4.0);
                let label = format!("Usar a sugestão: {}", shortcut::pretty(slot.suggested()));
                if widgets::button(ui, &label, true).clicked() {
                    apply = Some(slot.suggested().to_string());
                }
            }
            widgets::divider(ui);
            ui.horizontal_wrapped(|ui| {
                for p in PRESETS {
                    let selected = self.slots[i].as_deref() == Some(p);
                    if widgets::button(ui, &shortcut::pretty(p), selected).clicked() && !selected {
                        apply = Some(p.to_string());
                    }
                }
            });
            ui.add_space(6.0);
            widgets::row(ui, "Personalizado", Some("Ex.: <Control><Alt>s"), |ui| {
                if widgets::button(ui, "Aplicar", false).clicked()
                    && !self.accel_text[i].trim().is_empty()
                {
                    apply = Some(self.accel_text[i].trim().to_string());
                }
                widgets::text_field(ui, &mut self.accel_text[i], 200.0);
            });
            if slot != Slot::Region && self.slots[i].is_some() {
                ui.add_space(4.0);
                if widgets::button(ui, "Remover atalho", false).clicked() {
                    remove = true;
                }
            }
            if let Some((ok, msg)) = &self.shortcut_status[i] {
                ui.add_space(6.0);
                ui.label(RichText::new(msg).font(font(12.5)).color(if *ok {
                    theme::TEAL
                } else {
                    theme::PINK
                }));
            }
        });
        if let Some(a) = apply {
            self.shortcut_status[i] = Some(match shortcut::set(slot, &a) {
                Ok(()) => (
                    true,
                    format!("Atalho alterado para {}.", shortcut::pretty(&a)),
                ),
                Err(e) => (false, format!("Não foi possível alterar: {e}")),
            });
            self.refresh_slots();
        }
        if remove {
            self.shortcut_status[i] = Some(match shortcut::remove(slot) {
                Ok(()) => (true, "Atalho removido.".to_string()),
                Err(e) => (false, format!("Não foi possível remover: {e}")),
            });
            self.refresh_slots();
        }
    }

    fn refresh_slots(&mut self) {
        self.slots = Slot::ALL.map(shortcut::current);
    }

    fn tools(&mut self, ui: &mut egui::Ui) {
        for (i, tool) in STYLED_TOOLS.into_iter().enumerate() {
            if i > 0 {
                ui.add_space(12.0);
            }
            let Some(opts) = options(tool) else { continue };
            let meta = info(tool);
            let Some(tc) = self.cfg.tool_mut(tool) else {
                continue;
            };
            widgets::card(ui, None, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    icons::paint(ui.painter(), meta.icon, r, theme::accent_hover());
                    ui.label(
                        RichText::new(meta.name)
                            .font(bold(15.0))
                            .color(theme::text()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let cur = config::parse_hex(&tc.color)
                            .map_or(theme::PINK, |c| Color32::from_rgb(c[0], c[1], c[2]));
                        let mut picked = cur;
                        if ui
                            .color_edit_button_srgba(&mut picked)
                            .on_hover_text("Cor personalizada")
                            .changed()
                        {
                            tc.color = config::to_hex([picked.r(), picked.g(), picked.b()]);
                        }
                        for c in theme::PALETTE.iter().rev() {
                            if widgets::swatch(ui, *c, *c == cur, 26.0).clicked() {
                                tc.color = config::to_hex([c.r(), c.g(), c.b()]);
                            }
                        }
                    });
                });
                if opts.size.is_none() && !opts.dash && !opts.label && !opts.shadow {
                    return;
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(16.0, 10.0);
                    if let Some(label) = opts.size {
                        ui.label(RichText::new(label).color(theme::muted()));
                        ui.add(egui::Slider::new(&mut tc.width, 1.0..=24.0).show_value(false));
                        ui.label(
                            RichText::new(format!("{}", tc.width.round()))
                                .monospace()
                                .color(theme::text()),
                        );
                    }
                    if opts.dash {
                        widgets::segmented(
                            ui,
                            &mut tc.dash,
                            &[
                                (Dash::Solid, "Sólida"),
                                (Dash::Dashed, "Tracejada"),
                                (Dash::Dotted, "Pontilhada"),
                            ],
                        );
                    }
                    if opts.label {
                        widgets::segmented(
                            ui,
                            &mut tc.filled,
                            &[(false, "Texto"), (true, "Etiqueta")],
                        );
                    }
                    if opts.shadow {
                        ui.label(RichText::new("Sombra").color(theme::muted()));
                        widgets::toggle(ui, &mut tc.shadow);
                    }
                });
            });
        }
    }

    fn appearance(&mut self, ui: &mut egui::Ui) {
        let a = &mut self.cfg.appearance;
        widgets::card(ui, Some("Tema e cores"), |ui| {
            widgets::row(
                ui,
                "Tema",
                Some("Sistema segue a preferência do GNOME"),
                |ui| {
                    widgets::segmented_rtl(
                        ui,
                        &mut a.theme,
                        &[
                            (ThemeMode::System, "Sistema"),
                            (ThemeMode::Dark, "Escuro"),
                            (ThemeMode::Light, "Claro"),
                        ],
                    );
                },
            );
            widgets::divider(ui);
            widgets::row(ui, "Cor de destaque", None, |ui| {
                let cur = config::parse_hex(&a.accent)
                    .map_or(theme::PURPLE, |c| Color32::from_rgb(c[0], c[1], c[2]));
                for c in theme::ACCENTS.iter().rev() {
                    if widgets::swatch(ui, *c, *c == cur, 28.0).clicked() {
                        a.accent = config::to_hex([c.r(), c.g(), c.b()]);
                    }
                }
            });
        });
        ui.add_space(14.0);
        widgets::card(ui, Some("Seleção"), |ui| {
            widgets::row(ui, "Escurecer fora da seleção", None, |ui| {
                ui.label(
                    RichText::new(format!("{}%", a.dim))
                        .monospace()
                        .color(theme::text()),
                );
                let mut d = a.dim as f32;
                if ui
                    .add(egui::Slider::new(&mut d, 0.0..=90.0).show_value(false))
                    .changed()
                {
                    a.dim = d.round() as u8;
                }
            });
            widgets::divider(ui);
            widgets::row(
                ui,
                "Lupa de pixels com cor (hex)",
                Some("Aparece enquanto você escolhe a região"),
                |ui| {
                    widgets::toggle(ui, &mut a.magnifier);
                },
            );
            widgets::divider(ui);
            widgets::row(ui, "Mostrar dimensões e coordenadas", None, |ui| {
                widgets::toggle(ui, &mut a.show_dimensions);
            });
        });
    }

    fn files(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Self { cfg, picking, .. } = self;
        let default_dir = Config::default().files.resolved_dir().display().to_string();
        let preview = format!(
            "{}.{}",
            files::preview(&cfg.files).trim_end_matches(&format!(".{}", cfg.files.format.ext())),
            cfg.files.format.ext()
        );
        let mut open_picker = false;
        widgets::card(ui, Some("Arquivos"), |ui| {
            ui.columns(2, |cols| {
                cols[0].label(
                    RichText::new("Pasta de destino")
                        .font(font(12.0))
                        .color(theme::muted()),
                );
                cols[0].horizontal(|ui| {
                    let w = (ui.available_width() - 110.0).max(120.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut cfg.files.dir)
                            .font(egui::FontId::monospace(12.5))
                            .hint_text(&default_dir)
                            .desired_width(w)
                            .margin(vec2(10.0, 8.0)),
                    );
                    if widgets::button(
                        ui,
                        if picking.is_some() {
                            "Aguarde…"
                        } else {
                            "Alterar…"
                        },
                        false,
                    )
                    .clicked()
                        && picking.is_none()
                    {
                        open_picker = true;
                    }
                });
                cols[0].add_space(4.0);
                let mut m = cfg.files.month_folders;
                cols[0].horizontal(|ui| {
                    widgets::toggle(ui, &mut m);
                    ui.label(RichText::new("Criar subpastas por mês").color(theme::text()));
                });
                cfg.files.month_folders = m;

                cols[1].label(
                    RichText::new("Nome do arquivo")
                        .font(font(12.0))
                        .color(theme::muted()),
                );
                let w = cols[1].available_width() - 6.0;
                widgets::text_field(&mut cols[1], &mut cfg.files.name, w);
                cols[1].add_space(4.0);
                cols[1].horizontal(|ui| {
                    for tok in ["{data}", "{hora}", "{contador}"] {
                        if widgets::chip(ui, tok).clicked() {
                            cfg.files.name.push_str(tok);
                        }
                    }
                });
                cols[1].add_space(4.0);
                cols[1].label(
                    RichText::new(format!("Prévia: {preview}"))
                        .font(egui::FontId::monospace(11.5))
                        .color(theme::muted()),
                );
            });
            ui.add_space(10.0);
            widgets::divider(ui);
            widgets::row(ui, "Formato", None, |ui| {
                widgets::segmented_rtl(
                    ui,
                    &mut cfg.files.format,
                    &[
                        (Format::Png, "PNG"),
                        (Format::Jpg, "JPG"),
                        (Format::Webp, "WebP"),
                    ],
                );
            });
            let jpg = cfg.files.format == Format::Jpg;
            ui.add_space(6.0);
            widgets::row(
                ui,
                "Qualidade",
                Some(if jpg {
                    "Menor número, arquivo menor e mais borrado"
                } else {
                    "PNG e WebP são sem perdas: não usam qualidade"
                }),
                |ui| {
                    ui.label(
                        RichText::new(format!("{}%", cfg.files.quality))
                            .monospace()
                            .color(if jpg {
                                theme::text()
                            } else {
                                theme::disabled()
                            }),
                    );
                    let mut q = cfg.files.quality as f32;
                    if ui
                        .add_enabled(
                            jpg,
                            egui::Slider::new(&mut q, 1.0..=100.0).show_value(false),
                        )
                        .changed()
                    {
                        cfg.files.quality = q.round() as u8;
                    }
                },
            );
        });
        if open_picker {
            let (tx, rx) = channel();
            *picking = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(pick_folder());
            });
            ctx.request_repaint();
        }
    }

    fn advanced(&mut self, ui: &mut egui::Ui) {
        let path = config::path();
        widgets::card(ui, Some("Manutenção"), |ui| {
            widgets::row(
                ui,
                "Restaurar padrões",
                Some("Volta todas as configurações ao original"),
                |ui| {
                    if self.confirm_reset {
                        if widgets::button(ui, "Cancelar", false).clicked() {
                            self.confirm_reset = false;
                        }
                        if widgets::button(ui, "Confirmar", true).clicked() {
                            self.cfg = Config::default();
                            self.confirm_reset = false;
                        }
                    } else if widgets::button(ui, "Restaurar…", false).clicked() {
                        self.confirm_reset = true;
                    }
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                "Arquivo de configuração",
                Some(
                    &path
                        .as_ref()
                        .map_or("indisponível".into(), |p| p.display().to_string()),
                ),
                |ui| {
                    if widgets::button(ui, "Abrir pasta", false).clicked() {
                        if let Some(dir) = path.as_ref().and_then(|p| p.parent()) {
                            let _ = std::fs::create_dir_all(dir);
                            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
                        }
                    }
                },
            );
        });
        ui.add_space(14.0);
        widgets::card(ui, Some("Sobre"), |ui| {
            ui.label(
                RichText::new(format!("Recorte {}", env!("CARGO_PKG_VERSION")))
                    .color(theme::text()),
            );
            ui.label(RichText::new("Software livre, licença GPL-3.0-or-later. Fonte Inter, licença SIL Open Font License 1.1.").color(theme::muted()));
            ui.add_space(6.0);
            if widgets::button(ui, "Página do projeto", false).clicked() {
                let _ = std::process::Command::new("xdg-open").arg(REPO_URL).spawn();
            }
        });
    }
}

impl eframe::App for Settings {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_picker(&ctx);
        // Esc (fora de um campo de texto), Ctrl+W e Ctrl+Q fecham a janela.
        let typing = ctx.memory(|m| m.focused().is_some());
        let quit = ctx.input(|i| {
            (!typing && i.key_pressed(egui::Key::Escape))
                || (i.modifiers.command
                    && (i.key_pressed(egui::Key::W) || i.key_pressed(egui::Key::Q)))
        });
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let before = self.cfg.clone();

        egui::Panel::left("nav")
            .exact_size(236.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(theme::input())
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ui, |ui| self.nav(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::bg())
                    .inner_margin(egui::Margin::symmetric(36, 30)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // set_max_width fixa a largura (não só limita): usar o menor entre o disponível e 860.
                        let w = ui.available_width().min(860.0);
                        ui.set_max_width(w);
                        self.page_ui(ui, &ctx);
                    });
            });

        if self.cfg != before {
            self.on_change(&ctx, &before);
        }
    }
}

fn shorten_home(p: &std::path::Path) -> String {
    match dirs::home_dir().and_then(|h| p.strip_prefix(&h).ok().map(|r| r.to_path_buf())) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => p.display().to_string(),
    }
}

/// Seletor de pasta do sistema (portal), bloqueante: rode numa thread.
#[cfg(target_os = "linux")]
fn pick_folder() -> Option<PathBuf> {
    use ashpd::desktop::file_chooser::SelectedFiles;
    let resp = pollster::block_on(async {
        SelectedFiles::open_file()
            .title("Pasta de destino")
            .directory(true)
            .modal(true)
            .send()
            .await?
            .response()
    })
    .ok()?;
    let uri = resp.uris().first()?.to_string();
    url::Url::parse(&uri).ok()?.to_file_path().ok()
}

#[cfg(not(target_os = "linux"))]
fn pick_folder() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_is_shortened() {
        let home = dirs::home_dir().unwrap();
        assert_eq!(shorten_home(&home.join("Fotos/Telas")), "~/Fotos/Telas");
        assert_eq!(shorten_home(&home), "~");
        assert_eq!(
            shorten_home(std::path::Path::new("/mnt/disco")),
            "/mnt/disco"
        );
    }

    #[test]
    fn every_page_is_reachable_from_the_nav() {
        for want in [
            Page::General,
            Page::Shortcuts,
            Page::Tools,
            Page::Appearance,
            Page::Files,
            Page::Advanced,
        ] {
            assert!(PAGES.iter().any(|(p, _, _)| *p == want));
        }
    }

    #[test]
    fn editor_key_list_is_not_empty_and_unique() {
        for (i, (k, _)) in EDITOR_KEYS.iter().enumerate() {
            assert!(EDITOR_KEYS.iter().skip(i + 1).all(|(o, _)| o != k), "{k}");
        }
    }
}
