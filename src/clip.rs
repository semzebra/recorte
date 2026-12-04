// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Área de transferência.

use image::RgbaImage;

/// Põe a imagem no clipboard e **bloqueia** até que outro programa copie algo.
///
/// No Linux o dono do clipboard precisa continuar vivo para entregar os dados; quem chama
/// (o processo filho de `post`) fica rodando só até isso acontecer.
#[cfg(target_os = "linux")]
pub fn hold(img: &RgbaImage) {
    use arboard::SetExtLinux;
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set().wait().image(arboard::ImageData {
            width: img.width() as usize,
            height: img.height() as usize,
            bytes: img.as_raw().into(),
        });
    }
}

/// Põe um texto no clipboard e **bloqueia** até que outro programa copie algo.
#[cfg(target_os = "linux")]
pub fn hold_text(text: &str) {
    use arboard::SetExtLinux;
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set().wait().text(text.to_string());
    }
}

/// Fora do Linux o sistema guarda a imagem; não precisa de processo vivo.
#[cfg(not(target_os = "linux"))]
pub fn copy(img: &RgbaImage) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_image(arboard::ImageData {
        width: img.width() as usize,
        height: img.height() as usize,
        bytes: img.as_raw().into(),
    })
    .map_err(|e| e.to_string())
}

#[cfg(not(target_os = "linux"))]
pub fn copy_text(text: &str) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(text.to_string()).map_err(|e| e.to_string())
}
