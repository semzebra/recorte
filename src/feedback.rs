// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Aviso de que a captura foi feita (som de obturador), dado só quando o usuário copia ou
//! salva, não quando abre o Recorte. O clarão na tela é desenhado pelo editor (`app`).

/// Duração do clarão no editor, em milissegundos.
pub const FLASH_MS: u64 = 180;

/// Toca o som de obturador sem esperar (e sem travar se não houver player ou som).
#[cfg(target_os = "linux")]
pub fn shutter() {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    const SOUND: &str = "/usr/share/sounds/freedesktop/stereo/camera-shutter.oga";
    let players: [(&str, &[&str]); 3] = [
        ("canberra-gtk-play", &["-i", "camera-shutter"]),
        ("paplay", &[SOUND]),
        ("pw-play", &[SOUND]),
    ];
    for (bin, args) in players {
        let started = Command::new(bin)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn();
        if started.is_ok() {
            return;
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn shutter() {}

/// Opacidade do clarão (0 a 1) `elapsed_ms` depois de começar: nasce forte e some suavemente.
pub fn flash_alpha(elapsed_ms: u64) -> f32 {
    if elapsed_ms >= FLASH_MS {
        return 0.0;
    }
    let t = elapsed_ms as f32 / FLASH_MS as f32;
    0.85 * (1.0 - t) * (1.0 - t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clarao_comeca_forte_e_termina_em_zero() {
        assert!(flash_alpha(0) > 0.8);
        assert!(flash_alpha(FLASH_MS / 2) < flash_alpha(0));
        assert_eq!(flash_alpha(FLASH_MS), 0.0);
        assert_eq!(flash_alpha(FLASH_MS * 3), 0.0);
    }
}
