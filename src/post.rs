// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Depois de confirmar a captura: salvar, copiar e avisar.
//!
//! Copiar e notificar dependem de um processo vivo (o dono do clipboard e quem recebe o clique
//! nos botões da notificação). Em vez de deixar o editor aberto, um processo filho minúsculo,
//! sem janela (`recorte --post`), assume isso e sai sozinho em segundos.

use crate::config::{Config, Files};
use crate::files;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::PathBuf;

/// O que o processo filho deve fazer com a imagem.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Plan {
    pub copy: bool,
    /// Arquivo já gravado, se houver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<PathBuf>,
    /// Texto a copiar em vez de imagem (ex.: código hex da cor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub notify: bool,
    pub preview: bool,
    /// Para o botão "Salvar" da notificação.
    pub files: Files,
}

/// Qual comportamento aplicar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Copiar (Ctrl+C, botão ou Enter, se for a ação principal): o que estiver ligado em
    /// Configurações > Geral.
    Primary,
    /// Botão Salvar: só grava o arquivo.
    SaveOnly,
}

/// Decide, pelas configurações, o que fazer: (salvar, copiar).
pub fn decide(cfg: &Config, action: Action) -> (bool, bool) {
    match action {
        Action::Primary => {
            let save = cfg.after.save;
            // Sem nenhuma ação ligada, copiar é o comportamento mais seguro.
            (save, cfg.after.copy || !save)
        }
        Action::SaveOnly => (true, false),
    }
}

/// Salva (se for o caso) e entrega o resto ao processo filho. Devolve o arquivo gravado.
pub fn finish(img: &RgbaImage, cfg: &Config, action: Action) -> Result<Option<PathBuf>, String> {
    let (save, copy) = decide(cfg, action);
    let saved = if save {
        Some(files::save(img, &cfg.files)?)
    } else {
        None
    };
    let plan = Plan {
        copy,
        saved: saved.clone(),
        text: None,
        notify: cfg.after.notify,
        preview: cfg.after.notify_preview,
        files: cfg.files.clone(),
    };
    run(img, &plan)?;
    if cfg.after.feedback {
        crate::feedback::shutter();
    }
    Ok(saved)
}

/// Salva em um caminho escolhido pelo usuário e notifica/dá feedback.
pub fn finish_at(img: &RgbaImage, cfg: &Config, path: &std::path::Path) -> Result<PathBuf, String> {
    let saved = files::save_to(img, path, cfg.files.quality, cfg.files.format)?;
    let plan = Plan {
        copy: false,
        saved: Some(saved.clone()),
        text: None,
        notify: cfg.after.notify,
        preview: cfg.after.notify_preview,
        files: cfg.files.clone(),
    };
    run(img, &plan)?;
    if cfg.after.feedback {
        crate::feedback::shutter();
    }
    Ok(saved)
}

/// Copia um código de cor para a área de transferência via processo filho e notifica.
pub fn finish_color(hex: &str, cfg: &Config) -> Result<(), String> {
    let plan = Plan {
        copy: true,
        saved: None,
        text: Some(hex.to_string()),
        notify: cfg.after.notify,
        preview: false,
        files: cfg.files.clone(),
    };
    let empty = RgbaImage::new(0, 0);
    run(&empty, &plan)
}

