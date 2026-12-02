// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

use image::RgbaImage;

/// Captura a tela inteira (todos os monitores) e devolve a imagem em pixels físicos.
#[cfg(target_os = "linux")]
pub fn capture() -> Result<RgbaImage, String> {
    use ashpd::desktop::screenshot::Screenshot;

    let resp = pollster::block_on(async {
        Screenshot::request()
            .interactive(false)
            .send()
            .await?
            .response()
    })
    .map_err(|e| format!("portal de captura falhou: {e}"))?;

    crate::mark("portal respondeu (arquivo gravado pelo GNOME)");
    let path = url::Url::parse(&resp.uri().to_string())
        .ok()
        .and_then(|u| u.to_file_path().ok())
        .ok_or("o portal devolveu uma URI que não é arquivo")?;
    let img = image::open(&path)
        .map_err(|e| format!("não consegui ler {}: {e}", path.display()))?
        .to_rgba8();
    crate::mark("PNG decodificado");
    // O portal grava um arquivo na pasta de imagens; é só um intermediário.
    let _ = std::fs::remove_file(&path);
    Ok(img)
}

#[cfg(windows)]
pub fn capture() -> Result<RgbaImage, String> {
    let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let m = monitors.first().ok_or("nenhum monitor encontrado")?;
    m.capture_image().map_err(|e| e.to_string())
}
