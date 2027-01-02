// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Configuração do usuário, em `~/.config/recorte/config.toml`.
//!
//! Todo campo tem valor padrão: um arquivo ausente, parcial ou com chaves desconhecidas
//! continua funcionando.

use crate::annot::{Dash, Tool};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Png,
    Jpg,
    Webp,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpg => "jpg",
            Format::Webp => "webp",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

/// Ação principal do editor: a que o Enter dispara e que ganha o botão em destaque.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Primary {
    #[default]
    Copy,
    Save,
    SaveAs,
    Pin,
    OpenWith,
}

impl Primary {
    pub const ALL: [Primary; 5] = [
        Primary::Copy,
        Primary::Save,
        Primary::SaveAs,
        Primary::Pin,
        Primary::OpenWith,
    ];
}

/// O que acontece quando você confirma a captura.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct After {
    pub copy: bool,
    pub save: bool,
    /// Desligado: copia/salva assim que a seleção é solta, sem passar pelo editor.
    pub open_editor: bool,
    /// Mostra uma notificação com botões depois de copiar ou salvar.
    pub notify: bool,
    /// A notificação inclui uma miniatura da captura.
    pub notify_preview: bool,
    /// Clarão e som de obturador ao copiar ou salvar.
    pub feedback: bool,
    /// Ação do Enter e do botão em destaque no editor.
    pub primary: Primary,
}

impl Default for After {
    fn default() -> Self {
        Self {
            copy: true,
            save: false,
            open_editor: true,
            notify: true,
            notify_preview: true,
            feedback: true,
            primary: Primary::Copy,
        }
    }
}

/// Ajustes da captura em si.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Capture {
    /// Segundos de espera antes de toda captura (0 a 10; 0 = capturar na hora).
    pub delay: u8,
    /// O editor já abre com uma região: a última capturada, ou um trecho pequeno no centro.
    pub start_region: bool,
    /// Procurar dados sensíveis na região e sugerir tarjas (precisa do Tesseract).
    pub detect: bool,
}

impl Default for Capture {
    fn default() -> Self {
        Self {
            delay: 0,
            start_region: true,
            detect: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Files {
    /// Vazio = pasta Imagens/Capturas.
    pub dir: String,
    /// Aceita {data}, {hora} e {contador}.
    pub name: String,
    pub format: Format,
    /// 1 a 100; só vale para JPG.
    pub quality: u8,
    pub month_folders: bool,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            dir: String::new(),
            name: "Captura_{data}_{hora}".into(),
            format: Format::Png,
            quality: 90,
            month_folders: false,
        }
    }
}

impl Files {
    /// Pasta de destino, já com `~` expandido.
    pub fn resolved_dir(&self) -> PathBuf {
        let d = self.dir.trim();
        if d.is_empty() {
            return dirs::picture_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_default()
                .join("Capturas");
        }
        if d == "~" {
            return dirs::home_dir().unwrap_or_default();
        }
        match d.strip_prefix("~/") {
            Some(rest) => dirs::home_dir().unwrap_or_default().join(rest),
            None => PathBuf::from(d),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Appearance {
    pub theme: ThemeMode,
    /// "#RRGGBB"
    pub accent: String,
    /// Escurecimento fora da seleção, de 0 a 90 (%).
    pub dim: u8,
    pub magnifier: bool,
    pub show_dimensions: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            accent: "#7C5CFF".into(),
            dim: 60,
            magnifier: true,
            show_dimensions: true,
        }
    }
}

/// Estilo padrão de uma ferramenta.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct ToolCfg {
    pub color: String,
    pub width: f32,
    pub dash: Dash,
    pub shadow: bool,
    pub filled: bool,
}

impl Default for ToolCfg {
    fn default() -> Self {
        Self {
            color: "#FF4D6D".into(),
            width: 4.0,
            dash: Dash::Solid,
            shadow: false,
            filled: false,
        }
    }
}

/// Ferramentas que têm estilo configurável, na ordem da barra.
pub const STYLED_TOOLS: [Tool; 9] = [
    Tool::Pen,
    Tool::Line,
    Tool::Arrow,
    Tool::Rect,
    Tool::Ellipse,
    Tool::Highlight,
    Tool::Text,
    Tool::Number,
    Tool::Redact,
];

pub fn tool_key(t: Tool) -> Option<&'static str> {
    Some(match t {
        Tool::Pen => "pen",
        Tool::Line => "line",
        Tool::Arrow => "arrow",
        Tool::Rect => "rect",
        Tool::Ellipse => "ellipse",
        Tool::Highlight => "highlight",
        Tool::Text => "text",
        Tool::Number => "number",
        Tool::Redact => "redact",
        Tool::Select => return None,
    })
}

