// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Aparência: paleta (escura ou clara, com cor de destaque), fontes e estilo base do egui.

use crate::config::{self, Appearance, ThemeMode};
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, TextStyle, Visuals,
};
use std::sync::{Arc, RwLock};

pub const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

pub const YELLOW: Color32 = Color32::from_rgb(255, 214, 10);
pub const PINK: Color32 = Color32::from_rgb(255, 77, 109);
pub const ORANGE: Color32 = Color32::from_rgb(255, 159, 28);
pub const TEAL: Color32 = Color32::from_rgb(46, 196, 182);
pub const BLUE: Color32 = Color32::from_rgb(59, 130, 246);
pub const PURPLE: Color32 = Color32::from_rgb(124, 92, 255);

/// Cores das anotações oferecidas no painel de cada ferramenta.
pub const PALETTE: [Color32; 8] = [
    YELLOW,
    PINK,
    ORANGE,
    TEAL,
    BLUE,
    PURPLE,
    Color32::WHITE,
    Color32::from_rgb(12, 12, 14),
];

/// Cores de destaque da interface.
pub const ACCENTS: [Color32; 6] = [
    PURPLE,
    BLUE,
    TEAL,
    Color32::from_rgb(34, 197, 94),
    ORANGE,
    PINK,
];

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Fundo da janela de configurações.
    pub bg: Color32,
    pub panel: Color32,
    pub border: Color32,
    pub input: Color32,
    pub hover: Color32,
    /// Segmento selecionado de um controle segmentado.
    pub segment: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub disabled: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
}

impl Palette {
    pub const DARK: Palette = Palette {
        dark: true,
        // Identidade visual: Grafite (fundo), Superfície (cartões), Névoa (texto), Cinza.
        bg: Color32::from_rgb(14, 14, 18),
        panel: Color32::from_rgb(23, 23, 28),
        border: Color32::from_rgb(42, 42, 51),
        input: Color32::from_rgb(14, 14, 18),
        hover: Color32::from_rgb(38, 38, 47),
        segment: Color32::from_rgb(48, 48, 60),
        text: Color32::from_rgb(236, 236, 241),
        muted: Color32::from_rgb(154, 154, 168),
        disabled: Color32::from_rgb(88, 88, 102),
        accent: Color32::from_rgb(124, 92, 255),
        accent_hover: Color32::from_rgb(142, 114, 255),
    };

    pub const LIGHT: Palette = Palette {
        dark: false,
        bg: Color32::from_rgb(236, 236, 241),
        panel: Color32::from_rgb(250, 250, 252),
        border: Color32::from_rgb(212, 212, 222),
        input: Color32::from_rgb(236, 236, 241),
        hover: Color32::from_rgb(226, 226, 234),
        segment: Color32::from_rgb(255, 255, 255),
        text: Color32::from_rgb(14, 14, 18),
        muted: Color32::from_rgb(110, 110, 126),
        disabled: Color32::from_rgb(174, 174, 188),
        accent: Color32::from_rgb(124, 92, 255),
        accent_hover: Color32::from_rgb(142, 114, 255),
    };

    /// Paleta do modo escolhido, com a cor de destaque aplicada.
    pub fn for_mode(mode: ThemeMode, accent: Color32, system_dark: bool) -> Palette {
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_dark,
        };
        let base = if dark { Palette::DARK } else { Palette::LIGHT };
        let lift = |c: u8| c.saturating_add(18);
        Palette {
            accent,
            accent_hover: Color32::from_rgb(lift(accent.r()), lift(accent.g()), lift(accent.b())),
            ..base
        }
    }

    pub fn from_config(a: &Appearance) -> Palette {
        let rgb = config::parse_hex(&a.accent).unwrap_or([124, 92, 255]);
        let accent = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let system_dark = if a.theme == ThemeMode::System {
            system_is_dark()
        } else {
            true
        };
        Palette::for_mode(a.theme, accent, system_dark)
    }
}

/// Preferência de tema do sistema (GNOME); escuro quando não dá para saber.
pub fn system_is_dark() -> bool {
    std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .is_none_or(|s| !s.contains("light") && !s.contains("default"))
}

static CURRENT: RwLock<Palette> = RwLock::new(Palette::DARK);

pub fn set(p: Palette) {
    if let Ok(mut g) = CURRENT.write() {
        *g = p;
    }
}

