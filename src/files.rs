// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Onde e como o arquivo da captura é salvo: nome, pasta, formato e qualidade.

use crate::config::{Files, Format};
use image::buffer::ConvertBuffer;
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use image::{codecs::jpeg::JpegEncoder, codecs::png::PngEncoder, codecs::webp::WebPEncoder};
use jiff::ZonedDateTime;
use std::path::{Path, PathBuf};

/// Troca {data}, {hora} e {contador} no modelo do nome.
pub fn expand(template: &str, now: &ZonedDateTime, counter: u32) -> String {
    template
        .replace("{data}", &now.strftime("%Y-%m-%d").to_string())
        .replace("{hora}", &now.strftime("%H-%M-%S").to_string())
        .replace("{contador}", &counter.to_string())
}

/// Tira o que não pode estar num nome de arquivo.
pub fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim().trim_matches('.').trim().to_string();
    if s.is_empty() { "Captura".into() } else { s }
}

/// Caminho do arquivo a gravar. Nunca devolve um que já exista (`exists` decide).
pub fn target_path(cfg: &Files, now: &ZonedDateTime, exists: &dyn Fn(&Path) -> bool) -> PathBuf {
    let mut dir = cfg.resolved_dir();
    if cfg.month_folders {
        dir = dir.join(now.strftime("%Y-%m").to_string());
    }
    let ext = cfg.format.ext();
    let has_counter = cfg.name.contains("{contador}");
    let make = |counter: u32| {
        dir.join(format!(
            "{}.{ext}",
            sanitize(&expand(&cfg.name, now, counter))
        ))
    };

    if has_counter {
        let mut n = 1;
        loop {
            let p = make(n);
            if !exists(&p) {
                return p;
            }
            n += 1;
        }
    }
    let first = make(1);
    if !exists(&first) {
        return first;
    }
    // Mesmo nome (duas capturas no mesmo segundo): acrescenta _2, _3…
    let stem = sanitize(&expand(&cfg.name, now, 1));
    let mut n = 2;
    loop {
        let p = dir.join(format!("{stem}_{n}.{ext}"));
        if !exists(&p) {
            return p;
        }
        n += 1;
    }
}

pub fn encode(img: &RgbaImage, format: Format, quality: u8) -> Result<Vec<u8>, String> {
    let (w, h) = img.dimensions();
    let mut out = Vec::new();
    match format {
        Format::Png => PngEncoder::new(&mut out)
            .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
            .map_err(|e| e.to_string())?,
        Format::Jpg => {
            // Converte direto, sem copiar a imagem RGBA inteira antes.
            let rgb: image::RgbImage = img.convert();
            JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100))
                .write_image(rgb.as_raw(), w, h, ExtendedColorType::Rgb8)
                .map_err(|e| e.to_string())?;
        }
        Format::Webp => WebPEncoder::new_lossless(&mut out)
            .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
            .map_err(|e| e.to_string())?,
    }
    Ok(out)
}

/// Infere o formato pela extensão do arquivo, caindo no padrão se não reconhecer.
pub fn format_for_path(path: &Path, fallback: Format) -> Format {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => Format::Png,
        Some("jpg" | "jpeg") => Format::Jpg,
        Some("webp") => Format::Webp,
        _ => fallback,
    }
}

/// Grava a imagem em um caminho explícito (escolhido pelo usuário ou CLI).
pub fn save_to(
    img: &RgbaImage,
    path: &Path,
    quality: u8,
    fallback_fmt: Format,
) -> Result<PathBuf, String> {
    let fmt = format_for_path(path, fallback_fmt);
    let bytes = encode(img, fmt, quality)?;
    if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
    }
    std::fs::write(path, &bytes)
        .map_err(|e| format!("não consegui gravar {}: {e}", path.display()))?;
    Ok(path.to_path_buf())
}

/// Grava a imagem conforme a configuração e devolve o caminho.
pub fn save(img: &RgbaImage, cfg: &Files) -> Result<PathBuf, String> {
    use std::io::Write;
    let bytes = encode(img, cfg.format, cfg.quality)?;
    // `create_new` nunca sobrescreve: se outro arquivo surgiu com o mesmo nome entre escolher
    // o nome e gravar (ou é um link), tenta o próximo nome livre.
    let mut tries = 0;
    loop {
        let path = target_path(cfg, &ZonedDateTime::now(), &|p| {
            p.exists() || p.is_symlink()
        });
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
        }
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                f.write_all(&bytes)
                    .map_err(|e| format!("não consegui gravar {}: {e}", path.display()))?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tries < 5 => tries += 1,
            Err(e) => return Err(format!("não consegui gravar {}: {e}", path.display())),
        }
    }
}

