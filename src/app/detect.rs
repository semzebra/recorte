// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Sugestão de tarjas no editor: lê a região escolhida em segundo plano e oferece cobrir o que
//! achar. Nunca cobre sozinho nem atrasa copiar ou salvar, e quando não acha nada não diz nada:
//! a leitura falha, e "nenhum dado sensível" seria uma promessa falsa.

use super::{Action, App, Drag};
use crate::annot::{self, Annot, Shape, Tool};
use crate::i18n::t;
use crate::sensitive::{self, Finding, Kind};
use eframe::egui;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// A seleção precisa ficar parada este tempo antes de ser lida.
const SETTLE: Duration = Duration::from_millis(400);
/// Folga em volta do texto: a caixa da leitura costuma ser justa demais.
pub const PAD: f32 = 3.0;

/// Região [x, y, largura, altura] de um monitor.
type Area = (usize, [u32; 4]);
type Reading = Result<Vec<Finding>, String>;

#[derive(Default)]
pub(super) struct Detect {
    /// Leitura em andamento e a região que ela cobre. Uma por vez.
    job: Option<(Area, Receiver<Reading>)>,
    /// Última região lida.
    done: Option<Area>,
    found: Vec<Finding>,
    /// O que a pessoa mandou ignorar: não volta a ser sugerido nesta captura.
    ignored: Vec<Finding>,
    /// Seleção vista por último e desde quando está parada.
    settle: Option<(Area, Instant)>,
    /// Sem o Tesseract (ou se ele falhar), não tenta de novo nesta captura.
    off: bool,
}

/// `inner` cabe inteira em `outer`, no mesmo monitor?
fn covers(outer: Area, inner: Area) -> bool {
    let ([ox, oy, ow, oh], [x, y, w, h]) = (outer.1, inner.1);
    outer.0 == inner.0 && x >= ox && y >= oy && x + w <= ox + ow && y + h <= oy + oh
}

fn overlap(a: [u32; 4], b: [u32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Tarja sobre um achado, com folga.
pub fn bar_shape(f: &Finding) -> Shape {
    let [l, t, r, b] = f.rect.map(|v| v as f32);
    Shape::Redact([l - PAD, t - PAD], [r + PAD, b + PAD])
}

fn hidden_by(a: &Annot, f: &Finding) -> bool {
    let Shape::Redact(p, q) = a.shape else {
        return false;
    };
    let [l, t, r, b] = annot::bar_rect(p, q);
    let [fl, ft, fr, fb] = f.rect.map(|v| v as f32);
    a.filled && l <= fl && t <= ft && r >= fr && b >= fb
}

impl App {
    /// Recebe a leitura pronta ou começa outra, se a seleção mudou e parou. Chamado a cada quadro.
    pub(super) fn poll_detect(&mut self, ctx: &egui::Context) {
        if self.detect.off
            || !self.cfg.capture.detect
            || !self.cfg.after.open_editor
            || self.closing.is_some()
        {
            return;
        }
        if let Some((area, rx)) = &self.detect.job {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return, // a leitura acorda a tela ao terminar
                Ok(Ok(found)) => {
                    let area = *area;
                    self.detect.job = None;
                    self.detection_done(area, found);
                }
                Ok(Err(e)) => {
                    eprintln!("recorte: {e}");
                    self.detect.off = true;
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.detect.off = true;
                    return;
                }
            }
        }
        let selecting = matches!(
            self.drag,
            Some(Drag::New { .. } | Drag::Resize { .. } | Drag::Move { .. })
        );
        let area = match (self.active, self.selection_px()) {
            (Some(m), Some(px)) if !selecting && px[2] >= 20 && px[3] >= 8 => (m, px),
            _ => {
                self.detect.settle = None;
                return;
            }
        };
        if self.detect.done.is_some_and(|d| covers(d, area)) {
            return;
        }
        let since = match self.detect.settle {
            Some((a, since)) if a == area => since,
            _ => {
                let now = Instant::now();
                self.detect.settle = Some((area, now));
                now
            }
        };
        if let Some(left) = SETTLE.checked_sub(since.elapsed()).filter(|d| !d.is_zero()) {
            ctx.request_repaint_after(left);
            return;
        }
        let (m, [x, y, w, h]) = area;
        let img = image::imageops::crop_imm(&self.screens[m].original, x, y, w, h).to_image();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let found = crate::ocr::read(&img).map(|lines| {
                let mut found = sensitive::find(&lines);
                for f in &mut found {
                    let [l, t, r, b] = f.rect;
                    f.rect = [l + x, t + y, r + x, b + y];
                }
                found
            });
            let _ = tx.send(found);
            ctx.request_repaint();
        });
        self.detect.job = Some((area, rx));
    }

    fn detection_done(&mut self, area: Area, mut found: Vec<Finding>) {
        if self.active != Some(area.0) {
            return; // trocou de monitor no meio da leitura
        }
        found.retain(|f| {
            !self
                .detect
                .ignored
                .iter()
                .any(|i| i.kind == f.kind && overlap(i.rect, f.rect))
        });
        self.detect.found = found;
        self.detect.done = Some(area);
    }

    /// Esquece os achados, que pertencem a um monitor. Uma leitura em andamento é descartada ao
    /// chegar (ver `detection_done`).
    pub(super) fn reset_detection(&mut self) {
        self.detect.found.clear();
        self.detect.ignored.clear();
        self.detect.done = None;
        self.detect.settle = None;
    }

    /// Achados dentro da seleção que ainda estão à mostra.
    pub(super) fn exposed(&self) -> Vec<Finding> {
        let Some([x, y, w, h]) = self.selection_px() else {
            return vec![];
        };
        let sel = [x, y, x + w, y + h];
        self.detect
            .found
            .iter()
            .filter(|f| overlap(f.rect, sel) && !self.annots.iter().any(|a| hidden_by(a, f)))
            .copied()
            .collect()
    }

    /// Cobre os achados com tarjas comuns, que dá para mover, ajustar e apagar. Um só Ctrl+Z.
    pub(super) fn cover_exposed(&mut self) {
        let bars: Vec<Annot> = self
            .exposed()
            .iter()
            .map(|f| {
                let mut a = self.make_annot(Tool::Redact, bar_shape(f));
                a.filled = true; // mesmo que a ferramenta esteja em "Pixelar"
                a
            })
            .collect();
        if bars.is_empty() {
            return;
        }
        self.history.push(Action::AddedMany(bars.len()));
        self.annots.extend(bars);
        self.redo.clear();
        self.cancel_discard();
    }

    pub(super) fn ignore_exposed(&mut self) {
        let exposed = self.exposed();
        self.detect.found.retain(|f| !exposed.contains(f));
        self.detect.ignored.extend(exposed);
    }
}

