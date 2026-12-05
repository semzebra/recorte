// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Região inicial do editor: a última capturada, ou um trecho pequeno no centro da tela.
//! Guardada em frações do monitor, para sobreviver a uma mudança de resolução.

use crate::selection::Sel;
use std::path::PathBuf;

/// Tamanho do trecho inicial, em fração do monitor.
const DEFAULT_FRACTION: f32 = 0.4;
/// Menor fração aceita ao ler o arquivo (evita uma região invisível de tão pequena).
const MIN_FRACTION: f32 = 0.01;
/// A partir daqui a região conta como "tela inteira" e não é lembrada.
const WHOLE: f32 = 0.99;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Saved {
    pub monitor: usize,
    /// [esquerda, topo, direita, base] em frações (0 a 1) do monitor.
    pub frac: [f32; 4],
}

/// Trecho pequeno e centralizado.
pub fn default_rect(w: f32, h: f32) -> Sel {
    let (rw, rh) = (w * DEFAULT_FRACTION, h * DEFAULT_FRACTION);
    let (l, t) = ((w - rw) / 2.0, (h - rh) / 2.0);
    [l, t, l + rw, t + rh]
}

/// A seleção cobre (quase) o monitor todo?
pub fn is_whole(sel: Sel, w: f32, h: f32) -> bool {
    w > 0.0 && h > 0.0 && (sel[2] - sel[0]) / w >= WHOLE && (sel[3] - sel[1]) / h >= WHOLE
}

pub fn to_fractions(sel: Sel, w: f32, h: f32) -> [f32; 4] {
    [sel[0] / w, sel[1] / h, sel[2] / w, sel[3] / h]
}

pub fn from_fractions(f: [f32; 4], w: f32, h: f32) -> Sel {
    [f[0] * w, f[1] * h, f[2] * w, f[3] * h]
}

fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("recorte").join("last-region"))
}

fn encode(s: &Saved) -> String {
    format!(
        "{} {} {} {} {}\n",
        s.monitor, s.frac[0], s.frac[1], s.frac[2], s.frac[3]
    )
}

fn decode(text: &str) -> Option<Saved> {
    let mut it = text.split_whitespace();
    let monitor = it.next()?.parse().ok()?;
    let mut frac = [0.0f32; 4];
    for f in &mut frac {
        *f = it.next()?.parse().ok()?;
    }
    let ok = frac.iter().all(|v| (0.0..=1.0).contains(v))
        && frac[2] - frac[0] >= MIN_FRACTION
        && frac[3] - frac[1] >= MIN_FRACTION;
    (it.next().is_none() && ok).then_some(Saved { monitor, frac })
}

pub fn load() -> Option<Saved> {
    decode(&std::fs::read_to_string(path()?).ok()?)
}

/// Falha em silêncio: lembrar a região é uma comodidade, nunca motivo para atrapalhar a captura.
pub fn save(s: &Saved) {
    let Some(p) = path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(p, encode(s));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_small_and_centered() {
        let [l, t, r, b] = default_rect(2000.0, 1000.0);
        assert_eq!(((l + r) / 2.0, (t + b) / 2.0), (1000.0, 500.0));
        assert_eq!((r - l, b - t), (800.0, 400.0));
    }

    #[test]
    fn whole_monitor_is_not_remembered() {
        assert!(is_whole([0.0, 0.0, 1920.0, 1080.0], 1920.0, 1080.0));
        assert!(!is_whole([0.0, 0.0, 1920.0, 900.0], 1920.0, 1080.0));
        assert!(!is_whole([0.0, 0.0, 100.0, 100.0], 0.0, 0.0));
    }

    #[test]
    fn fractions_follow_a_new_resolution() {
        let f = to_fractions([100.0, 50.0, 300.0, 150.0], 1000.0, 500.0);
        assert_eq!(
            from_fractions(f, 2000.0, 1000.0),
            [200.0, 100.0, 600.0, 300.0]
        );
    }

    #[test]
    fn file_round_trips_and_rejects_garbage() {
        let s = Saved {
            monitor: 1,
            frac: [0.1, 0.2, 0.5, 0.6],
        };
        assert_eq!(decode(&encode(&s)), Some(s));
        for bad in [
            "",
            "0 0.1 0.2",
            "x 0 0 1 1",
            "0 0.5 0.5 0.4 0.9",
            "0 0 0 1 2",
            "0 0 0 1 1 9",
            "0 0 0 0.001 1",
        ] {
            assert_eq!(decode(bad), None, "{bad:?}");
        }
    }
}
