// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Descobre onde cada monitor fica (coordenadas lógicas globais), para recortar
//! a imagem única que o portal devolve para todos os monitores.

#[derive(Clone, Copy, Debug)]
pub struct Mon {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn list() -> Vec<Mon> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            if let Some(v) = wayland().filter(|v| !v.is_empty()) {
                return v;
            }
        }
        x11().unwrap_or_default()
    }
    #[cfg(not(target_os = "linux"))]
    {
        vec![]
    }
}

/// Retângulo [x, y, w, h], em pixels da imagem, de cada monitor.
/// Sem informação confiável, trata a imagem inteira como um único monitor.
pub fn crops(mons: &[Mon], iw: u32, ih: u32) -> Vec<[u32; 4]> {
    let whole = vec![[0, 0, iw, ih]];
    if mons.is_empty() {
        return whole;
    }
    let minx = mons.iter().map(|m| m.x).min().unwrap();
    let miny = mons.iter().map(|m| m.y).min().unwrap();
    let maxx = mons.iter().map(|m| m.x + m.w).max().unwrap();
    let maxy = mons.iter().map(|m| m.y + m.h).max().unwrap();
    let (bw, bh) = ((maxx - minx) as f32, (maxy - miny) as f32);
    if bw <= 0.0 || bh <= 0.0 {
        return whole;
    }
    let (sx, sy) = (iw as f32 / bw, ih as f32 / bh);
    if ((sx - sy) / sx).abs() > 0.05 {
        eprintln!(
            "recorte: layout dos monitores não bate com a imagem ({sx} vs {sy}); usando imagem inteira"
        );
        return whole;
    }
    mons.iter()
        .map(|m| {
            let x = (((m.x - minx) as f32 * sx).round() as u32).min(iw.saturating_sub(1));
            let y = (((m.y - miny) as f32 * sy).round() as u32).min(ih.saturating_sub(1));
            let w = ((m.w as f32 * sx).round() as u32).clamp(1, iw - x);
            let h = ((m.h as f32 * sy).round() as u32).clamp(1, ih - y);
            [x, y, w, h]
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn x11() -> Option<Vec<Mon>> {
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt;

    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen].root;
    let reply = conn.randr_get_monitors(root, true).ok()?.reply().ok()?;
    Some(
        reply
            .monitors
            .iter()
            .map(|m| Mon {
                x: m.x as i32,
                y: m.y as i32,
                w: m.width as i32,
                h: m.height as i32,
            })
            .collect(),
    )
}

/// Usa o protocolo xdg-output, que GNOME, KDE e wlroots implementam.
#[cfg(target_os = "linux")]
fn wayland() -> Option<Vec<Mon>> {
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_output::{self, WlOutput};
    use wayland_client::protocol::wl_registry::{self, WlRegistry};
    use wayland_client::{Connection, Dispatch, QueueHandle};
    use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::{
        self, ZxdgOutputManagerV1,
    };
    use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::{self, ZxdgOutputV1};

    #[derive(Default)]
    struct St {
        outs: Vec<Mon>,
    }
    impl Dispatch<WlRegistry, GlobalListContents> for St {
        fn event(
            _: &mut Self,
            _: &WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
    impl Dispatch<WlOutput, ()> for St {
        fn event(
            _: &mut Self,
            _: &WlOutput,
            _: wl_output::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
    impl Dispatch<ZxdgOutputManagerV1, ()> for St {
        fn event(
            _: &mut Self,
            _: &ZxdgOutputManagerV1,
            _: zxdg_output_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
    impl Dispatch<ZxdgOutputV1, usize> for St {
        fn event(
            st: &mut Self,
            _: &ZxdgOutputV1,
            ev: zxdg_output_v1::Event,
            idx: &usize,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match ev {
                zxdg_output_v1::Event::LogicalPosition { x, y } => {
                    st.outs[*idx].x = x;
                    st.outs[*idx].y = y;
                }
                zxdg_output_v1::Event::LogicalSize { width, height } => {
                    st.outs[*idx].w = width;
                    st.outs[*idx].h = height;
                }
                _ => {}
            }
        }
    }

    let conn = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<St>(&conn).ok()?;
    let qh = queue.handle();
    let mgr: ZxdgOutputManagerV1 = globals.bind(&qh, 1..=3, ()).ok()?;

    let wl_outputs: Vec<(u32, u32)> = globals.contents().with_list(|l| {
        l.iter()
            .filter(|g| g.interface == "wl_output")
            .map(|g| (g.name, g.version))
            .collect()
    });
    let mut st = St::default();
    let mut keep = vec![];
    for (i, (name, ver)) in wl_outputs.into_iter().enumerate() {
        let out: WlOutput = globals.registry().bind(name, ver.min(4), &qh, ());
        st.outs.push(Mon {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        });
        keep.push((mgr.get_xdg_output(&out, &qh, i), out));
    }
    queue.roundtrip(&mut st).ok()?;
    queue.roundtrip(&mut st).ok()?;
    drop(keep);
    Some(st.outs.into_iter().filter(|m| m.w > 0 && m.h > 0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(x: i32, y: i32, w: i32, h: i32) -> Mon {
        Mon { x, y, w, h }
    }

    #[test]
    fn no_monitors_means_whole_image() {
        assert_eq!(crops(&[], 1920, 1080), vec![[0, 0, 1920, 1080]]);
    }

    #[test]
    fn single_monitor_is_whole_image() {
        assert_eq!(
            crops(&[mon(0, 0, 1920, 1080)], 1920, 1080),
            vec![[0, 0, 1920, 1080]]
        );
    }

    /// Layout real de uma máquina com dois monitores e escala 1,25 (GNOME/Wayland).
    #[test]
    fn two_monitors_with_fractional_scale() {
        let mons = [mon(0, 0, 2560, 1080), mon(507, 1080, 1536, 864)];
        assert_eq!(
            crops(&mons, 3200, 2430),
            vec![[0, 0, 3200, 1350], [634, 1350, 1920, 1080]]
        );
    }

    #[test]
    fn side_by_side_monitors() {
        let mons = [mon(0, 0, 1920, 1080), mon(1920, 0, 1920, 1080)];
        assert_eq!(
            crops(&mons, 3840, 1080),
            vec![[0, 0, 1920, 1080], [1920, 0, 1920, 1080]]
        );
    }

    #[test]
    fn negative_origin_is_normalized() {
        let mons = [mon(-1920, 0, 1920, 1080), mon(0, 0, 1920, 1080)];
        assert_eq!(
            crops(&mons, 3840, 1080),
            vec![[0, 0, 1920, 1080], [1920, 0, 1920, 1080]]
        );
    }

    #[test]
    fn inconsistent_layout_falls_back_to_whole_image() {
        // A imagem não tem a proporção do layout informado.
        let mons = [mon(0, 0, 1920, 1080), mon(1920, 0, 1920, 1080)];
        assert_eq!(crops(&mons, 3840, 2160), vec![[0, 0, 3840, 2160]]);
    }

    #[test]
    fn crops_never_exceed_the_image() {
        let mons = [mon(0, 0, 1000, 600), mon(1000, 0, 1000, 600)];
        for [x, y, w, h] in crops(&mons, 1999, 600) {
            assert!(x + w <= 1999 && y + h <= 600);
        }
    }
}
