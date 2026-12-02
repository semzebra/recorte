// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Geometria da seleção: alças de redimensionar e mover. Tudo em pixels da imagem.

use crate::annot::P;

/// Retângulo [esquerda, topo, direita, base].
pub type Sel = [f32; 4];

/// Posição da alça: -1 = esquerda/topo, 0 = meio, 1 = direita/base.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Handle {
    pub hx: i8,
    pub hy: i8,
}

pub const HANDLES: [Handle; 8] = [
    Handle { hx: -1, hy: -1 },
    Handle { hx: 0, hy: -1 },
    Handle { hx: 1, hy: -1 },
    Handle { hx: -1, hy: 0 },
    Handle { hx: 1, hy: 0 },
    Handle { hx: -1, hy: 1 },
    Handle { hx: 0, hy: 1 },
    Handle { hx: 1, hy: 1 },
];

pub fn handle_pos(s: Sel, h: Handle) -> P {
    let x = match h.hx {
        -1 => s[0],
        1 => s[2],
        _ => (s[0] + s[2]) / 2.0,
    };
    let y = match h.hy {
        -1 => s[1],
        1 => s[3],
        _ => (s[1] + s[3]) / 2.0,
    };
    [x, y]
}

/// Alça mais próxima de `p`, se estiver a no máximo `radius` dela.
pub fn hit_handle(s: Sel, p: P, radius: f32) -> Option<Handle> {
    HANDLES
        .iter()
        .map(|h| {
            let q = handle_pos(s, *h);
            (*h, (q[0] - p[0]).hypot(q[1] - p[1]))
        })
        .filter(|(_, d)| *d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| h)
}

pub fn contains(s: Sel, p: P) -> bool {
    p[0] >= s[0] && p[0] <= s[2] && p[1] >= s[1] && p[1] <= s[3]
}

/// Arrastar a alça `h` até `p`. Atravessar a borda oposta inverte o retângulo.
pub fn resize(orig: Sel, h: Handle, p: P, bounds: (f32, f32)) -> Sel {
    let px = p[0].clamp(0.0, bounds.0);
    let py = p[1].clamp(0.0, bounds.1);
    let [mut l, mut t, mut r, mut b] = orig;
    match h.hx {
        -1 => l = px,
        1 => r = px,
        _ => {}
    }
    match h.hy {
        -1 => t = py,
        1 => b = py,
        _ => {}
    }
    [l.min(r), t.min(b), l.max(r), t.max(b)]
}

/// Move a seleção por `delta`, mantendo o tamanho e ficando dentro da imagem.
pub fn translate(orig: Sel, delta: [f32; 2], bounds: (f32, f32)) -> Sel {
    let (w, h) = (orig[2] - orig[0], orig[3] - orig[1]);
    let l = (orig[0] + delta[0]).clamp(0.0, (bounds.0 - w).max(0.0));
    let t = (orig[1] + delta[1]).clamp(0.0, (bounds.1 - h).max(0.0));
    [l, t, l + w, t + h]
}

/// Com Shift: leva `p` ao quadrado mais próximo a partir de `start`.
pub fn square(start: P, p: P) -> P {
    let d = [p[0] - start[0], p[1] - start[1]];
    let m = d[0].abs().max(d[1].abs());
    let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
    [start[0] + m * sign(d[0]), start[1] + m * sign(d[1])]
}

/// Com Shift: trava o ângulo da linha em múltiplos de 45°.
pub fn snap45(start: P, p: P) -> P {
    let d = [p[0] - start[0], p[1] - start[1]];
    let len = d[0].hypot(d[1]);
    if len < 1e-3 {
        return p;
    }
    let step = std::f32::consts::FRAC_PI_4;
    let ang = (d[1].atan2(d[0]) / step).round() * step;
    [start[0] + len * ang.cos(), start[1] + len * ang.sin()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Sel = [100.0, 100.0, 300.0, 200.0];
    const B: (f32, f32) = (1000.0, 800.0);

    #[test]
    fn handle_positions() {
        assert_eq!(handle_pos(S, Handle { hx: -1, hy: -1 }), [100.0, 100.0]);
        assert_eq!(handle_pos(S, Handle { hx: 1, hy: 1 }), [300.0, 200.0]);
        assert_eq!(handle_pos(S, Handle { hx: 0, hy: -1 }), [200.0, 100.0]);
        assert_eq!(handle_pos(S, Handle { hx: 1, hy: 0 }), [300.0, 150.0]);
    }

    #[test]
    fn hit_finds_nearest_within_radius() {
        assert_eq!(
            hit_handle(S, [103.0, 98.0], 8.0),
            Some(Handle { hx: -1, hy: -1 })
        );
        assert_eq!(
            hit_handle(S, [200.0, 150.0], 8.0),
            None,
            "o centro não é alça"
        );
        assert_eq!(hit_handle(S, [120.0, 100.0], 8.0), None);
    }

    #[test]
    fn resize_corner_and_edge() {
        let r = resize(S, Handle { hx: 1, hy: 1 }, [400.0, 250.0], B);
        assert_eq!(r, [100.0, 100.0, 400.0, 250.0]);
        let r = resize(S, Handle { hx: 0, hy: -1 }, [999.0, 50.0], B);
        assert_eq!(
            r,
            [100.0, 50.0, 300.0, 200.0],
            "alça do meio só mexe em um eixo"
        );
    }

    #[test]
    fn resize_flips_when_crossing() {
        let r = resize(S, Handle { hx: -1, hy: 0 }, [400.0, 0.0], B);
        assert_eq!(r, [300.0, 100.0, 400.0, 200.0]);
    }

    #[test]
    fn resize_clamps_to_image() {
        // y = -20 vira 0 e, ao cruzar a borda de cima, o retângulo se inverte.
        let r = resize(S, Handle { hx: 1, hy: 1 }, [5000.0, -20.0], B);
        assert_eq!(r, [100.0, 0.0, 1000.0, 100.0]);
    }

    #[test]
    fn translate_keeps_size_and_stays_inside() {
        assert_eq!(translate(S, [50.0, 10.0], B), [150.0, 110.0, 350.0, 210.0]);
        assert_eq!(translate(S, [-500.0, -500.0], B), [0.0, 0.0, 200.0, 100.0]);
        assert_eq!(
            translate(S, [5000.0, 5000.0], B),
            [800.0, 700.0, 1000.0, 800.0]
        );
    }

    #[test]
    fn contains_is_inclusive() {
        assert!(contains(S, [100.0, 100.0]));
        assert!(contains(S, [200.0, 150.0]));
        assert!(!contains(S, [99.0, 150.0]));
    }

    #[test]
    fn square_keeps_the_longer_side() {
        assert_eq!(square([10.0, 10.0], [110.0, 40.0]), [110.0, 110.0]);
        assert_eq!(square([10.0, 10.0], [-20.0, 10.0]), [-20.0, 40.0]);
    }

    #[test]
    fn snap45_locks_to_axes_and_diagonals() {
        let h = snap45([0.0, 0.0], [100.0, 8.0]);
        assert!(
            h[1].abs() < 1e-3 && h[0] > 99.0,
            "quase horizontal vira horizontal: {h:?}"
        );
        let d = snap45([0.0, 0.0], [90.0, 100.0]);
        assert!(
            (d[0] - d[1]).abs() < 1e-2,
            "quase diagonal vira diagonal: {d:?}"
        );
        assert_eq!(snap45([5.0, 5.0], [5.0, 5.0]), [5.0, 5.0]);
    }
}