/// Nome de exemplo para a prévia na tela de configurações.
pub fn preview(cfg: &Files) -> String {
    let p = target_path(cfg, &ZonedDateTime::now(), &|_| false);
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn when() -> ZonedDateTime {
        jiff::civil::date(2026, 12, 2)
            .at(10, 32, 15, 0)
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .unwrap()
    }

    fn cfg(name: &str) -> Files {
        Files {
            dir: "/tmp/caps".into(),
            name: name.into(),
            ..Files::default()
        }
    }

    #[test]
    fn expands_tokens() {
        assert_eq!(
            expand("Captura_{data}_{hora}", &when(), 1),
            "Captura_2026-12-02_10-32-15"
        );
        assert_eq!(expand("img{contador}", &when(), 7), "img7");
        assert_eq!(expand("{desconhecido}", &when(), 1), "{desconhecido}");
    }

    #[test]
    fn sanitize_blocks_path_tricks() {
        assert_eq!(sanitize("a/b\\c"), "a-b-c");
        let s = sanitize("../../etc/passwd");
        assert!(!s.contains('/') && !s.starts_with('.'), "{s}");
        assert_eq!(sanitize("   "), "Captura");
        assert_eq!(sanitize(""), "Captura");
        assert_eq!(sanitize("ok: nome?"), "ok- nome-");
    }

    #[test]
    fn default_path() {
        let p = target_path(&cfg("Captura_{data}_{hora}"), &when(), &|_| false);
        assert_eq!(
            p,
            PathBuf::from("/tmp/caps/Captura_2026-12-02_10-32-15.png")
        );
    }

    #[test]
    fn month_folders_and_format() {
        let mut c = cfg("x");
        c.month_folders = true;
        c.format = Format::Jpg;
        assert_eq!(
            target_path(&c, &when(), &|_| false),
            PathBuf::from("/tmp/caps/2026-12/x.jpg")
        );
    }

    #[test]
    fn counter_picks_first_free_number() {
        let taken = [
            PathBuf::from("/tmp/caps/foto1.png"),
            PathBuf::from("/tmp/caps/foto2.png"),
        ];
        let p = target_path(&cfg("foto{contador}"), &when(), &|p| {
            taken.iter().any(|t| t == p)
        });
        assert_eq!(p, PathBuf::from("/tmp/caps/foto3.png"));
    }

    #[test]
    fn never_overwrites_without_counter() {
        let taken = [
            PathBuf::from("/tmp/caps/x.png"),
            PathBuf::from("/tmp/caps/x_2.png"),
        ];
        let p = target_path(&cfg("x"), &when(), &|p| taken.iter().any(|t| t == p));
        assert_eq!(p, PathBuf::from("/tmp/caps/x_3.png"));
    }

    #[test]
    fn name_cannot_escape_the_folder() {
        let p = target_path(&cfg("../../fora"), &when(), &|_| false);
        assert!(p.starts_with("/tmp/caps"), "{p:?}");
    }

    fn sample() -> RgbaImage {
        RgbaImage::from_fn(64, 48, |x, y| {
            Rgba([(x * 4) as u8, (y * 5) as u8, 128, 255])
        })
    }

    #[test]
    fn encodes_all_formats_and_decodes_back() {
        for f in [Format::Png, Format::Jpg, Format::Webp] {
            let bytes = encode(&sample(), f, 90).unwrap();
            let back = image::load_from_memory(&bytes).unwrap_or_else(|e| panic!("{f:?}: {e}"));
            assert_eq!((back.width(), back.height()), (64, 48), "{f:?}");
        }
    }

    #[test]
    fn png_and_webp_are_lossless_jpg_is_not() {
        let img = sample();
        for f in [Format::Png, Format::Webp] {
            let back = image::load_from_memory(&encode(&img, f, 90).unwrap())
                .unwrap()
                .to_rgba8();
            assert_eq!(back, img, "{f:?}");
        }
        let jpg = image::load_from_memory(&encode(&img, Format::Jpg, 50).unwrap())
            .unwrap()
            .to_rgba8();
        assert_ne!(jpg, img);
    }

    #[test]
    fn jpg_quality_changes_size() {
        let noisy = RgbaImage::from_fn(128, 128, |x, y| {
            Rgba([(x * 31 + y * 17) as u8, (x * 7) as u8, (y * 13) as u8, 255])
        });
        let high = encode(&noisy, Format::Jpg, 95).unwrap().len();
        let low = encode(&noisy, Format::Jpg, 20).unwrap().len();
        assert!(low < high, "{low} < {high}");
    }

    #[test]
    fn saves_to_disk_creating_folders() {
        let dir = std::env::temp_dir().join(format!("recorte-files-{}", std::process::id()));
        let c = Files {
            dir: dir.join("a/b").to_string_lossy().into(),
            name: "t{contador}".into(),
            ..Files::default()
        };
        let p1 = save(&sample(), &c).unwrap();
        let p2 = save(&sample(), &c).unwrap();
        assert_ne!(p1, p2, "o contador evita sobrescrever");
        assert!(p1.exists() && p2.exists());
        assert_eq!(image::open(&p1).unwrap().width(), 64);
        let _ = std::fs::remove_dir_all(dir);
    }
}