pub fn get() -> Palette {
    CURRENT.read().map(|g| *g).unwrap_or(Palette::DARK)
}

pub fn bg() -> Color32 {
    get().bg
}
pub fn panel() -> Color32 {
    get().panel
}
pub fn panel_border() -> Color32 {
    get().border
}
pub fn input() -> Color32 {
    get().input
}
pub fn hover() -> Color32 {
    get().hover
}
pub fn segment() -> Color32 {
    get().segment
}
pub fn text() -> Color32 {
    get().text
}
pub fn muted() -> Color32 {
    get().muted
}
pub fn disabled() -> Color32 {
    get().disabled
}
pub fn accent() -> Color32 {
    get().accent
}
pub fn accent_hover() -> Color32 {
    get().accent_hover
}

/// Família da fonte semibold (títulos, botões e o texto das anotações).
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Instala as fontes (uma vez por contexto).
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    fonts.font_data.insert(
        "Inter".into(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "InterSemiBold".into(),
        Arc::new(FontData::from_static(INTER_SEMIBOLD)),
    );
    fonts
        .families
        .insert(FontFamily::Proportional, vec!["Inter".into()]);
    fonts
        .families
        .insert(FontFamily::Monospace, vec!["Inter".into()]);
    fonts
        .families
        .insert(bold(), vec!["InterSemiBold".into(), "Inter".into()]);
    ctx.set_fonts(fonts);
}

/// Aplica a paleta atual ao estilo do egui (pode ser repetido ao trocar de tema).
pub fn apply_style(ctx: &egui::Context) {
    let p = get();
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.extreme_bg_color = p.input;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.slider_trailing_fill = true;

    let rounding = CornerRadius::same(8);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = rounding;
        w.fg_stroke = Stroke::new(1.0, p.text);
    }
    let control = if p.dark {
        Color32::from_rgb(36, 38, 48)
    } else {
        Color32::from_rgb(226, 228, 238)
    };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.bg_fill = control;
    v.widgets.inactive.weak_bg_fill = control;
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.active.bg_fill = p.accent;
    v.widgets.active.weak_bg_fill = p.accent;
    ctx.set_visuals(v);

    ctx.global_style_mut(|s| {
        use egui::FontId;
        s.text_styles
            .insert(TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
        s.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        );
        s.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        );
        s.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
        s.spacing.item_spacing = egui::vec2(6.0, 6.0);
        s.spacing.slider_width = 190.0;
        s.spacing.interact_size.y = 24.0;
    });
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    apply_style(ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_picks_the_matching_base() {
        let accent = Color32::from_rgb(59, 130, 246);
        assert!(Palette::for_mode(ThemeMode::Dark, accent, false).dark);
        assert!(!Palette::for_mode(ThemeMode::Light, accent, true).dark);
        assert!(Palette::for_mode(ThemeMode::System, accent, true).dark);
        assert!(!Palette::for_mode(ThemeMode::System, accent, false).dark);
    }

    #[test]
    fn accent_is_applied_and_hover_is_lighter() {
        let p = Palette::for_mode(ThemeMode::Dark, Color32::from_rgb(59, 130, 246), true);
        assert_eq!(p.accent, Color32::from_rgb(59, 130, 246));
        assert!(p.accent_hover.r() > p.accent.r());
        let bright = Palette::for_mode(ThemeMode::Dark, Color32::from_rgb(250, 250, 250), true);
        assert_eq!(bright.accent_hover.r(), 255, "não estoura");
    }

    #[test]
    fn light_text_contrasts_with_its_panel() {
        let lum = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
        for p in [Palette::DARK, Palette::LIGHT] {
            assert!(
                (lum(p.text) - lum(p.panel)).abs() > 120.0,
                "dark={}",
                p.dark
            );
            assert!((lum(p.muted) - lum(p.panel)).abs() > 50.0);
        }
    }

    #[test]
    fn config_drives_the_palette() {
        let mut a = Appearance {
            theme: ThemeMode::Light,
            accent: "#22C55E".into(),
            ..Appearance::default()
        };
        let p = Palette::from_config(&a);
        assert!(!p.dark);
        assert_eq!(p.accent, Color32::from_rgb(34, 197, 94));
        a.accent = "lixo".into();
        assert_eq!(
            Palette::from_config(&a).accent,
            Color32::from_rgb(124, 92, 255)
        );
    }
}
