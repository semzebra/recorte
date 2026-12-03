// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Uma captura por vez: se o Recorte já está capturando, apertar o atalho de novo não abre
//! outra captura por cima (que fotografaria a própria ferramenta).
//!
//! Usa um arquivo com o PID em `$XDG_RUNTIME_DIR`. Um arquivo deixado por um processo que
//! morreu é reconhecido (o PID não existe mais, ou não é o Recorte) e descartado.
//! `RECORTE_ALLOW_MULTIPLE=1` desliga a trava (útil para documentar a própria interface).

use std::path::PathBuf;

/// Segura a trava enquanto existir; apaga o arquivo ao sair.
pub struct Guard(Option<PathBuf>);

impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn lock_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
    {
        Some(dir) => dir.join("recorte-capture.lock"),
        // `/tmp` é de todos: o nome leva o usuário, para outro não criar a trava antes e
        // impedir as capturas de quem não tem XDG_RUNTIME_DIR.
        None => std::env::temp_dir().join(format!("recorte-capture-{}.lock", uid())),
    }
}

/// Usuário do processo (dono de `/proc/self`).
fn uid() -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(m) = std::fs::metadata("/proc/self") {
            return m.uid();
        }
    }
    0
}

/// O PID dado é um Recorte em execução?
fn is_recorte(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim() == "recorte")
}

/// `Some(guarda)` se esta captura pode seguir; `None` se já há outra em andamento.
pub fn acquire() -> Option<Guard> {
    if std::env::var_os("RECORTE_ALLOW_MULTIPLE").is_some() || cfg!(not(target_os = "linux")) {
        return Some(Guard(None));
    }
    acquire_at(lock_path(), std::process::id(), is_recorte)
}

fn acquire_at(path: PathBuf, me: u32, alive: impl Fn(u32) -> bool) -> Option<Guard> {
    use std::io::Write;
    for _ in 0..2 {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                let _ = write!(f, "{me}");
                return Some(Guard(Some(path)));
            }
            Err(_) => {
                let owner = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| s.trim().parse::<u32>().ok());
                if owner.is_some_and(|pid| pid != me && alive(pid)) {
                    return None;
                }
                // Sobra de um processo que não existe mais.
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    // Não deu para criar o arquivo (permissão, disco): não bloqueia o usuário.
    Some(Guard(None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("recorte-inst-{}-{name}", std::process::id()))
    }

    #[test]
    fn segunda_captura_e_recusada_enquanto_a_primeira_vive() {
        let p = tmp("viva");
        let _ = std::fs::remove_file(&p);
        let first = acquire_at(p.clone(), 100, |_| true);
        assert!(first.is_some());
        assert!(acquire_at(p.clone(), 200, |pid| pid == 100).is_none());
        drop(first);
        assert!(!p.exists(), "a guarda apaga o arquivo");
        assert!(acquire_at(p.clone(), 200, |_| true).is_some());
    }

    #[test]
    fn trava_de_processo_morto_e_descartada() {
        let p = tmp("morta");
        std::fs::write(&p, "4242").unwrap();
        let g = acquire_at(p.clone(), 200, |_| false);
        assert!(g.is_some());
        drop(g);
        let _ = std::fs::remove_file(&p);
    }
}