pub fn default_tool(t: Tool) -> ToolCfg {
    let base = ToolCfg::default();
    match t {
        Tool::Arrow => ToolCfg {
            color: "#FFD60A".into(),
            width: 6.0,
            shadow: true,
            ..base
        },
        Tool::Highlight => ToolCfg {
            color: "#FFD60A".into(),
            ..base
        },
        Tool::Text => ToolCfg {
            color: "#FFD60A".into(),
            filled: true,
            ..base
        },
        Tool::Number => ToolCfg {
            color: "#7C5CFF".into(),
            ..base
        },
        // Tarja opaca por padrão: pixelar texto pode ser revertido.
        Tool::Redact => ToolCfg {
            color: "#000000".into(),
            filled: true,
            ..base
        },
        _ => base,
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    /// Idioma da interface (`auto` segue o sistema).
    pub language: crate::i18n::Language,
    pub after: After,
    pub capture: Capture,
    pub files: Files,
    pub appearance: Appearance,
    pub tools: BTreeMap<String, ToolCfg>,
}

impl Default for Config {
    fn default() -> Self {
        let tools = STYLED_TOOLS
            .iter()
            .filter_map(|t| tool_key(*t).map(|k| (k.to_string(), default_tool(*t))))
            .collect();
        Self {
            language: crate::i18n::Language::default(),
            after: After::default(),
            capture: Capture::default(),
            files: Files::default(),
            appearance: Appearance::default(),
            tools,
        }
    }
}

impl Config {
    pub fn tool(&self, t: Tool) -> ToolCfg {
        tool_key(t)
            .and_then(|k| self.tools.get(k).cloned())
            .unwrap_or_else(|| default_tool(t))
    }

    pub fn tool_mut(&mut self, t: Tool) -> Option<&mut ToolCfg> {
        let key = tool_key(t)?;
        Some(
            self.tools
                .entry(key.to_string())
                .or_insert_with(|| default_tool(t)),
        )
    }

    /// Completa o que faltou e corrige valores fora do intervalo.
    fn normalize(mut self) -> Self {
        for t in STYLED_TOOLS {
            if let Some(k) = tool_key(t) {
                self.tools
                    .entry(k.to_string())
                    .or_insert_with(|| default_tool(t));
            }
        }
        for tc in self.tools.values_mut() {
            tc.width = tc.width.clamp(1.0, 24.0);
            if parse_hex(&tc.color).is_none() {
                tc.color = ToolCfg::default().color;
            }
        }
        self.files.quality = self.files.quality.clamp(1, 100);
        self.capture.delay = self.capture.delay.min(10);
        self.appearance.dim = self.appearance.dim.min(90);
        if parse_hex(&self.appearance.accent).is_none() {
            self.appearance.accent = Appearance::default().accent;
        }
        self
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    toml::from_str::<Config>(text)
        .map(Config::normalize)
        .map_err(|e| e.to_string())
}

pub fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("recorte").join("config.toml"))
}

/// Lê a configuração; qualquer problema cai nos padrões (e é avisado no stderr).
/// Lê a configuração e já aplica o idioma escolhido.
pub fn load() -> Config {
    let cfg = load_file();
    crate::i18n::set(cfg.language);
    cfg
}

fn load_file() -> Config {
    let Some(p) = path() else {
        return Config::default();
    };
    match std::fs::read_to_string(&p) {
        Ok(text) => parse(&text).unwrap_or_else(|e| {
            eprintln!(
                "recorte: config inválida em {}: {e}; usando os padrões",
                p.display()
            );
            Config::default()
        }),
        Err(_) => Config::default(),
    }
}

/// Grava de forma atômica (arquivo temporário + rename).
pub fn save(cfg: &Config) -> Result<(), String> {
    let p = path().ok_or("sem pasta de configuração")?;
    save_to(cfg, &p)
}

pub fn save_to(cfg: &Config, p: &std::path::Path) -> Result<(), String> {
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = toml::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, p).map_err(|e| e.to_string())
}

pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

