// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Janela de configurações (`recorte --settings`). Salva sozinha a cada alteração.

use crate::annot::Dash;
use crate::config::{self, Config, Format, Primary, STYLED_TOOLS, ThemeMode};
use crate::files;
use crate::i18n::{Language, n, t, tf};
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
    About,
}

const PAGES: [(Page, Icon, &str); 7] = [
    (Page::General, Icon::Sliders, n("Geral")),
    (Page::Shortcuts, Icon::Keyboard, n("Atalhos de teclado")),
    (Page::Tools, Icon::Pen, n("Ferramentas")),
    (Page::Appearance, Icon::Contrast, n("Aparência")),
    (Page::Files, Icon::Folder, n("Arquivos")),
    (Page::Advanced, Icon::Code, n("Avançado")),
    (Page::About, Icon::Info, n("Sobre")),
];

const REPO_URL: &str = "https://github.com/semzebra/recorte";
const SITE_URL: &str = "https://recorte.semzebra.com.br";
const SEMZEBRA_URL: &str = "https://semzebra.com.br";
const ISSUES_URL: &str = "https://github.com/semzebra/recorte/issues";
const RELEASES_URL: &str = "https://github.com/semzebra/recorte/releases";
const LICENSE_URL: &str = "https://www.gnu.org/licenses/gpl-3.0.html";
const THIRD_PARTY_URL: &str =
    "https://github.com/semzebra/recorte/blob/main/THIRD_PARTY_LICENSES.txt";

