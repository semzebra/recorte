// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Levar a captura para fora do editor: abrir em outro programa e fixar na tela.
//!
//! Os dois rodam em um processo filho (`--open-with` e `--pin`), para o editor fechar na hora
//! e a janela ou o seletor continuarem vivos sem ele.

use image::RgbaImage;
use std::path::{Path, PathBuf};

/// Pasta de arquivos temporários (`~/.cache/recorte`). Sem pasta de cache do usuário não há
/// lugar seguro: uma pasta comum em `/tmp` poderia ter sido criada por outro usuário.
pub fn cache_dir() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("recorte"))
}

/// Cria (se preciso) a pasta de cache, acessível só pelo dono: as capturas podem ter dados
/// sensíveis, e a pasta `~/.cache` nem sempre é fechada.
pub fn private_cache_dir() -> Result<PathBuf, String> {
    let dir = cache_dir().ok_or("sem pasta de cache do usuário")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    Ok(dir)
}

/// O arquivo é um temporário nosso (`PREFIXO-*.png` direto na pasta de cache)?
/// Só esses podem ser apagados por quem os recebe na linha de comando.
pub fn is_temp(path: &Path, prefix: &str) -> bool {
    let Some(dir) = cache_dir() else { return false };
    let named = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with(&format!("{prefix}-")) && n.ends_with(".png"));
    let inside = match (
        path.parent().map(std::fs::canonicalize),
        std::fs::canonicalize(&dir),
    ) {
        (Some(Ok(p)), Ok(d)) => p == d,
        _ => false,
    };
    named && inside
}

/// Grava a imagem como PNG na pasta de cache e devolve o caminho.
pub fn save_temp(img: &RgbaImage, prefix: &str) -> Result<PathBuf, String> {
    let dir = private_cache_dir()?;
    let stamp = jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S-%3f");
    let path = dir.join(format!("{prefix}-{stamp}.png"));
    img.save_with_format(&path, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// Apaga capturas temporárias com mais de um dia (o programa externo pode ter ficado com elas).
pub fn clean_old() {
    let Some(Ok(rd)) = cache_dir().map(std::fs::read_dir) else {
        return;
    };
    let limit = std::time::Duration::from_secs(24 * 3600);
    for e in rd.flatten() {
        let p = e.path();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > limit);
        let ours = p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("aberta-") && n.ends_with(".png"));
        if old && ours {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Inicia este mesmo programa com `flag ARQUIVO`, solto do editor.
pub fn spawn_child(flag: &str, file: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(exe);
    cmd.arg(flag)
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// `recorte --open-with ARQUIVO`: mostra o seletor de programas do sistema e abre o arquivo.
/// Sem portal, abre com o programa padrão (`xdg-open`).
pub fn open_with(path: &Path) {
    clean_old();
    #[cfg(target_os = "linux")]
    {
        if portal_open(path).is_ok() {
            return;
        }
        let _ = std::process::Command::new("xdg-open").arg(path).status();
    }
    #[cfg(not(target_os = "linux"))]
    let _ = path;
}

#[cfg(target_os = "linux")]
fn portal_open(path: &Path) -> Result<(), String> {
    use ashpd::desktop::open_uri::OpenFileRequest;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    pollster::block_on(async {
        OpenFileRequest::default()
            .ask(true)
            .send_file(&file)
            .await?
            .response()
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_png_is_written_and_readable() {
        let img = RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255]));
        let p = save_temp(&img, "teste-externo").unwrap();
        let back = image::open(&p).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (3, 2));
        assert_eq!(back.get_pixel(0, 0).0, [1, 2, 3, 255]);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn only_our_old_files_are_cleaned() {
        // clean_old só olha "aberta-*.png"; arquivos de outro nome nunca são tocados.
        let dir = private_cache_dir().unwrap();
        let other = dir.join(format!("naomexer-{}.png", std::process::id()));
        std::fs::write(&other, b"x").unwrap();
        clean_old();
        assert!(other.exists());
        let _ = std::fs::remove_file(other);
    }

    #[test]
    fn only_our_temp_files_count_as_temp() {
        let img = RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255]));
        let ours = save_temp(&img, "fixada").unwrap();
        assert!(is_temp(&ours, "fixada"));
        assert!(!is_temp(&ours, "aberta"), "prefixo errado");
        // Mesmo nome fora da pasta de cache: não é nosso.
        let outside = std::env::temp_dir().join(ours.file_name().unwrap());
        assert!(!is_temp(&outside, "fixada"));
        assert!(!is_temp(Path::new("/etc/passwd"), "fixada"));
        let _ = std::fs::remove_file(ours);
    }

    #[cfg(unix)]
    #[test]
    fn cache_dir_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = private_cache_dir().unwrap();
        let mode = std::fs::metadata(dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }
}
