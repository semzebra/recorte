// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

use image::RgbaImage;

/// Captura a tela inteira (todos os monitores) e devolve a imagem em pixels físicos.
#[cfg(target_os = "linux")]
pub fn capture() -> Result<RgbaImage, String> {
    // Sessão X11 pura: lê a tela direto do servidor, sem portal (mais rápido e
    // funciona onde o portal não oferece captura, como no Cinnamon/Mint).
    if x11::is_pure_x11() {
        match x11::capture() {
            Ok(img) => return Ok(img),
            Err(e) => eprintln!("recorte: captura X11 falhou ({e}); tentando o portal"),
        }
    }
    capture_portal()
}

#[cfg(target_os = "linux")]
fn capture_portal() -> Result<RgbaImage, String> {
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

/// Captura direta no X11 (janela raiz, todos os monitores de uma vez).
#[cfg(target_os = "linux")]
mod x11 {
    use image::RgbaImage;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat, ImageOrder};

    /// Só vale em X11 de verdade: no XWayland a janela raiz volta preta.
    pub fn is_pure_x11() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_some()
    }

    /// Converte pixels 32 bpp (B,G,R,X em little-endian) para RGBA opaco.
    pub fn bgrx_to_rgba(src: &[u8], dst: &mut Vec<u8>) {
        for px in src.chunks_exact(4) {
            dst.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
    }

    pub fn capture() -> Result<RgbaImage, String> {
        let (conn, num) = x11rb::connect(None).map_err(|e| e.to_string())?;
        let setup = conn.setup();
        let screen = &setup.roots[num];
        let (w, h) = (
            screen.width_in_pixels as usize,
            screen.height_in_pixels as usize,
        );

        let fmt = setup
            .pixmap_formats
            .iter()
            .find(|f| f.depth == screen.root_depth)
            .ok_or("formato de pixel desconhecido")?;
        if fmt.bits_per_pixel != 32 || setup.image_byte_order != ImageOrder::LSB_FIRST {
            return Err(format!(
                "formato de pixel não suportado ({} bpp)",
                fmt.bits_per_pixel
            ));
        }

        // Faixas de até ~4 MB: evita respostas gigantes em telas 4K+.
        let rows_per_chunk = ((4 << 20) / (w * 4)).max(1);
        let mut rgba = Vec::with_capacity(w * h * 4);
        let mut y = 0;
        while y < h {
            let rows = rows_per_chunk.min(h - y);
            let reply = conn
                .get_image(
                    ImageFormat::Z_PIXMAP,
                    screen.root,
                    0,
                    y as i16,
                    w as u16,
                    rows as u16,
                    !0,
                )
                .map_err(|e| e.to_string())?
                .reply()
                .map_err(|e| e.to_string())?;
            if reply.data.len() < w * rows * 4 {
                return Err("o servidor devolveu menos pixels que o esperado".into());
            }
            bgrx_to_rgba(&reply.data[..w * rows * 4], &mut rgba);
            y += rows;
        }
        crate::mark("captura X11 concluída");
        RgbaImage::from_raw(w as u32, h as u32, rgba).ok_or_else(|| "imagem inválida".into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Precisa de um servidor X (`cargo test -- --ignored`); não abre janelas.
        #[test]
        #[ignore]
        fn captura_real_do_servidor_x() {
            if !is_pure_x11() {
                eprintln!("sessão não é X11 puro (XWayland recusa GetImage); ignorado");
                return;
            }
            let img = capture().expect("captura");
            assert!(img.width() > 0 && img.height() > 0);
            assert!(img.pixels().all(|p| p.0[3] == 255));
        }

        #[test]
        fn converte_bgrx_para_rgba_opaco() {
            let mut out = Vec::new();
            bgrx_to_rgba(&[10, 20, 30, 0, 1, 2, 3, 7], &mut out);
            assert_eq!(out, [30, 20, 10, 255, 3, 2, 1, 255]);
        }
    }
}
