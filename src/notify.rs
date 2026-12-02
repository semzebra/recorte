// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Notificações: aviso depois de capturar (com miniatura e botões) e contagem do atraso.

use crate::i18n::{t, tf};
use crate::post::Plan;

/// Título da notificação conforme o que foi feito.
pub fn summary(plan: &Plan) -> &'static str {
    match (plan.copy, plan.saved.is_some()) {
        (true, true) => t("Captura copiada e salva"),
        (true, false) => t("Captura copiada"),
        (false, true) => t("Captura salva"),
        (false, false) => t("Captura pronta"),
    }
}

pub fn body(plan: &Plan, w: u32, h: u32) -> String {
    let mut s = format!("{w} × {h} px");
    if let Some(name) = plan.saved.as_ref().and_then(|p| p.file_name()) {
        s.push('\n');
        s.push_str(&name.to_string_lossy());
    }
    s
}

/// Botões (identificador, rótulo). "default" é o clique na própria notificação.
pub fn actions(plan: &Plan) -> Vec<(&'static str, &'static str)> {
    if plan.saved.is_some() {
        vec![("default", t("Abrir")), ("open-folder", t("Abrir pasta"))]
    } else {
        vec![("save", t("Salvar"))]
    }
}

/// Tamanho da miniatura: cabe em `max` x `max` sem ampliar nem distorcer.
pub fn thumb_size(w: u32, h: u32, max: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (1, 1);
    }
    let scale = (max as f32 / w.max(h) as f32).min(1.0);
    (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    )
}

#[cfg(target_os = "linux")]
pub use linux::{after_capture, countdown, simple};

#[cfg(not(target_os = "linux"))]
pub fn after_capture(_: &Plan, _: &image::RgbaImage) {}
#[cfg(not(target_os = "linux"))]
pub fn countdown(secs: u32) {
    std::thread::sleep(std::time::Duration::from_secs(secs as u64));
}
#[cfg(not(target_os = "linux"))]
pub fn simple(_: &str, _: &str) {}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use image::RgbaImage;
    use notify_rust::{Hint, Notification, Timeout};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::mpsc;
    use std::time::Duration;

    fn base() -> Notification {
        let mut n = Notification::new();
        n.appname("Recorte")
            .icon("recorte")
            .hint(Hint::DesktopEntry("recorte".into()))
            // Só o aviso na tela: não fica guardado na lista de notificações do GNOME.
            .hint(Hint::Transient(true));
        n
    }

    fn open(path: &Path) {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }

    fn write_thumbnail(img: &RgbaImage) -> Option<PathBuf> {
        let (tw, th) = thumb_size(img.width(), img.height(), 360);
        let thumb = image::imageops::thumbnail(img, tw, th);
        let dir = dirs::cache_dir()?.join("recorte");
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join("preview.png");
        thumb.save(&path).ok()?;
        Some(path)
    }

    /// Notificação simples, sem botões (avisos e erros).
    pub fn simple(summary: &str, body: &str) {
        let _ = base()
            .summary(summary)
            .body(body)
            .timeout(Timeout::Milliseconds(5000))
            .show();
    }

    /// Mostra "Capturando em N s" e a retira antes do print, para não aparecer na imagem.
    pub fn countdown(secs: u32) {
        let total = Duration::from_secs(secs as u64);
        if secs < 2 {
            std::thread::sleep(total);
            return;
        }
        // Margem para a animação de saída do aviso terminar antes de capturar.
        let margin = Duration::from_millis(700);
        let visible = total.saturating_sub(margin);
        let handle = base()
            .summary(&tf(
                "Capturando em {secs} s",
                &[("secs", &secs.to_string())],
            ))
            .body(t("Prepare a tela. Este aviso some antes do print."))
            .timeout(Timeout::Milliseconds(visible.as_millis() as u32))
            .show()
            .ok();
        std::thread::sleep(visible);
        if let Some(h) = handle {
            h.close();
        }
        std::thread::sleep(margin);
    }

    /// Mostra a notificação com miniatura e botões e trata o clique por alguns segundos.
    pub fn after_capture(plan: &Plan, img: &RgbaImage) {
        let (w, h) = img.dimensions();
        let thumb = plan.preview.then(|| write_thumbnail(img)).flatten();

        let mut n = base();
        n.summary(summary(plan))
            .body(&body(plan, w, h))
            .timeout(Timeout::Milliseconds(8000));
        if let Some(t) = &thumb {
            n.image_path(&t.to_string_lossy());
        }
        for (id, label) in actions(plan) {
            n.action(id, label);
        }
        if let Ok(handle) = n.show() {
            // wait_for_action bloqueia até a notificação fechar; um prazo evita ficar vivo à toa.
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                handle.wait_for_action(|a| {
                    let _ = tx.send(a.to_string());
                })
            });
            if let Ok(action) = rx.recv_timeout(Duration::from_secs(12)) {
                match action.as_str() {
                    "default" => {
                        if let Some(p) = &plan.saved {
                            open(p);
                        }
                    }
                    "open-folder" => {
                        if let Some(dir) = plan.saved.as_ref().and_then(|p| p.parent()) {
                            open(dir);
                        }
                    }
                    "save" => match crate::files::save(img, &plan.files) {
                        Ok(p) => simple(
                            t("Captura salva"),
                            &p.file_name()
                                .map(|f| f.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                        ),
                        Err(e) => simple(t("Não foi possível salvar"), &e),
                    },
                    _ => {}
                }
            }
        }
        if let Some(t) = thumb {
            let _ = std::fs::remove_file(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Files;
    use std::path::PathBuf;

    fn plan(copy: bool, saved: bool) -> Plan {
        Plan {
            copy,
            saved: saved.then(|| PathBuf::from("/tmp/Capturas/Captura_1.png")),
            notify: true,
            preview: true,
            files: Files::default(),
        }
    }

    #[test]
    fn summary_matches_what_happened() {
        assert_eq!(summary(&plan(true, false)), "Captura copiada");
        assert_eq!(summary(&plan(true, true)), "Captura copiada e salva");
        assert_eq!(summary(&plan(false, true)), "Captura salva");
        assert_eq!(summary(&plan(false, false)), "Captura pronta");
    }

    #[test]
    fn body_has_size_and_file_name() {
        assert_eq!(body(&plan(true, false), 1920, 1080), "1920 × 1080 px");
        assert_eq!(
            body(&plan(true, true), 800, 600),
            "800 × 600 px\nCaptura_1.png"
        );
    }

    #[test]
    fn actions_depend_on_whether_a_file_exists() {
        let saved: Vec<_> = actions(&plan(true, true)).iter().map(|a| a.0).collect();
        assert_eq!(saved, ["default", "open-folder"]);
        let unsaved: Vec<_> = actions(&plan(true, false)).iter().map(|a| a.0).collect();
        assert_eq!(unsaved, ["save"], "sem arquivo, o botão é Salvar");
    }

    #[test]
    fn thumbnails_keep_proportion_and_never_upscale() {
        assert_eq!(thumb_size(3200, 1600, 360), (360, 180));
        assert_eq!(thumb_size(1000, 2000, 360), (180, 360));
        assert_eq!(thumb_size(100, 50, 360), (100, 50), "não amplia");
        assert_eq!(thumb_size(0, 0, 360), (1, 1));
        assert_eq!(thumb_size(10000, 1, 360), (360, 1), "nunca zero");
    }
}
