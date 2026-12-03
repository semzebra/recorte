// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Atalhos globais no GNOME (via gsettings). Em outros ambientes não faz nada.
//!
//! São três atalhos independentes ("vagas"): região, tela inteira e região com atraso. Cada um é
//! um atalho personalizado do GNOME que roda `recorte` com a opção certa.

use crate::i18n::{t, tf};
use std::process::Command;

const MEDIA_KEYS: &str = "org.gnome.settings-daemon.plugins.media-keys";
const BASE: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/";
const SHELL_KEYS: &str = "org.gnome.shell.keybindings";
/// Atalhos de captura que o próprio GNOME usa e que podem colidir com os nossos.
const GNOME_CAPTURE_KEYS: [&str; 4] = [
    "show-screenshot-ui",
    "screenshot",
    "screenshot-window",
    "show-screen-recording-ui",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Region,
    Screen,
    Delay,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::Region, Slot::Screen, Slot::Delay];

    /// Último trecho do caminho do atalho personalizado.
    pub fn id(self) -> &'static str {
        match self {
            Slot::Region => "recorte",
            Slot::Screen => "recorte-screen",
            Slot::Delay => "recorte-delay",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Slot::Region => t("Selecionar região"),
            Slot::Screen => t("Tela inteira"),
            Slot::Delay => t("Região com atraso"),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Slot::Region => t("Escolhe uma região e abre o editor."),
            Slot::Screen => t("Captura toda a tela e copia ou salva direto, sem selecionar."),
            Slot::Delay => t(
                "Espera antes de capturar (menus, dicas de ferramenta): o atraso configurado, ou 3 s se ele for 0.",
            ),
        }
    }

    /// Argumentos que o atalho passa ao programa.
    pub fn args(self) -> &'static str {
        match self {
            Slot::Region => "",
            Slot::Screen => " --fullscreen",
            Slot::Delay => " --delay",
        }
    }

    pub fn suggested(self) -> &'static str {
        match self {
            Slot::Region => "Print",
            Slot::Screen => "<Shift>Print",
            Slot::Delay => "<Control>Print",
        }
    }

    pub fn path(self) -> String {
        format!("{BASE}{}/", self.id())
    }

    fn schema(self) -> String {
        format!("{MEDIA_KEYS}.custom-keybinding:{}", self.path())
    }
}