pub fn to_hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_cover_every_styled_tool() {
        let c = Config::default();
        for t in STYLED_TOOLS {
            assert!(c.tools.contains_key(tool_key(t).unwrap()), "{t:?}");
        }
        assert!(c.after.copy && !c.after.save && c.after.open_editor);
        assert_eq!(c.tool(Tool::Arrow).color, "#FFD60A");
        assert!(c.tool(Tool::Arrow).shadow);
    }

    #[test]
    fn roundtrip_through_toml() {
        let mut c = Config::default();
        c.files.format = Format::Jpg;
        c.files.quality = 70;
        c.appearance.theme = ThemeMode::Light;
        c.appearance.accent = "#3B82F6".into();
        c.tool_mut(Tool::Rect).unwrap().dash = Dash::Dotted;
        let text = toml::to_string_pretty(&c).unwrap();
        assert_eq!(parse(&text).unwrap(), c);
    }

    #[test]
    fn partial_file_keeps_defaults() {
        let c = parse("[files]\nformat = \"webp\"\n").unwrap();
        assert_eq!(c.files.format, Format::Webp);
        assert_eq!(c.files.name, "Captura_{data}_{hora}");
        assert!(c.after.open_editor);
        assert_eq!(
            c.tools.len(),
            STYLED_TOOLS.len(),
            "ferramentas faltantes são completadas"
        );
    }

    #[test]
    fn redact_is_a_solid_bar_even_with_an_old_config_file() {
        let c = parse("[tools.arrow]\nwidth = 9.0\n").unwrap().normalize();
        assert!(c.tool(Tool::Redact).filled);
    }

    #[test]
    fn partial_tools_table_is_completed() {
        let c = parse("[tools.arrow]\ncolor = \"#00FF00\"\nwidth = 9.0\n").unwrap();
        assert_eq!(c.tool(Tool::Arrow).color, "#00FF00");
        assert_eq!(c.tool(Tool::Arrow).width, 9.0);
        assert_eq!(c.tool(Tool::Text).color, "#FFD60A");
    }

    #[test]
    fn out_of_range_values_are_fixed() {
        let c = parse("[files]\nquality = 0\n[appearance]\ndim = 200\naccent = \"azul\"\n[tools.pen]\nwidth = 999.0\ncolor = \"x\"\n").unwrap();
        assert_eq!(c.files.quality, 1);
        assert_eq!(c.appearance.dim, 90);
        assert_eq!(c.appearance.accent, "#7C5CFF");
        assert_eq!(c.tool(Tool::Pen).width, 24.0);
        assert_eq!(c.tool(Tool::Pen).color, "#FF4D6D");
    }

    #[test]
    fn unknown_keys_are_ignored_but_bad_types_are_errors() {
        assert!(parse("futuro = true\n[files]\nnovo = 1\n").is_ok());
        assert!(parse("[files]\nformat = \"gif\"\n").is_err());
        assert!(parse("isto não é toml").is_err());
    }

    #[test]
    fn capture_and_notification_defaults() {
        let c = Config::default();
        assert_eq!(c.capture.delay, 0, "padrão: capturar na hora");
        assert!(c.after.notify && c.after.notify_preview);
        // Arquivos de versões anteriores (sem as chaves novas) continuam valendo.
        let old = parse("[after]\ncopy = false\n").unwrap();
        assert!(!old.after.copy && old.after.notify && old.after.notify_preview);
        assert_eq!(old.capture.delay, 0);
    }

    #[test]
    fn primary_action_defaults_to_copy_and_round_trips() {
        assert_eq!(Config::default().after.primary, Primary::Copy);
        for a in Primary::ALL {
            let mut c = Config::default();
            c.after.primary = a;
            let text = toml::to_string_pretty(&c).unwrap();
            assert_eq!(parse(&text).unwrap().after.primary, a);
        }
        assert_eq!(
            parse("[after]\nprimary = \"save_as\"\n")
                .unwrap()
                .after
                .primary,
            Primary::SaveAs
        );
    }

    #[test]
    fn delay_is_kept_in_range() {
        assert_eq!(
            parse("[capture]\ndelay = 0\n").unwrap().capture.delay,
            0,
            "zero é válido: sem atraso"
        );
        assert_eq!(parse("[capture]\ndelay = 99\n").unwrap().capture.delay, 10);
        assert_eq!(parse("[capture]\ndelay = 5\n").unwrap().capture.delay, 5);
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#7C5CFF"), Some([124, 92, 255]));
        assert_eq!(parse_hex("7C5CFF"), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#GGGGGG"), None);
        assert_eq!(to_hex([124, 92, 255]), "#7C5CFF");
    }

    #[test]
    fn language_in_config_file() {
        assert_eq!(Config::default().language, crate::i18n::Language::Auto);
        let c = parse("language = \"es-ES\"").unwrap();
        assert_eq!(c.language, crate::i18n::Language::EsEs);
        let out = toml::to_string(&c).unwrap();
        assert!(out.contains("language = \"es-ES\""), "{out}");
    }

    #[test]
    fn dir_expansion() {
        let mut f = Files::default();
        assert!(f.resolved_dir().ends_with("Capturas"));
        f.dir = "/tmp/x".into();
        assert_eq!(f.resolved_dir(), PathBuf::from("/tmp/x"));
        f.dir = "~/Fotos".into();
        assert!(f.resolved_dir().ends_with("Fotos") && !f.resolved_dir().starts_with("~"));
    }

    #[test]
    fn save_and_reload_from_disk() {
        let dir = std::env::temp_dir().join(format!("recorte-test-{}", std::process::id()));
        let p = dir.join("sub").join("config.toml");
        let mut c = Config::default();
        c.after.save = true;
        save_to(&c, &p).unwrap();
        assert_eq!(parse(&std::fs::read_to_string(&p).unwrap()).unwrap(), c);
        assert!(!p.with_extension("toml.tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