/// "e-mail (2), CPF (1)", na ordem em que aparecem; a partir do quinto tipo, reticências.
pub(super) fn summary(found: &[Finding]) -> String {
    let mut kinds: Vec<(Kind, usize)> = vec![];
    for f in found {
        match kinds.iter_mut().find(|(k, _)| *k == f.kind) {
            Some((_, n)) => *n += 1,
            None => kinds.push((f.kind, 1)),
        }
    }
    let mut parts: Vec<String> = kinds
        .iter()
        .take(4)
        .map(|(k, n)| format!("{} ({n})", t(k.name())))
        .collect();
    if kinds.len() > 4 {
        parts.push("…".into());
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use image::RgbaImage;

    fn f(kind: Kind, rect: [u32; 4]) -> Finding {
        Finding { kind, rect }
    }

    fn app() -> App {
        let img = RgbaImage::from_pixel(200, 100, image::Rgba([255; 4]));
        let ctx = egui::Context::default();
        let pieces = vec![(img.clone(), None), (img, None)];
        let mut a = App::new(&ctx, pieces, Config::default(), None);
        a.active = Some(0);
        a.sel = Some([0.0, 0.0, 150.0, 100.0]);
        let found = vec![
            f(Kind::Email, [10, 10, 60, 20]),
            f(Kind::Cpf, [10, 40, 60, 50]),
            f(Kind::Email, [160, 10, 190, 20]),
        ];
        a.detection_done((0, [0, 0, 200, 100]), found);
        a
    }

    #[test]
    fn covering_hides_all_and_a_single_undo_brings_the_warning_back() {
        let mut a = app();
        assert_eq!(a.exposed().len(), 2, "fora da seleção não conta");
        a.styles.get_mut(&Tool::Redact).unwrap().filled = false;
        a.cover_exposed();
        assert!(a.exposed().is_empty());
        assert!(a.annots.iter().all(|x| x.filled), "sempre tarja");
        a.undo();
        assert_eq!((a.annots.len(), a.exposed().len()), (0, 2));
        a.redo_action();
        assert_eq!((a.annots.len(), a.exposed().len()), (2, 0));
    }

    #[test]
    fn pixelating_or_covering_part_is_still_exposed() {
        let mut a = app();
        let mut bar = a.make_annot(Tool::Redact, bar_shape(&a.exposed()[0]));
        bar.filled = false;
        a.push_annot(bar);
        let half = a.make_annot(Tool::Redact, Shape::Redact([0.0, 30.0], [40.0, 60.0]));
        a.push_annot(half);
        assert_eq!(a.exposed().len(), 2);
    }

    #[test]
    fn ignored_findings_do_not_come_back() {
        let mut a = app();
        a.ignore_exposed();
        assert!(a.exposed().is_empty());
        let again = vec![
            f(Kind::Email, [11, 10, 61, 21]),
            f(Kind::Ip, [70, 70, 90, 80]),
        ];
        a.detection_done((0, [0, 0, 200, 100]), again);
        let left = a.exposed();
        assert_eq!((left.len(), left[0].kind), (1, Kind::Ip));
    }

    #[test]
    fn findings_do_not_follow_to_another_monitor() {
        let mut a = app();
        assert!(a.switch_monitor(1));
        a.sel = Some([0.0, 0.0, 150.0, 100.0]);
        assert!(a.exposed().is_empty());
        a.detection_done((0, [0, 0, 200, 100]), vec![f(Kind::Cpf, [1, 1, 9, 9])]);
        assert!(a.exposed().is_empty(), "leitura atrasada do outro monitor");
    }

    #[test]
    fn summary_counts_by_kind() {
        let r = [0, 0, 1, 1];
        let list = [f(Kind::Email, r), f(Kind::Cpf, r), f(Kind::Email, r)];
        assert_eq!(summary(&list), "e-mail (2), CPF (1)");
        let many = [Kind::Ip, Kind::Cpf, Kind::Cnpj, Kind::Plate, Kind::Card].map(|k| f(k, r));
        assert!(summary(&many).ends_with("(1), …"));
    }
}