fn gsettings(args: &[&str]) -> Result<String, String> {
    let out = Command::new("gsettings")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Há GNOME com atalhos personalizados disponíveis?
pub fn available() -> bool {
    gsettings(&["list-schemas"]).is_ok_and(|s| s.lines().any(|l| l.trim() == MEDIA_KEYS))
}

/// Lê uma lista do gsettings (`@as []` ou `['a', 'b']`).
pub fn parse_list(s: &str) -> Vec<String> {
    let s = s.trim().trim_start_matches("@as").trim();
    let inner = s.trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|p| p.trim().trim_matches('\'').trim_matches('"').to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

pub fn format_list(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|i| format!("'{i}'")).collect();
    format!("[{}]", inner.join(", "))
}

fn same_accel(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// A lista sem `accel`, ou `None` se ela não continha esse atalho.
pub fn without(list: &[String], accel: &str) -> Option<Vec<String>> {
    list.iter().any(|a| same_accel(a, accel)).then(|| {
        list.iter()
            .filter(|a| !same_accel(a, accel))
            .cloned()
            .collect()
    })
}

/// Outra vaga que já usa `accel`, se houver.
pub fn find_conflict(
    slot: Slot,
    accel: &str,
    current: &dyn Fn(Slot) -> Option<String>,
) -> Option<Slot> {
    Slot::ALL
        .into_iter()
        .find(|s| *s != slot && current(*s).is_some_and(|c| same_accel(&c, accel)))
}

/// Atalho atual de uma vaga, se configurado.
pub fn current(slot: Slot) -> Option<String> {
    let list = parse_list(&gsettings(&["get", MEDIA_KEYS, "custom-keybindings"]).ok()?);
    if !list.contains(&slot.path()) {
        return None;
    }
    let b = gsettings(&["get", &slot.schema(), "binding"]).ok()?;
    let b = b.trim_matches('\'').to_string();
    (!b.is_empty()).then_some(b)
}

fn command_path() -> String {
    let installed = dirs::home_dir().map(|h| h.join(".local/bin/recorte"));
    match installed
        .filter(|p| p.exists())
        .or_else(|| std::env::current_exe().ok())
    {
        Some(p) => shell_quote(&p.to_string_lossy()),
        None => "recorte".into(),
    }
}

/// O GNOME separa o comando do atalho como um shell faria: um caminho com espaço (ou aspas)
/// precisa ir entre aspas simples, senão vira dois argumentos.
pub fn shell_quote(s: &str) -> String {
    let safe = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+'));
    if safe {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

fn backup_dir() -> Option<std::path::PathBuf> {
    Some(dirs::config_dir()?.join("recorte"))
}

/// Tira `accel` dos atalhos de captura do próprio GNOME, guardando o valor original para devolver depois.
fn claim(accel: &str) {
    let Some(dir) = backup_dir() else { return };
    for key in GNOME_CAPTURE_KEYS {
        let Ok(raw) = gsettings(&["get", SHELL_KEYS, key]) else {
            continue;
        };
        let Some(new) = without(&parse_list(&raw), accel) else {
            continue;
        };
        let _ = std::fs::create_dir_all(&dir);
        let backup = dir.join(format!("{key}.backup"));
        if !backup.exists() {
            let _ = std::fs::write(&backup, &raw);
        }
        let _ = gsettings(&["set", SHELL_KEYS, key, &format_list(&new)]);
    }
}

/// Devolve ao GNOME os atalhos que tínhamos tirado e que usavam `accel`.
fn release(accel: &str) {
    let Some(dir) = backup_dir() else { return };
    for key in GNOME_CAPTURE_KEYS {
        let backup = dir.join(format!("{key}.backup"));
        let Ok(saved) = std::fs::read_to_string(&backup) else {
            continue;
        };
        let saved_list = parse_list(&saved);
        if !saved_list.iter().any(|a| same_accel(a, accel)) {
            continue;
        }
        let mut now = gsettings(&["get", SHELL_KEYS, key])
            .map(|r| parse_list(&r))
            .unwrap_or_default();
        if !now.iter().any(|a| same_accel(a, accel)) {
            now.push(accel.to_string());
            let _ = gsettings(&["set", SHELL_KEYS, key, &format_list(&now)]);
        }
        // Se o valor voltou a ser o original, o backup não serve mais.
        if let Ok(raw) = gsettings(&["get", SHELL_KEYS, key]) {
            if parse_list(&raw).len() == saved_list.len() {
                let _ = std::fs::remove_file(&backup);
            }
        }
    }
}

/// Liga o atalho da vaga ao Recorte (ex.: `Print`, `<Control><Shift>s`).
pub fn set(slot: Slot, accel: &str) -> Result<(), String> {
    let accel = accel.trim();
    if accel.is_empty() {
        return Err(t("atalho vazio").into());
    }
    if let Some(other) = find_conflict(slot, accel, &current) {
        return Err(tf(
            "Esse atalho já é de «{name}». Escolha outro.",
            &[("name", other.title())],
        ));
    }
    if let Some(old) = current(slot) {
        release(&old);
    }
    claim(accel);

    let mut list = parse_list(&gsettings(&["get", MEDIA_KEYS, "custom-keybindings"])?);
    let path = slot.path();
    if !list.contains(&path) {
        list.push(path);
        gsettings(&["set", MEDIA_KEYS, "custom-keybindings", &format_list(&list)])?;
    }
    let k = slot.schema();
    gsettings(&[
        "set",
        &k,
        "name",
        &format!("Recorte: {}", slot.title().to_lowercase()),
    ])?;
    gsettings(&[
        "set",
        &k,
        "command",
        &format!("{}{}", command_path(), slot.args()),
    ])?;
    gsettings(&["set", &k, "binding", accel])?;
    Ok(())
}

/// Desliga o atalho da vaga e devolve ao GNOME o que ele usava.
pub fn remove(slot: Slot) -> Result<(), String> {
    let old = current(slot);
    let mut list = parse_list(&gsettings(&["get", MEDIA_KEYS, "custom-keybindings"])?);
    list.retain(|p| *p != slot.path());
    gsettings(&["set", MEDIA_KEYS, "custom-keybindings", &format_list(&list)])?;
    let _ = gsettings(&["reset-recursively", &slot.schema()]);
    if let Some(a) = old {
        release(&a);
    }
    Ok(())
}

/// "<Control><Shift>s" -> "Ctrl + Shift + S".
pub fn pretty(accel: &str) -> String {
    let mut parts = vec![];
    let mut rest = accel;
    while let Some(start) = rest.find('<') {
        let Some(end) = rest[start..].find('>') else {
            break;
        };
        let m = &rest[start + 1..start + end];
        parts.push(match m.to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "primary" => "Ctrl".to_string(),
            "shift" => "Shift".into(),
            "alt" => "Alt".into(),
            "super" | "mod4" => "Super".into(),
            other => other.to_string(),
        });
        rest = &rest[start + end + 1..];
    }
    let key = rest.trim();
    parts.push(if key.chars().count() == 1 {
        key.to_uppercase()
    } else {
        key.to_string()
    });
    parts.join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_parsing_and_formatting() {
        assert!(parse_list("@as []").is_empty());
        assert_eq!(parse_list("['a', 'b']"), vec!["a", "b"]);
        assert_eq!(parse_list("['/x/y/z/']"), vec!["/x/y/z/"]);
        assert_eq!(format_list(&["a".into(), "b".into()]), "['a', 'b']");
        assert_eq!(format_list(&[]), "[]");
        assert_eq!(
            parse_list(&format_list(&["p".into(), "q".into()])),
            vec!["p", "q"]
        );
    }

    #[test]
    fn pretty_names() {
        assert_eq!(pretty("Print"), "Print");
        assert_eq!(pretty("<Control><Shift>s"), "Ctrl + Shift + S");
        assert_eq!(pretty("<Super><Alt>F12"), "Super + Alt + F12");
        assert_eq!(pretty("<Shift>Print"), "Shift + Print");
    }

    #[test]
    fn slots_have_distinct_paths_and_commands() {
        let paths: Vec<_> = Slot::ALL.iter().map(|s| s.path()).collect();
        for (i, p) in paths.iter().enumerate() {
            assert!(p.starts_with(BASE) && p.ends_with('/'));
            assert!(paths.iter().skip(i + 1).all(|o| o != p));
        }
        assert_eq!(Slot::Region.args(), "");
        assert_eq!(Slot::Screen.args(), " --fullscreen");
        assert_eq!(Slot::Delay.args(), " --delay");
        // A vaga da região mantém o caminho de versões anteriores.
        assert_eq!(
            Slot::Region.path(),
            "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/recorte/"
        );
    }

    #[test]
    fn suggested_shortcuts_do_not_collide() {
        for (i, a) in Slot::ALL.iter().enumerate() {
            assert!(
                Slot::ALL
                    .iter()
                    .skip(i + 1)
                    .all(|b| !same_accel(a.suggested(), b.suggested()))
            );
        }
    }

    #[test]
    fn without_removes_only_the_matching_accel() {
        let l = vec!["<Shift>Print".to_string(), "Print".to_string()];
        assert_eq!(
            without(&l, "print"),
            Some(vec!["<Shift>Print".to_string()]),
            "ignora maiúsculas"
        );
        assert_eq!(without(&l, "<Alt>Print"), None);
        assert_eq!(without(&[], "Print"), None);
    }

    #[test]
    fn conflict_detection_ignores_the_slot_itself() {
        let cur = |s: Slot| match s {
            Slot::Region => Some("Print".to_string()),
            Slot::Screen => Some("<Shift>Print".to_string()),
            Slot::Delay => None,
        };
        assert_eq!(
            find_conflict(Slot::Delay, "print", &cur),
            Some(Slot::Region)
        );
        assert_eq!(
            find_conflict(Slot::Region, "Print", &cur),
            None,
            "o próprio atalho não conflita"
        );
        assert_eq!(find_conflict(Slot::Delay, "<Control>Print", &cur), None);
    }

    #[test]
    fn command_paths_are_quoted_when_needed() {
        assert_eq!(shell_quote("/usr/bin/recorte"), "/usr/bin/recorte");
        assert_eq!(
            shell_quote("/home/a b/.local/bin/recorte"),
            "'/home/a b/.local/bin/recorte'"
        );
        assert_eq!(shell_quote("/home/o'k/recorte"), "'/home/o'\\''k/recorte'");
    }
}