#[cfg(target_os = "linux")]
fn run(img: &RgbaImage, plan: &Plan) -> Result<(), String> {
    if !plan.copy && !plan.notify {
        return Ok(());
    }
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .arg("--post")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| format!("não consegui iniciar o processo pós-captura: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("sem stdin")?;
    write_payload(&mut stdin, plan, img)
}

#[cfg(not(target_os = "linux"))]
fn run(img: &RgbaImage, plan: &Plan) -> Result<(), String> {
    if let Some(txt) = &plan.text {
        crate::clip::copy_text(txt)?;
    } else if plan.copy {
        crate::clip::copy(img)?;
    }
    Ok(())
}

/// Formato: [u32 tamanho do cabeçalho][cabeçalho TOML][u32 largura][u32 altura][pixels RGBA].
pub fn write_payload<W: Write>(w: &mut W, plan: &Plan, img: &RgbaImage) -> Result<(), String> {
    let header = toml::to_string(plan).map_err(|e| e.to_string())?;
    let e = |e: std::io::Error| e.to_string();
    w.write_all(&(header.len() as u32).to_le_bytes())
        .map_err(e)?;
    w.write_all(header.as_bytes()).map_err(e)?;
    w.write_all(&img.width().to_le_bytes()).map_err(e)?;
    w.write_all(&img.height().to_le_bytes()).map_err(e)?;
    w.write_all(img.as_raw()).map_err(e)
}

pub fn read_payload<R: Read>(r: &mut R) -> Result<(Plan, RgbaImage), String> {
    let e = |e: std::io::Error| e.to_string();
    let mut n = [0u8; 4];
    r.read_exact(&mut n).map_err(e)?;
    let hlen = u32::from_le_bytes(n) as usize;
    if hlen > 1 << 20 {
        return Err("cabeçalho grande demais".into());
    }
    let mut header = vec![0u8; hlen];
    r.read_exact(&mut header).map_err(e)?;
    let plan: Plan = toml::from_str(std::str::from_utf8(&header).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    let mut dims = [0u8; 8];
    r.read_exact(&mut dims).map_err(e)?;
    let (w, h) = (
        u32::from_le_bytes(dims[..4].try_into().unwrap()),
        u32::from_le_bytes(dims[4..].try_into().unwrap()),
    );
    let len = (w as usize)
        .checked_mul(h as usize)
        .and_then(|p| p.checked_mul(4))
        .filter(|l| *l <= 1 << 31)
        .ok_or("imagem grande demais")?;
    let mut px = vec![0u8; len];
    r.read_exact(&mut px).map_err(e)?;
    let img = RgbaImage::from_raw(w, h, px).ok_or("dimensões não batem com os pixels")?;
    Ok((plan, img))
}

/// Ponto de entrada do processo filho (`recorte --post`).
#[cfg(target_os = "linux")]
pub fn child_main() {
    use std::sync::Arc;
    let Ok((plan, img)) = read_payload(&mut std::io::stdin().lock()) else {
        return;
    };
    let img = Arc::new(img);

    let clip = if let Some(txt) = plan.text.clone() {
        Some(std::thread::spawn(move || crate::clip::hold_text(&txt)))
    } else {
        plan.copy.then(|| {
            let img = Arc::clone(&img);
            std::thread::spawn(move || crate::clip::hold(&img))
        })
    };
    if plan.notify {
        if let Some(txt) = &plan.text {
            crate::notify::simple(crate::i18n::t("Cor copiada."), txt);
        } else {
            crate::notify::after_capture(&plan, &img);
        }
    }
    // Segue vivo só enquanto o clipboard for nosso.
    if let Some(t) = clip {
        let _ = t.join();
    }
}

#[cfg(not(target_os = "linux"))]
pub fn child_main() {}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn plan() -> Plan {
        Plan {
            copy: true,
            saved: Some(PathBuf::from("/tmp/x/a.png")),
            text: None,
            notify: true,
            preview: false,
            files: Files::default(),
        }
    }

    #[test]
    fn payload_roundtrip() {
        let img = RgbaImage::from_fn(7, 5, |x, y| Rgba([x as u8, y as u8, 9, 255]));
        let mut buf = vec![];
        write_payload(&mut buf, &plan(), &img).unwrap();
        let (p, back) = read_payload(&mut buf.as_slice()).unwrap();
        assert_eq!(p, plan());
        assert_eq!(back, img);
    }

    #[test]
    fn payload_without_saved_file() {
        let mut pl = plan();
        pl.saved = None;
        let img = RgbaImage::new(2, 2);
        let mut buf = vec![];
        write_payload(&mut buf, &pl, &img).unwrap();
        assert_eq!(read_payload(&mut buf.as_slice()).unwrap().0, pl);
    }

    #[test]
    fn truncated_or_hostile_payloads_are_errors() {
        let img = RgbaImage::new(4, 4);
        let mut buf = vec![];
        write_payload(&mut buf, &plan(), &img).unwrap();
        assert!(
            read_payload(&mut &buf[..buf.len() - 1]).is_err(),
            "pixels faltando"
        );
        assert!(read_payload(&mut &buf[..3]).is_err());
        assert!(read_payload(&mut [0u8; 0].as_slice()).is_err());
        // Cabeçalho que declara tamanho absurdo.
        assert!(read_payload(&mut [0xff, 0xff, 0xff, 0x7f, 1, 2].as_slice()).is_err());
        // Dimensões gigantes não alocam memória.
        let mut evil = vec![];
        let header = toml::to_string(&plan()).unwrap();
        evil.extend((header.len() as u32).to_le_bytes());
        evil.extend(header.as_bytes());
        evil.extend(u32::MAX.to_le_bytes());
        evil.extend(u32::MAX.to_le_bytes());
        assert!(read_payload(&mut evil.as_slice()).is_err());
    }

    #[test]
    fn decide_follows_the_settings() {
        let mut c = Config::default();
        assert_eq!(
            decide(&c, Action::Primary),
            (false, true),
            "padrão: só copia"
        );
        c.after.save = true;
        assert_eq!(decide(&c, Action::Primary), (true, true));
        c.after.copy = false;
        assert_eq!(decide(&c, Action::Primary), (true, false));
        c.after.save = false;
        assert_eq!(
            decide(&c, Action::Primary),
            (false, true),
            "nenhuma ação ligada: copia"
        );
        assert_eq!(decide(&c, Action::SaveOnly), (true, false));
    }
}