fn open_url(url: &str) {
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

/// Atalhos globais sugeridos (formato do GNOME).
const PRESETS: [&str; 6] = [
    "Print",
    "<Shift>Print",
    "<Control>Print",
    "<Control><Shift>s",
    "<Control><Alt>s",
    "<Super><Shift>s",
];

const EDITOR_KEYS: [(&str, &str); 18] = [
    ("Enter", n("Ação principal (escolhida em Geral)")),
    ("Ctrl+C", n("Copiar e sair")),
    ("C", n("Copiar cor sob o cursor")),
    ("T", n("Cobrir os dados sensíveis encontrados")),
    ("Ctrl+A", n("Selecionar o monitor inteiro")),
    ("Ctrl+S", n("Salvar em arquivo")),
    ("Ctrl+Shift+S", n("Salvar como…")),
    ("Ctrl+P", n("Fixar a captura na tela")),
    ("Ctrl+O", n("Abrir em outro programa")),
    ("Ctrl+Z", n("Desfazer")),
    ("Ctrl+Shift+Z  ·  Ctrl+Y", n("Refazer")),
    ("Esc", n("Cancelar")),
    ("1 … 0", n("Escolher a ferramenta")),
    ("M", n("Mover elementos (e a seleção)")),
    ("Delete", n("Apagar o elemento escolhido")),
    (
        n("Elemento escolhido"),
        n("Arraste as alças para redimensionar; cor e estilo no painel"),
    ),
    (n("Espaço (ao arrastar)"), n("Mover a seleção inteira")),
    (
        n("Shift (ao arrastar)"),
        n("Manter proporção ou ângulos de 45°"),
    ),
];

pub fn run() -> eframe::Result<()> {
    let cfg = config::load();
    theme::set(Palette::from_config(&cfg.appearance));
    let demo = std::env::var_os("RECORTE_DEMO").is_some();

    let mut vp = egui::ViewportBuilder::default()
        .with_title(t("Recorte — Configurações"))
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
        t("Recorte — Configurações"),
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
                Ok("about") => Page::About,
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
            ui.painter()
                .rect_filled(rect, 11.0, Color32::from_rgb(23, 23, 28));
            ui.painter().rect_stroke(
                rect,
                11.0,
                Stroke::new(1.0, Color32::from_rgb(42, 42, 51)),
                egui::StrokeKind::Inside,
            );
            icons::logo(ui.painter(), rect.shrink(6.0));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new("Recorte")
                        .font(bold(16.0))
                        .color(theme::text()),
                );
                ui.label(
                    RichText::new(format!(
                        "v{} · {}",
                        env!("CARGO_PKG_VERSION"),
                        crate::i18n::t("Configurações")
                    ))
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
                t(label),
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
            if widgets::button_wide(ui, t("Fechar  (Esc)")).clicked() {
                close = true;
            }
            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(theme::panel())
                .stroke(Stroke::new(1.0, theme::panel_border()))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match &self.save_error {
                        Some(e) => ui.label(
                            RichText::new(tf("Não consegui salvar: {e}", &[("e", &e.to_string())]))
                                .font(font(12.0))
                                .color(theme::PINK),
                        ),
                        None => ui.label(
                            RichText::new(t("As alterações são salvas automaticamente."))
                                .font(font(12.0))
                                .color(theme::muted()),
                        ),
                    };
                });
            if close {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (title, subtitle) = match self.page {
            Page::General => (
                t("Geral"),
                t("O que acontece quando você captura e como o editor se comporta."),
            ),
            Page::Shortcuts => (
                t("Atalhos de teclado"),
                t("O atalho que abre o Recorte e as teclas do editor."),
            ),
            Page::Tools => (
                t("Ferramentas"),
                t("Cor, espessura e estilo com que cada ferramenta começa."),
            ),
            Page::Appearance => (
                t("Aparência"),
                t("Tema, cor de destaque e o visual da seleção."),
            ),
            Page::Files => (
                t("Arquivos"),
                t("Onde os arquivos ficam, como se chamam e em que formato."),
            ),
            Page::Advanced => (
                t("Avançado"),
                t("Restaurar padrões e arquivo de configuração."),
            ),
            Page::About => (
                t("Sobre"),
                t("Versão, licença, créditos e links do projeto."),
            ),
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
            Page::About => self.about(ui),
        }
        ui.add_space(24.0);
    }

    fn general(&mut self, ui: &mut egui::Ui) {
        let cfg = &mut self.cfg;
        let dir = cfg.files.resolved_dir().display().to_string();
        widgets::card(ui, Some(t("Depois de capturar")), |ui| {
            widgets::row(
                ui,
                t("Ação principal"),
                Some(t(
                    "Dispara com Enter e ganha o botão em destaque; as outras ficam no menu ⋯ e nos atalhos",
                )),
                |ui| {
                    let items = Primary::ALL.map(|a| {
                        let label = match a {
                            Primary::Copy => t("Copiar"),
                            Primary::Save => t("Salvar"),
                            Primary::SaveAs => t("Salvar como…"),
                            Primary::Pin => t("Fixar"),
                            Primary::OpenWith => t("Abrir com…"),
                        };
                        (a, label)
                    });
                    widgets::dropdown(ui, "primary_action", &mut cfg.after.primary, &items);
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                t("Copiar para a área de transferência"),
                Some(t(
                    "Ao copiar: Ctrl+C, o botão Copiar ou o Enter, se Copiar for a ação principal",
                )),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.copy);
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                t("Salvar arquivo automaticamente"),
                Some(&tf("Grava em {dir} ao confirmar", &[("dir", &dir)])),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.save);
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                t("Abrir o editor de anotações"),
                Some(t(
                    "Desligado: executa a ação principal assim que você solta a seleção",
                )),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.open_editor);
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                t("Notificação com prévia e ações rápidas"),
                Some(t(
                    "Botões para abrir a pasta ou salvar, logo depois de capturar",
                )),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.notify);
                },
            );
            widgets::divider(ui);
            let notify_on = cfg.after.notify;
            widgets::row(
                ui,
                t("Miniatura na notificação"),
                Some(t("Desligue se não quiser que a imagem apareça na tela")),
                |ui| {
                    ui.add_enabled_ui(notify_on, |ui| {
                        widgets::toggle(ui, &mut cfg.after.notify_preview);
                    });
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                t("Flash e som ao confirmar"),
                Some(t(
                    "Um clarão rápido e o som de obturador quando você copia ou salva",
                )),
                |ui| {
                    widgets::toggle(ui, &mut cfg.after.feedback);
                },
            );
            if !cfg.after.copy && !cfg.after.save {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(t(
                        "Nenhuma ação ligada: o Recorte vai copiar para a área de transferência.",
                    ))
                    .font(font(12.0))
                    .color(theme::ORANGE),
                );
            }
        });
        ui.add_space(14.0);
        widgets::card(ui, Some(t("Captura")), |ui| {
            widgets::row(
                ui,
                t("Atraso antes de capturar"),
                Some(t(
                    "Vale para toda captura (Print, tela inteira). 0 = capturar na hora",
                )),
                |ui| {
                    let shown = if cfg.capture.delay == 0 {
                        t("Sem atraso").to_string()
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
            widgets::divider(ui);
            widgets::row(
                ui,
                t("Começar com uma região selecionada"),
                Some(t(
                    "Lembra a última região capturada (menos a tela inteira); na primeira vez, um trecho no centro",
                )),
                |ui| {
                    widgets::toggle(ui, &mut cfg.capture.start_region);
                },
            );
            widgets::row(
                ui,
                t("Procurar dados sensíveis"),
                Some(t(
                    "Sugere tarjas para e-mails, CPF, senhas e outros, sem sair do computador. Precisa do pacote tesseract-ocr",
                )),
                |ui| {
                    widgets::toggle(ui, &mut cfg.capture.detect);
                },
            );
        });
        ui.add_space(14.0);
        widgets::card(ui, Some(t("Idioma")), |ui| {
            widgets::row(
                ui,
                t("Idioma da interface"),
                Some(t("Aplica na hora. Automático segue o idioma do sistema.")),
                |ui| {
                    let items = Language::CHOICES.map(|l| {
                        let label = if l == Language::Auto {
                            t("Automático")
                        } else {
                            l.native_name()
                        };
                        (l, label)
                    });
                    widgets::dropdown(ui, "language", &mut cfg.language, &items);
                },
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
            widgets::card(ui, Some(t("Atalhos para capturar")), |ui| {
                ui.label(
                    RichText::new(t("Só dá para configurar os atalhos globais automaticamente no GNOME. Em outros ambientes, associe teclas aos comandos «recorte», «recorte --fullscreen» e «recorte --delay» nas configurações do seu sistema."))
                        .color(theme::muted()),
                );
            });
        }
        ui.add_space(14.0);
        widgets::card(ui, Some(t("Dentro do editor")), |ui| {
            egui::Grid::new("editor_keys")
                .num_columns(2)
                .spacing([28.0, 10.0])
                .show(ui, |ui| {
                    for (keys, what) in EDITOR_KEYS {
                        widgets::key_cap(ui, t(keys));
                        ui.label(RichText::new(t(what)).color(theme::text()));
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
            widgets::row(ui, t("Atalho atual"), None, |ui| match &self.slots[i] {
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
                    ui.label(RichText::new(t("Não configurado")).color(theme::muted()));
                }
            });
            if self.slots[i].is_none() {
                ui.add_space(4.0);
                let label = tf(
                    "Usar a sugestão: {key}",
                    &[("key", &shortcut::pretty(slot.suggested()))],
                );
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
            widgets::row(
                ui,
                t("Personalizado"),
                Some(t("Ex.: <Control><Alt>s")),
                |ui| {
                    if widgets::button(ui, t("Aplicar"), false).clicked()
                        && !self.accel_text[i].trim().is_empty()
                    {
                        apply = Some(self.accel_text[i].trim().to_string());
                    }
                    widgets::text_field(ui, &mut self.accel_text[i], 200.0);
                },
            );
            if slot != Slot::Region && self.slots[i].is_some() {
                ui.add_space(4.0);
                if widgets::button(ui, t("Remover atalho"), false).clicked() {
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
                    tf(
                        "Atalho alterado para {key}.",
                        &[("key", &shortcut::pretty(&a))],
                    ),
                ),
                Err(e) => (false, tf("Não foi possível alterar: {e}", &[("e", &e)])),
            });
            self.refresh_slots();
        }
        if remove {
            self.shortcut_status[i] = Some(match shortcut::remove(slot) {
                Ok(()) => (true, t("Atalho removido.").to_string()),
                Err(e) => (false, tf("Não foi possível remover: {e}", &[("e", &e)])),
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
                        RichText::new(t(meta.name))
                            .font(bold(15.0))
                            .color(theme::text()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let cur = config::parse_hex(&tc.color)
                            .map_or(theme::PINK, |c| Color32::from_rgb(c[0], c[1], c[2]));
                        let mut picked = cur;
                        if ui
                            .color_edit_button_srgba(&mut picked)
                            .on_hover_text(t("Cor personalizada"))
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
                if opts.size.is_none() && !opts.dash && !opts.label && !opts.shadow && !opts.redact
                {
                    return;
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(16.0, 10.0);
                    if let Some(label) = opts.size {
                        ui.label(RichText::new(t(label)).color(theme::muted()));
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
                                (Dash::Solid, t("Sólida")),
                                (Dash::Dashed, t("Tracejada")),
                                (Dash::Dotted, t("Pontilhada")),
                            ],
                        );
                    }
                    if opts.fill {
                        widgets::segmented(
                            ui,
                            &mut tc.filled,
                            &[(false, t("Contorno")), (true, t("Preenchido"))],
                        );
                    }
                    if opts.redact {
                        widgets::segmented(
                            ui,
                            &mut tc.filled,
                            &[(true, t("Tarja")), (false, t("Pixelar"))],
                        );
                    }
                    if opts.label {
                        widgets::segmented(
                            ui,
                            &mut tc.filled,
                            &[(false, t("Texto")), (true, t("Etiqueta"))],
                        );
                    }
                    if opts.shadow {
                        ui.label(RichText::new(t("Sombra")).color(theme::muted()));
                        widgets::toggle(ui, &mut tc.shadow);
                    }
                });
            });
        }
    }

    fn appearance(&mut self, ui: &mut egui::Ui) {
        let a = &mut self.cfg.appearance;
        widgets::card(ui, Some(t("Tema e cores")), |ui| {
            widgets::row(
                ui,
                t("Tema"),
                Some(t("Sistema segue a preferência do GNOME")),
                |ui| {
                    widgets::segmented_rtl(
                        ui,
                        &mut a.theme,
                        &[
                            (ThemeMode::System, t("Sistema")),
                            (ThemeMode::Dark, t("Escuro")),
                            (ThemeMode::Light, t("Claro")),
                        ],
                    );
                },
            );
            widgets::divider(ui);
            widgets::row(ui, t("Cor de destaque"), None, |ui| {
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
        widgets::card(ui, Some(t("Seleção")), |ui| {
            widgets::row(ui, t("Escurecer fora da seleção"), None, |ui| {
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
                t("Lupa de pixels com cor (hex)"),
                Some(t("Aparece enquanto você escolhe a região")),
                |ui| {
                    widgets::toggle(ui, &mut a.magnifier);
                },
            );
            widgets::divider(ui);
            widgets::row(ui, t("Mostrar dimensões e coordenadas"), None, |ui| {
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
        widgets::card(ui, Some(t("Arquivos")), |ui| {
            ui.columns(2, |cols| {
                cols[0].label(
                    RichText::new(t("Pasta de destino"))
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
                            t("Aguarde…")
                        } else {
                            t("Alterar…")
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
                    ui.label(RichText::new(t("Criar subpastas por mês")).color(theme::text()));
                });
                cfg.files.month_folders = m;

                cols[1].label(
                    RichText::new(t("Nome do arquivo"))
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
                    RichText::new(tf("Prévia: {preview}", &[("preview", &preview)]))
                        .font(egui::FontId::monospace(11.5))
                        .color(theme::muted()),
                );
            });
            ui.add_space(10.0);
            widgets::divider(ui);
            widgets::row(ui, t("Formato"), None, |ui| {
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
                t("Qualidade"),
                Some(if jpg {
                    t("Menor número, arquivo menor e mais borrado")
                } else {
                    t("PNG e WebP são sem perdas: não usam qualidade")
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
        widgets::card(ui, Some(t("Manutenção")), |ui| {
            widgets::row(
                ui,
                t("Restaurar padrões"),
                Some(t("Volta todas as configurações ao original")),
                |ui| {
                    if self.confirm_reset {
                        if widgets::button(ui, t("Cancelar"), false).clicked() {
                            self.confirm_reset = false;
                        }
                        if widgets::button(ui, t("Confirmar"), true).clicked() {
                            self.cfg = Config::default();
                            self.confirm_reset = false;
                        }
                    } else if widgets::button(ui, t("Restaurar…"), false).clicked() {
                        self.confirm_reset = true;
                    }
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                t("Arquivo de configuração"),
                Some(
                    &path
                        .as_ref()
                        .map_or(t("indisponível").into(), |p| p.display().to_string()),
                ),
                |ui| {
                    if widgets::button(ui, t("Abrir pasta"), false).clicked() {
                        if let Some(dir) = path.as_ref().and_then(|p| p.parent()) {
                            let _ = std::fs::create_dir_all(dir);
                            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
                        }
                    }
                },
            );
        });
    }
}

impl Settings {
    fn about(&mut self, ui: &mut egui::Ui) {
        widgets::card(ui, None, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, 18.0, Color32::from_rgb(23, 23, 28));
                ui.painter().rect_stroke(
                    rect,
                    18.0,
                    Stroke::new(1.0, Color32::from_rgb(42, 42, 51)),
                    egui::StrokeKind::Inside,
                );
                icons::logo(ui.painter(), rect.shrink(10.0));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new("Recorte")
                            .font(bold(22.0))
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(format!("{} {}", t("Versão"), env!("CARGO_PKG_VERSION")))
                            .monospace()
                            .color(theme::muted()),
                    );
                    ui.label(
                        RichText::new(t("Captura de tela leve, sem processo em segundo plano."))
                            .color(theme::muted()),
                    );
                });
            });
        });
        ui.add_space(14.0);
        widgets::card(ui, Some(t("Projeto")), |ui| {
            let links = [
                (
                    t("Página do projeto"),
                    t("Código-fonte, no GitHub"),
                    REPO_URL,
                ),
                (t("Site"), t("Novidades, imagens e download"), SITE_URL),
                (
                    t("Novas versões"),
                    t("Baixe a versão mais recente (.deb)"),
                    RELEASES_URL,
                ),
                (
                    t("Relatar um problema"),
                    t("Abra uma issue ou sugira uma ideia"),
                    ISSUES_URL,
                ),
            ];
            for (i, (title, hint, url)) in links.into_iter().enumerate() {
                if i > 0 {
                    widgets::divider(ui);
                }
                widgets::row(ui, title, Some(hint), |ui| {
                    if widgets::button(ui, t("Abrir"), false).clicked() {
                        open_url(url);
                    }
                });
            }
        });
        ui.add_space(14.0);
        widgets::card(ui, Some(t("Licença")), |ui| {
            widgets::row(
                ui,
                "GPL-3.0-or-later",
                Some(t(
                    "Software livre: você pode usar, estudar, modificar e redistribuir, mantendo a mesma licença. Sem garantia.",
                )),
                |ui| {
                    if widgets::button(ui, t("Ler licença"), false).clicked() {
                        open_url(LICENSE_URL);
                    }
                },
            );
            widgets::divider(ui);
            widgets::row(
                ui,
                t("Licenças de terceiros"),
                Some(t(
                    "Fonte Inter (SIL Open Font License 1.1) e as bibliotecas Rust usadas, cada uma com a sua licença",
                )),
                |ui| {
                    if widgets::button(ui, t("Ver avisos"), false).clicked() {
                        open_url(THIRD_PARTY_URL);
                    }
                },
            );
        });
        ui.add_space(14.0);
        widgets::card(ui, Some(t("Créditos")), |ui| {
            widgets::row(ui, "Valdecir Junior", Some(t("Autor e mantenedor")), |_| {});
            widgets::divider(ui);
            widgets::row(
                ui,
                "SemZebra",
                Some(t("Um projeto SemZebra · semzebra.com.br")),
                |ui| {
                    if widgets::button(ui, t("Visitar"), false).clicked() {
                        open_url(SEMZEBRA_URL);
                    }
                },
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(t(
                    "Privacidade: o Recorte não envia nada pela internet. Capturas e configurações ficam no seu computador.",
                ))
                .font(font(12.0))
                .color(theme::muted()),
            );
        });
    }
}

impl eframe::App for Settings {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::i18n::set(self.cfg.language);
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
            .title(t("Pasta de destino"))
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
            Page::About,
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
