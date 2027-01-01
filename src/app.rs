// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

use crate::annot::{self, Annot, AnnotHandle, Dash, P, Shape, Tool};
use crate::config::{self, Config, Primary, ToolCfg};
use crate::i18n::{n, t};
use crate::icons::Icon;
use crate::post;
use crate::region;
use crate::selection::{self, Handle, Sel};
use crate::text::{self, Anchor};
use crate::theme::{self, Palette};
use crate::tools::{TOOLS, options};
use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Stroke, StrokeKind};
use image::RgbaImage;
use std::collections::HashMap;

pub mod detect;
#[cfg(test)]
mod snapshot;
mod ui;

/// Cor, espessura e estilo lembrados por ferramenta.
#[derive(Clone, Copy)]
struct Style {
    color: Color32,
    width: f32,
    dash: Dash,
    shadow: bool,
    filled: bool,
}

impl Style {
    fn from_cfg(c: &ToolCfg) -> Style {
        let rgb = config::parse_hex(&c.color).unwrap_or([255, 77, 109]);
        Style {
            color: Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
            width: c.width,
            dash: c.dash,
            shadow: c.shadow,
            filled: c.filled,
        }
    }
}

pub fn window_builder(monitor: usize) -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title("Recorte")
        .with_app_id("recorte")
        .with_decorations(false)
        .with_fullscreen(true)
        .with_monitor(monitor)
}

/// Um monitor: o recorte da captura, a versão com pixelados e a textura na GPU.
struct Screen {
    original: RgbaImage,
    /// Cópia com os pixelados aplicados. Só existe enquanto houver algum: sem eles, a base é
    /// a própria `original` (poupa uma cópia da tela inteira por monitor).
    baked: Option<RgbaImage>,
    tex: egui::TextureHandle,
    /// Posição e tamanho lógicos do monitor [x, y, w, h], para casar janela e monitor.
    logical: Option<[f32; 4]>,
}

impl Screen {
    /// Imagem sobre a qual as anotações são desenhadas.
    fn base(&self) -> &RgbaImage {
        self.baked.as_ref().unwrap_or(&self.original)
    }
}

/// Avisos de que as anotações serão descartadas (ver `App::confirm_discard`).
const ESC_DISCARDS: &str = n("Esc de novo descarta as anotações");
const MONITOR_DISCARDS: &str = n("Mudar de monitor descarta as anotações. Repita para continuar.");

/// O que o mouse está fazendo enquanto o botão está apertado.
#[derive(Clone, Copy)]
enum Drag {
    /// Criando uma nova seleção. `last` é a posição anterior do ponteiro (para Espaço mover).
    New {
        start: P,
        last: P,
    },
    /// Desenhando uma anotação a partir deste ponto.
    Draw(P),
    Resize {
        handle: Handle,
        orig: Sel,
    },
    Move {
        grab: P,
        orig: Sel,
    },
    /// Redimensionando uma anotação pela alça (a original está em `App::resize_orig`).
    ResizeAnnot {
        idx: usize,
        handle: AnnotHandle,
    },
    /// Reposicionando uma anotação já existente.
    MoveAnnot {
        idx: usize,
        last: P,
        total: [f32; 2],
    },
}

/// Ações que o Ctrl+Z desfaz, da mais antiga para a mais recente.
enum Action {
    Added,
    /// Várias anotações de uma vez (tarjas sugeridas); valem por um passo só.
    AddedMany(usize),
    Moved {
        idx: usize,
        delta: [f32; 2],
    },
    Deleted {
        idx: usize,
        annot: Annot,
    },
    /// Anotação redimensionada ou com outra aparência; guarda como era antes.
    /// `restyle`: mudanças seguidas de aparência na mesma anotação viram um passo só.
    Edited {
        idx: usize,
        before: Annot,
        restyle: bool,
    },
}

/// Ações desfeitas que o Ctrl+Shift+Z refaz.
enum Redo {
    Add(Annot),
    AddMany(Vec<Annot>),
    Move { idx: usize, delta: [f32; 2] },
    Delete { idx: usize },
    Edit { idx: usize, annot: Annot },
}

/// Texto em edição.
struct Editing {
    pos: P,
    text: String,
    focused: bool,
}

type TextKey = (String, u32, [u8; 4], bool);
type TextEntry = (egui::TextureHandle, i32, i32, u32, u32);

/// Bitmaps de texto já enviados à GPU: textura, deslocamento e tamanho.
#[derive(Default)]
struct TextCache(HashMap<TextKey, Option<TextEntry>>);

impl TextCache {
    fn get(
        &mut self,
        ctx: &egui::Context,
        s: &str,
        px: f32,
        color: [u8; 4],
        anchor: Anchor,
    ) -> Option<&TextEntry> {
        let key = (s.to_string(), px.to_bits(), color, anchor == Anchor::Center);
        let n = self.0.len();
        self.0
            .entry(key)
            .or_insert_with(|| {
                text::render(s, px, color, anchor).map(|b| {
                    let img = egui::ColorImage::from_rgba_premultiplied(
                        [b.w as usize, b.h as usize],
                        &b.premul,
                    );
                    (
                        ctx.load_texture(format!("txt{n}"), img, egui::TextureOptions::LINEAR),
                        b.ox,
                        b.oy,
                        b.w,
                        b.h,
                    )
                })
            })
            .as_ref()
    }
}

pub struct App {
    cfg: Config,
    screens: Vec<Screen>,
    /// Monitor onde a seleção foi feita; os outros ficam escurecidos.
    active: Option<usize>,
    annots: Vec<Annot>,
    history: Vec<Action>,
    redo: Vec<Redo>,
    /// Anotação escolhida com a ferramenta Mover.
    picked: Option<usize>,
    /// Anotação como era antes de começar a ser redimensionada.
    resize_orig: Option<Annot>,
    current: Option<Annot>,
    tool: Tool,
    styles: HashMap<Tool, Style>,
    popover_open: bool,
    /// Menu "Mais" (salvar como, fixar, abrir com…, monitor inteiro) aberto.
    more_open: bool,
    /// Região inicial ainda intocada (mantém a dica na tela até o primeiro arrasto).
    fresh: bool,
    /// Onde está o botão do menu "Mais" (para posicionar o menu e ignorar o clique nele).
    more_btn: Rect,
    /// Seleção em pixels do monitor ativo.
    sel: Option<Sel>,
    drag: Option<Drag>,
    editing: Option<Editing>,
    text_cache: TextCache,
    loupe_tex: Option<egui::TextureHandle>,
    /// Conta-gotas ligado: um clique copia a cor do pixel.
    eyedropper: bool,
    toolbar_size: egui::Vec2,
    popover_size: egui::Vec2,
    message: Option<String>,
    /// Dados sensíveis achados na região (ver `detect`).
    detect: detect::Detect,
    /// Destino explícito via linha de comando (`-o`/`--output`/`--stdout`).
    output: Option<crate::cli::OutputTarget>,
    /// Seletor de arquivo aberto em segundo plano ("Salvar como…").
    save_as_rx: Option<std::sync::mpsc::Receiver<Option<std::path::PathBuf>>>,
    /// Instante em que a captura foi confirmada: o clarão roda até fechar.
    closing: Option<std::time::Instant>,
}

/// Camada do clarão (id estável, criado uma vez).
static FLASH_LAYER: std::sync::OnceLock<egui::Id> = std::sync::OnceLock::new();

/// Escolhe o monitor de uma janela. `rects` são os monitores [x, y, w, h]; `center` é o centro
/// da janela, quando o sistema informa a posição; `size` é o tamanho do monitor onde ela está.
/// A posição manda, mas só vale se o tamanho do monitor achado confere; sem posição (Wayland),
/// vale o tamanho; sem nada que case, fica o `win` original.
fn pick_screen(
    rects: &[Option<[f32; 4]>],
    center: Option<(f32, f32)>,
    size: Option<(f32, f32)>,
    win: usize,
) -> usize {
    let fits =
        |r: &[f32; 4]| size.is_none_or(|(w, h)| (r[2] - w).abs() < 3.0 && (r[3] - h).abs() < 3.0);
    if let Some((cx, cy)) = center {
        let hit = rects.iter().position(|r| {
            r.is_some_and(|r| {
                cx >= r[0] && cx < r[0] + r[2] && cy >= r[1] && cy < r[1] + r[3] && fits(&r)
            })
        });
        if let Some(i) = hit {
            return i;
        }
    }
    if size.is_none() {
        return win;
    }
    if rects.get(win).copied().flatten().is_some_and(|r| fits(&r)) {
        return win;
    }
    rects
        .iter()
        .position(|r| r.is_some_and(|r| fits(&r)))
        .unwrap_or(win)
}

fn color_image(img: &RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    )
}

fn handle_cursor(h: Handle) -> CursorIcon {
    match (h.hx, h.hy) {
        (-1, -1) | (1, 1) => CursorIcon::ResizeNwSe,
        (1, -1) | (-1, 1) => CursorIcon::ResizeNeSw,
        (0, _) => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeHorizontal,
    }
}

impl App {
    pub fn new(
        ctx: &egui::Context,
        pieces: Vec<(RgbaImage, Option<[f32; 4]>)>,
        cfg: Config,
        output: Option<crate::cli::OutputTarget>,
    ) -> Self {
        theme::set(Palette::from_config(&cfg.appearance));
        theme::apply(ctx);
        let screens = pieces
            .into_iter()
            .enumerate()
            .map(|(i, (img, logical))| Screen {
                tex: ctx.load_texture(
                    format!("shot{i}"),
                    color_image(&img),
                    egui::TextureOptions::LINEAR,
                ),
                baked: None,
                original: img,
                logical,
            })
            .collect();
        Self {
            styles: TOOLS
                .iter()
                .map(|t| (t.tool, Style::from_cfg(&cfg.tool(t.tool))))
                .collect(),
            cfg,
            screens,
            active: None,
            annots: vec![],
            history: vec![],
            redo: vec![],
            picked: None,
            resize_orig: None,
            current: None,
            tool: Tool::Select,
            popover_open: true,
            more_open: false,
            fresh: false,
            more_btn: Rect::NOTHING,
            sel: None,
            drag: None,
            editing: None,
            text_cache: TextCache::default(),
            loupe_tex: None,
            eyedropper: false,
            toolbar_size: egui::vec2(640.0, 52.0),
            popover_size: egui::vec2(300.0, 200.0),
            message: None,
            detect: Default::default(),
            output,
            save_as_rx: None,
            closing: None,
        }
    }

    /// Estado de demonstração: seleção e anotações de exemplo (ver `demo.rs`).
    pub fn load_demo(&mut self) {
        let (w, h) = self.screens[0].original.dimensions();
        let (w, h) = (w as f32, h as f32);
        let sel = [w * 0.10, h * 0.14, w * 0.80, h * 0.88];
        self.active = Some(0);
        self.sel = Some(sel);
        // Posições como fração da seleção, para sempre caírem dentro dela.
        let at = |fx: f32, fy: f32| {
            [
                sel[0] + (sel[2] - sel[0]) * fx,
                sel[1] + (sel[3] - sel[1]) * fy,
            ]
        };
        let items = [
            (Tool::Rect, Shape::Rect(at(0.37, 0.22), at(0.62, 0.50))),
            (
                Tool::Ellipse,
                Shape::Ellipse(at(0.06, 0.50), at(0.40, 0.66)),
            ),
            (Tool::Arrow, Shape::Arrow(at(0.72, 0.86), at(0.55, 0.62))),
            (
                Tool::Number,
                Shape::Number {
                    pos: at(0.38, 0.23),
                    n: 1,
                },
            ),
            (
                Tool::Number,
                Shape::Number {
                    pos: at(0.16, 0.62),
                    n: 2,
                },
            ),
            (
                Tool::Text,
                Shape::Text {
                    pos: at(0.62, 0.84),
                    text: "Pico em março".into(),
                },
            ),
            (
                Tool::Highlight,
                Shape::Highlight(at(0.08, 0.56), at(0.38, 0.61)),
            ),
        ];
        for (tool, shape) in items {
            let mut a = self.make_annot(tool, shape);
            if tool == Tool::Ellipse {
                a.dash = Dash::Dashed;
                a.color = [46, 196, 182, 255];
            }
            self.push_annot(a);
        }
        self.tool = Tool::Arrow;
    }

    pub fn screen_count(&self) -> usize {
        self.screens.len()
    }

    fn close_all(ctx: &egui::Context) {
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
    }

    /// Qual monitor a janela `win` está cobrindo. Prefere a posição da janela (quando o
    /// sistema a informa, como no X11); senão confere pelo tamanho do monitor.
    fn screen_for_window(&self, ctx: &egui::Context, win: usize) -> usize {
        if self.screens.len() < 2 {
            return 0;
        }
        let (outer, ms) = ctx.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.monitor_size)
        });
        let rects: Vec<Option<[f32; 4]>> = self.screens.iter().map(|s| s.logical).collect();
        pick_screen(
            &rects,
            outer.map(|r| (r.center().x, r.center().y)),
            ms.map(|v| (v.x, v.y)),
            win,
        )
    }

    fn reset_screen(&mut self, i: usize) {
        let s = &mut self.screens[i];
        if s.baked.take().is_some() {
            s.tex
                .set(color_image(&s.original), egui::TextureOptions::LINEAR);
        }
    }

    /// Passa a seleção para o monitor `m`, descartando o trabalho do anterior.
    fn activate(&mut self, m: usize) {
        if let Some(prev) = self.active.filter(|p| *p != m) {
            self.reset_screen(prev);
        }
        self.annots.clear();
        self.history.clear();
        self.redo.clear();
        self.picked = None;
        self.current = None;
        self.editing = None;
        self.sel = None;
        self.active = Some(m);
        self.reset_detection();
    }

    fn rebake(&mut self) {
        let Some(a) = self.active else { return };
        let has_pixelate = self.annots.iter().any(annot::is_pixelated);
        let s = &mut self.screens[a];
        if !has_pixelate && s.baked.is_none() {
            return; // só tarjas: a imagem base não muda
        }
        s.baked = has_pixelate.then(|| annot::bake(&s.original, &self.annots));
        s.tex
            .set(color_image(s.base()), egui::TextureOptions::LINEAR);
    }

    fn style(&self) -> Style {
        self.styles[&self.tool]
    }

    fn make_annot(&self, tool: Tool, shape: Shape) -> Annot {
        let s = self.styles[&tool];
        Annot {
            shape,
            color: [s.color.r(), s.color.g(), s.color.b(), 255],
            width: s.width,
            dash: s.dash,
            shadow: s.shadow,
            filled: s.filled,
        }
    }

    fn push_annot(&mut self, a: Annot) {
        let pixelate = matches!(a.shape, Shape::Redact(..));
        self.annots.push(a);
        self.history.push(Action::Added);
        self.redo.clear();
        self.cancel_discard();
        if pixelate {
            self.rebake();
        }
    }

    fn is_redact(&self, idx: usize) -> bool {
        self.annots
            .get(idx)
            .is_some_and(|a| matches!(a.shape, Shape::Redact(..)))
    }

    fn undo(&mut self) {
        self.cancel_discard();
        match self.history.pop() {
            Some(Action::Added) => {
                let pix = self
                    .annots
                    .len()
                    .checked_sub(1)
                    .is_some_and(|i| self.is_redact(i));
                if let Some(a) = self.annots.pop() {
                    self.redo.push(Redo::Add(a));
                }
                if pix {
                    self.rebake();
                }
            }
            Some(Action::AddedMany(n)) => {
                let from = self.annots.len().saturating_sub(n);
                self.redo.push(Redo::AddMany(self.annots.split_off(from)));
            }
            Some(Action::Moved { idx, delta }) => {
                if let Some(a) = self.annots.get_mut(idx) {
                    a.translate([-delta[0], -delta[1]]);
                }
                self.redo.push(Redo::Move { idx, delta });
                if self.is_redact(idx) {
                    self.rebake();
                }
            }
            Some(Action::Deleted { idx, annot }) => {
                let pix = matches!(annot.shape, Shape::Redact(..));
                self.annots.insert(idx.min(self.annots.len()), annot);
                self.redo.push(Redo::Delete { idx });
                if pix {
                    self.rebake();
                }
            }
            Some(Action::Edited { idx, before, .. }) if idx < self.annots.len() => {
                let pix = self.is_redact(idx);
                let after = std::mem::replace(&mut self.annots[idx], before);
                self.redo.push(Redo::Edit { idx, annot: after });
                if pix {
                    self.rebake();
                }
            }
            Some(Action::Edited { .. }) | None => {}
        }
        self.picked = self.picked.filter(|i| *i < self.annots.len());
    }

    fn redo_action(&mut self) {
        self.cancel_discard();
        match self.redo.pop() {
            Some(Redo::Add(a)) => {
                let pix = matches!(a.shape, Shape::Redact(..));
                self.annots.push(a);
                self.history.push(Action::Added);
                if pix {
                    self.rebake();
                }
            }
            Some(Redo::AddMany(v)) => {
                self.history.push(Action::AddedMany(v.len()));
                self.annots.extend(v);
            }
            Some(Redo::Move { idx, delta }) => {
                if let Some(a) = self.annots.get_mut(idx) {
                    a.translate(delta);
                }
                self.history.push(Action::Moved { idx, delta });
                if self.is_redact(idx) {
                    self.rebake();
                }
            }
            Some(Redo::Delete { idx }) if idx < self.annots.len() => {
                let pix = self.is_redact(idx);
                let annot = self.annots.remove(idx);
                self.history.push(Action::Deleted { idx, annot });
                if pix {
                    self.rebake();
                }
            }
            Some(Redo::Edit { idx, annot }) if idx < self.annots.len() => {
                let pix = self.is_redact(idx);
                let before = std::mem::replace(&mut self.annots[idx], annot);
                self.history.push(Action::Edited {
                    idx,
                    before,
                    restyle: false,
                });
                if pix {
                    self.rebake();
                }
            }
            Some(Redo::Delete { .. }) | Some(Redo::Edit { .. }) => {}
            None => {}
        }
        self.picked = None;
    }

    /// Estilo mostrado no painel: o da anotação escolhida (se houver) ou o da ferramenta.
    fn current_style(&self) -> Style {
        match self.picked.and_then(|i| self.annots.get(i)) {
            Some(a) if self.tool == Tool::Select => Style {
                color: Color32::from_rgb(a.color[0], a.color[1], a.color[2]),
                width: a.width,
                dash: a.dash,
                shadow: a.shadow,
                filled: a.filled,
            },
            _ => self.style(),
        }
    }

    /// Ferramenta cujas opções o painel mostra: a da anotação escolhida, se for o caso.
    fn panel_tool(&self) -> Tool {
        match self.picked.and_then(|i| self.annots.get(i)) {
            Some(a) if self.tool == Tool::Select => a.tool(),
            _ => self.tool,
        }
    }

    /// Aplica um estilo novo à anotação escolhida, guardando o passo para o Ctrl+Z.
    fn restyle_picked(&mut self, st: Style) {
        let Some(idx) = self.picked.filter(|i| *i < self.annots.len()) else {
            return;
        };
        let before = self.annots[idx].clone();
        {
            let a = &mut self.annots[idx];
            a.color = [st.color.r(), st.color.g(), st.color.b(), 255];
            a.width = st.width;
            a.dash = st.dash;
            a.shadow = st.shadow;
            a.filled = st.filled;
        }
        let merge = matches!(
            self.history.last(),
            Some(Action::Edited { idx: i, restyle: true, .. }) if *i == idx
        );
        if !merge {
            self.history.push(Action::Edited {
                idx,
                before,
                restyle: true,
            });
        }
        self.redo.clear();
        if self.is_redact(idx) {
            self.rebake();
        }
    }

    fn delete_picked(&mut self) {
        self.cancel_discard();
        let Some(idx) = self.picked.filter(|i| *i < self.annots.len()) else {
            return;
        };
        let pix = self.is_redact(idx);
        let annot = self.annots.remove(idx);
        self.history.push(Action::Deleted { idx, annot });
        self.redo.clear();
        self.picked = None;
        if pix {
            self.rebake();
        }
    }

    /// Pode descartar as anotações? Se houver alguma, a primeira tentativa só mostra `warning`
    /// e a segunda, com o mesmo aviso ainda na tela, confirma.
    fn confirm_discard(&mut self, warning: &'static str) -> bool {
        if self.annots.is_empty() || self.message.as_deref() == Some(t(warning)) {
            return true;
        }
        self.message = Some(t(warning).to_string());
        false
    }

    /// Voltou a trabalhar depois do aviso: a próxima tentativa avisa de novo.
    fn cancel_discard(&mut self) {
        let msg = self.message.as_deref();
        if msg == Some(t(ESC_DISCARDS)) || msg == Some(t(MONITOR_DISCARDS)) {
            self.message = None;
        }
    }

    /// Leva a seleção para o monitor `m`. As anotações pertencem ao monitor em que foram feitas,
    /// então a troca as descarta, mas só depois de confirmada. Devolve se `m` ficou ativo.
    fn switch_monitor(&mut self, m: usize) -> bool {
        if self.active == Some(m) {
            return true;
        }
        if !self.confirm_discard(MONITOR_DISCARDS) {
            return false;
        }
        self.activate(m);
        self.cancel_discard();
        true
    }

    fn next_number(&self) -> u32 {
        self.annots
            .iter()
            .filter(|a| matches!(a.shape, Shape::Number { .. }))
            .count() as u32
            + 1
    }

    fn commit_text(&mut self) {
        if let Some(ed) = self.editing.take() {
            if !ed.text.trim().is_empty() {
                let a = self.make_annot(
                    Tool::Text,
                    Shape::Text {
                        pos: ed.pos,
                        text: ed.text,
                    },
                );
                self.push_annot(a);
            }
        }
    }

    fn selection_px(&self) -> Option<[u32; 4]> {
        let [l, t, r, b] = self.sel?;
        let (w, h) = self.screens[self.active?].original.dimensions();
        let l = l.max(0.0).round() as u32;
        let t = t.max(0.0).round() as u32;
        let r = (r.round() as u32).min(w);
        let b = (b.round() as u32).min(h);
        (r > l + 1 && b > t + 1).then_some([l, t, r - l, b - t])
    }

    /// Abre o editor com uma região já escolhida: a última capturada (se a tela inteira não
    /// foi a última) ou um trecho pequeno e centralizado.
    pub fn preselect(&mut self) {
        if !self.cfg.capture.start_region || !self.cfg.after.open_editor || self.screens.is_empty()
        {
            return;
        }
        let saved = region::load();
        let m = saved.map_or(0, |s| s.monitor).min(self.screens.len() - 1);
        let (w, h) = self.screens[m].original.dimensions();
        let (w, h) = (w as f32, h as f32);
        let sel = saved.filter(|s| s.monitor == m).map_or_else(
            || region::default_rect(w, h),
            |s| region::from_fractions(s.frac, w, h),
        );
        self.active = Some(m);
        self.sel = Some(sel);
        self.tool = Tool::Select;
        self.fresh = true;
    }

    /// Guarda a região para a próxima captura (a tela inteira não conta).
    fn remember_region(&self) {
        let (Some(m), Some(sel)) = (self.active, self.sel) else {
            return;
        };
        if !self.cfg.capture.start_region {
            return;
        }
        let (w, h) = self.screens[m].original.dimensions();
        let (w, h) = (w as f32, h as f32);
        if !region::is_whole(sel, w, h) {
            region::save(&region::Saved {
                monitor: m,
                frac: region::to_fractions(sel, w, h),
            });
        }
    }

    fn export(&mut self) -> Option<RgbaImage> {
        self.commit_text();
        self.remember_region();
        annot::render(
            self.screens[self.active?].base(),
            self.selection_px()?,
            &self.annots,
        )
    }

    /// Enter ou botão em destaque: a ação principal escolhida em Configurações > Geral.
    fn do_primary(&mut self, ctx: &egui::Context) {
        match self.cfg.after.primary {
            Primary::Copy => self.do_copy(ctx),
            Primary::Save => self.do_save(ctx),
            Primary::SaveAs => self.do_save_as(ctx),
            Primary::Pin => self.do_pin(ctx),
            Primary::OpenWith => self.do_open_with(ctx),
        }
    }

    /// Copiar (Ctrl+C): faz o que estiver ligado em Configurações > Geral.
    fn do_copy(&mut self, ctx: &egui::Context) {
        self.finish(ctx, post::Action::Primary);
    }

    /// Botão Salvar: só grava o arquivo.
    fn do_save(&mut self, ctx: &egui::Context) {
        self.finish(ctx, post::Action::SaveOnly);
    }

    /// Salvar como… (`Ctrl+Shift+S`): abre o seletor do sistema sem bloquear a interface.
    fn do_save_as(&mut self, ctx: &egui::Context) {
        if self.save_as_rx.is_some() || self.selection_px().is_none() {
            return;
        }
        let title = t("Salvar como…");
        let name = crate::files::preview(&self.cfg.files);
        let dir = self.cfg.files.resolved_dir();
        let (tx, rx) = std::sync::mpsc::channel();
        self.save_as_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(pick_save_file(title, &name, Some(&dir)));
        });
        ctx.request_repaint();
    }

    fn poll_save_as(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.save_as_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Some(path)) => {
                self.save_as_rx = None;
                let Some(img) = self.export() else { return };
                match post::finish_at(&img, &self.cfg, &path) {
                    Ok(saved) => {
                        println!("{}", saved.display());
                        if self.cfg.after.feedback {
                            self.closing = Some(std::time::Instant::now());
                            ctx.request_repaint();
                        } else {
                            Self::close_all(ctx);
                        }
                    }
                    Err(e) => self.message = Some(e),
                }
            }
            Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.save_as_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }
    }

    fn finish(&mut self, ctx: &egui::Context, action: post::Action) {
        let Some(img) = self.export() else { return };
        let res = match &self.output {
            Some(crate::cli::OutputTarget::Stdout) => crate::write_png_stdout(&img).map(|()| None),
            Some(crate::cli::OutputTarget::File(path)) => {
                crate::files::save_to(&img, path, self.cfg.files.quality, self.cfg.files.format)
                    .map(Some)
            }
            None => post::finish(&img, &self.cfg, action),
        };
        match res {
            Ok(saved) => {
                if let Some(p) = saved {
                    println!("{}", p.display());
                }
                if self.output.is_none() && self.cfg.after.feedback {
                    self.closing = Some(std::time::Instant::now());
                    ctx.request_repaint();
                } else {
                    Self::close_all(ctx);
                }
            }
            Err(e) => self.message = Some(e),
        }
    }

    /// Fixa a captura numa janela flutuante e fecha o editor.
    fn do_pin(&mut self, ctx: &egui::Context) {
        let Some(img) = self.export() else { return };
        let sent = crate::external::save_temp(&img, "fixada")
            .and_then(|p| crate::external::spawn_child("--pin", &p));
        match sent {
            Ok(()) => Self::close_all(ctx),
            Err(e) => self.message = Some(e),
        }
    }

    /// Abre a captura em outro programa (escolhido no seletor do sistema) e fecha o editor.
    /// Com "salvar" ligado, o arquivo vai para a pasta das capturas; senão, para o cache.
    fn do_open_with(&mut self, ctx: &egui::Context) {
        let Some(img) = self.export() else { return };
        let file = if self.cfg.after.save {
            crate::files::save(&img, &self.cfg.files)
        } else {
            crate::external::save_temp(&img, "aberta")
        };
        match file.and_then(|p| crate::external::spawn_child("--open-with", &p)) {
            Ok(()) => Self::close_all(ctx),
            Err(e) => self.message = Some(e),
        }
    }

    /// Fecha o editor e abre a janela de configurações.
    fn open_settings(&mut self, ctx: &egui::Context) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg("--settings").spawn();
        }
        Self::close_all(ctx);
    }

    fn select_all(&mut self, m: usize) {
        if m >= self.screens.len() || !self.switch_monitor(m) {
            return;
        }
        let (w, h) = self.screens[m].original.dimensions();
        self.sel = Some([0.0, 0.0, w as f32, h as f32]);
        self.drag = None;
        self.current = None;
        self.picked = None;
    }

    fn do_pick_color(&mut self, ctx: &egui::Context, m: usize, ptr: Pos2) {
        let Some(sc) = self.screens.get(m) else {
            return;
        };
        let (iw, ih) = sc.original.dimensions();
        if iw == 0 || ih == 0 {
            return;
        }
        let screen = ctx.content_rect();
        let scale = ctx.pixels_per_point();
        let cx = (((ptr.x - screen.left()) * scale).floor() as i32).clamp(0, iw as i32 - 1) as u32;
        let cy = (((ptr.y - screen.top()) * scale).floor() as i32).clamp(0, ih as i32 - 1) as u32;
        let c = sc.original.get_pixel(cx, cy).0;
        let hex = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
        match post::finish_color(&hex, &self.cfg) {
            Ok(()) => {
                println!("{hex}");
                Self::close_all(ctx);
            }
            Err(e) => self.message = Some(e),
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context, win: usize, m: usize) {
        // Digitando texto: as teclas pertencem ao campo (Esc e Enter tratados no editor).
        if self.editing.is_some() || self.closing.is_some() {
            return;
        }
        let (
            esc,
            enter,
            copy,
            save,
            save_as,
            undo,
            redo,
            delete,
            key,
            pin,
            open,
            select_all,
            pick_color,
            cover,
            ptr,
            here,
        ) = ctx.input(|i| {
            let ctrl = i.modifiers.command;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;
            let copy_ev = i.events.iter().any(|e| matches!(e, egui::Event::Copy))
                || (ctrl && i.key_pressed(egui::Key::C));
            let key = TOOLS.iter().position(|t| {
                !ctrl
                    && (i.key_pressed(t.key)
                        || (t.tool == Tool::Select && i.key_pressed(egui::Key::M)))
            });
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
                copy_ev,
                ctrl && !shift && i.key_pressed(egui::Key::S),
                ctrl && shift && i.key_pressed(egui::Key::S),
                ctrl && !shift && i.key_pressed(egui::Key::Z),
                ctrl && ((shift && i.key_pressed(egui::Key::Z)) || i.key_pressed(egui::Key::Y)),
                i.key_pressed(egui::Key::Delete),
                key,
                ctrl && i.key_pressed(egui::Key::P),
                ctrl && i.key_pressed(egui::Key::O),
                ctrl && i.key_pressed(egui::Key::A),
                !ctrl
                    && !alt
                    && (i.key_pressed(egui::Key::C)
                        || i.events.iter().any(
                            |e| matches!(e, egui::Event::Text(t) if t.eq_ignore_ascii_case("c")),
                        )),
                !ctrl && !alt && i.key_pressed(egui::Key::T),
                i.pointer.latest_pos(),
                i.focused || i.pointer.hover_pos().is_some(),
            )
        });
        if esc && self.more_open {
            self.more_open = false;
        } else if esc && self.eyedropper {
            self.eyedropper = false;
        } else if esc {
            if self.confirm_discard(ESC_DISCARDS) {
                Self::close_all(ctx);
            }
        } else if copy {
            self.do_copy(ctx);
        } else if enter {
            self.do_primary(ctx);
        } else if save_as {
            self.do_save_as(ctx);
        } else if save {
            self.do_save(ctx);
        } else if pin {
            self.do_pin(ctx);
        } else if open {
            self.do_open_with(ctx);
        } else if select_all && (here || (win == 0 && self.screens.len() == 1)) {
            self.select_all(m);
        } else if pick_color && (here || (win == 0 && self.screens.len() == 1)) {
            if let Some(p) = ptr {
                self.do_pick_color(ctx, m, p);
            }
        } else if redo {
            self.redo_action();
        } else if undo {
            self.undo();
        } else if cover {
            self.cover_exposed();
        } else if delete {
            self.delete_picked();
        }
        if key.is_some() {
            self.cancel_discard();
        }
        if let Some(n) = key {
            self.eyedropper = false;
            self.tool = TOOLS[n].tool;
        }
    }

    /// Campo de texto flutuante sobre o ponto clicado.
    #[allow(deprecated)]
    fn text_editor(&mut self, ctx: &egui::Context, screen: Rect, scale: f32) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.editing = None;
            return;
        }
        let style = self.styles[&Tool::Text];
        let px = text::size_for(style.width);
        let Some(ed) = self.editing.as_mut() else {
            return;
        };
        let pos = Pos2::new(
            screen.left() + ed.pos[0] / scale,
            screen.top() + ed.pos[1] / scale,
        );
        let mut done = false;
        egui::Area::new(egui::Id::new("text_editor"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let edit = egui::TextEdit::singleline(&mut ed.text)
                    .font(egui::FontId::new(px / scale, theme::bold()))
                    .text_color(style.color)
                    .hint_text(t("Digite…"))
                    .desired_width(240.0);
                let r = ui.add(edit);
                if !ed.focused {
                    r.request_focus();
                    ed.focused = true;
                }
                done = r.lost_focus();
            });
        if done {
            self.commit_text();
        }
    }

    /// Conteúdo de uma janela de tela cheia que cobre o monitor da janela `win`.
    pub fn draw_window(&mut self, ui: &mut egui::Ui, win: usize) {
        let ctx = &ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            Self::close_all(ctx);
        }
        self.poll_save_as(ctx);
        self.poll_detect(ctx);
        let m = self.screen_for_window(ctx, win);
        self.shortcuts(ctx, win, m);
        if self.tool != Tool::Select {
            self.picked = None;
        }

        let mut info = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| info = self.draw_screen(ui, m));
        if let Some((screen, sel_screen, scale)) = info {
            let busy = matches!(
                self.drag,
                Some(Drag::New { .. } | Drag::Resize { .. } | Drag::Move { .. })
            );
            if !busy {
                let tb = self.toolbar(ctx, screen, sel_screen);
                self.popover(ctx, screen, sel_screen, tb);
                self.more_menu(ctx, screen, tb);
            }
            self.text_editor(ctx, screen, scale);
            self.flash(ui, ctx, sel_screen);
        }
    }

    /// Clarão curto sobre a seleção depois de copiar ou salvar; fecha o editor ao terminar.
    fn flash(&mut self, ui: &egui::Ui, ctx: &egui::Context, sel_screen: Rect) {
        let Some(start) = self.closing else { return };
        let ms = start.elapsed().as_millis() as u64;
        if ms >= crate::feedback::FLASH_MS {
            Self::close_all(ctx);
            return;
        }
        let a = (crate::feedback::flash_alpha(ms) * 255.0) as u8;
        ui.ctx()
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                *FLASH_LAYER.get_or_init(|| egui::Id::unique("flash")),
            ))
            .rect_filled(sel_screen, 0.0, Color32::from_white_alpha(a));
        ctx.request_repaint();
    }

    /// Desenha o monitor `m` e trata o mouse. Se for o monitor ativo, devolve (tela, seleção, escala).
    fn draw_screen(&mut self, ui: &mut egui::Ui, m: usize) -> Option<(Rect, Rect, f32)> {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        let (iw, ih) = self.screens[m].original.dimensions();
        let bounds = (iw as f32, ih as f32);
        let scale = iw as f32 / screen.width(); // pixels da imagem por ponto
        let to_s = |p: P| Pos2::new(screen.left() + p[0] / scale, screen.top() + p[1] / scale);
        let to_i = |p: Pos2| -> P {
            [
                ((p.x - screen.left()) * scale).clamp(0.0, bounds.0),
                ((p.y - screen.top()) * scale).clamp(0.0, bounds.1),
            ]
        };

        let resp = ui.allocate_rect(screen, egui::Sense::click_and_drag());
        let painter = ui.painter().clone();
        painter.image(
            self.screens[m].tex.id(),
            screen,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );

        // --- interação ---
        if self.eyedropper && resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                self.do_pick_color(&ctx, m, p);
            }
        }
        if resp.drag_started()
            && self.tool == Tool::Select
            && self.active != Some(m)
            && !self.eyedropper
        {
            self.switch_monitor(m);
        }
        let mine = self.active == Some(m);
        let dim = Color32::from_black_alpha((self.cfg.appearance.dim as f32 * 2.55).round() as u8);
        let hit_r = 9.0 * scale;
        let tol = 6.0 * scale;
        let mut out = None;

        if mine {
            let pos = resp.interact_pointer_pos().map(to_i);
            let origin = ctx.input(|i| i.pointer.press_origin()).map(to_i).or(pos);
            let (shift, space) = ctx.input(|i| (i.modifiers.shift, i.key_down(egui::Key::Space)));
            let draws = matches!(
                self.tool,
                Tool::Pen
                    | Tool::Line
                    | Tool::Arrow
                    | Tool::Rect
                    | Tool::Ellipse
                    | Tool::Highlight
                    | Tool::Redact
            );
            let clamp_sel = |p: P, s: Option<Sel>| -> P {
                match s {
                    Some([l, t, r, b]) => [p[0].clamp(l, r), p[1].clamp(t, b)],
                    None => p,
                }
            };

            if resp.drag_started() && !self.eyedropper {
                self.message = None;
                self.fresh = false;
                if let Some(start) = origin {
                    let on_handle = self
                        .sel
                        .and_then(|s| selection::hit_handle(s, start, hit_r).map(|h| (h, s)));
                    let hit_annot = if self.tool == Tool::Select {
                        self.annots.iter().rposition(|a| a.hit(start, tol))
                    } else {
                        None
                    };
                    let on_annot_handle = if self.tool == Tool::Select {
                        self.picked
                            .and_then(|i| self.annots.get(i).map(|a| (i, a)))
                            .and_then(|(i, a)| {
                                a.handles()
                                    .into_iter()
                                    .find(|h| {
                                        (h.pos[0] - start[0]).hypot(h.pos[1] - start[1]) <= hit_r
                                    })
                                    .map(|h| (i, h))
                            })
                    } else {
                        None
                    };
                    if self.tool == Tool::Select && on_annot_handle.is_none() {
                        self.picked = hit_annot;
                    }
                    self.drag = if let Some((idx, handle)) = on_annot_handle {
                        self.resize_orig = self.annots.get(idx).cloned();
                        Some(Drag::ResizeAnnot { idx, handle })
                    } else if let Some(idx) = hit_annot {
                        Some(Drag::MoveAnnot {
                            idx,
                            last: start,
                            total: [0.0, 0.0],
                        })
                    } else if let Some((handle, orig)) = on_handle {
                        self.commit_text();
                        Some(Drag::Resize { handle, orig })
                    } else if self.tool == Tool::Select {
                        match self.sel {
                            Some(s) if selection::contains(s, start) => Some(Drag::Move {
                                grab: start,
                                orig: s,
                            }),
                            _ => Some(Drag::New { start, last: start }),
                        }
                    } else if draws {
                        Some(Drag::Draw(clamp_sel(start, self.sel)))
                    } else {
                        None
                    };
                }
            }

            if let (Some(d), Some(p)) = (self.drag, pos) {
                match d {
                    Drag::New { start, last } => {
                        // Espaço: arrasta a seleção inteira em vez de redimensionar.
                        let start = if space {
                            [start[0] + p[0] - last[0], start[1] + p[1] - last[1]]
                        } else {
                            start
                        };
                        let q = if shift && !space {
                            selection::square(start, p)
                        } else {
                            p
                        };
                        self.sel = Some(annot::norm(start, q));
                        self.drag = Some(Drag::New { start, last: p });
                    }
                    Drag::Resize { handle, orig } => {
                        self.sel = Some(selection::resize(orig, handle, p, bounds))
                    }
                    Drag::ResizeAnnot { idx, handle } => {
                        if let (Some(orig), Some(a)) =
                            (self.resize_orig.as_ref(), self.annots.get_mut(idx))
                        {
                            let mut q = clamp_sel(p, self.sel);
                            if shift {
                                if let Shape::Line(..) | Shape::Arrow(..) = orig.shape {
                                    q = clamp_sel(selection::snap45(handle.anchor, q), self.sel);
                                } else if !matches!(orig.shape, Shape::Pen(_)) {
                                    q = clamp_sel(selection::square(handle.anchor, q), self.sel);
                                }
                            }
                            a.resize_from(orig, handle, q);
                        }
                    }
                    Drag::MoveAnnot { idx, last, total } => {
                        let delta = [p[0] - last[0], p[1] - last[1]];
                        if let Some(a) = self.annots.get_mut(idx) {
                            a.translate(delta);
                        }
                        self.drag = Some(Drag::MoveAnnot {
                            idx,
                            last: p,
                            total: [total[0] + delta[0], total[1] + delta[1]],
                        });
                    }
                    Drag::Move { grab, orig } => {
                        self.sel = Some(selection::translate(
                            orig,
                            [p[0] - grab[0], p[1] - grab[1]],
                            bounds,
                        ))
                    }
                    Drag::Draw(start) => {
                        if self.sel.is_some() {
                            let mut p = clamp_sel(p, self.sel);
                            if shift {
                                p = match self.tool {
                                    Tool::Rect | Tool::Ellipse | Tool::Highlight | Tool::Redact => {
                                        selection::square(start, p)
                                    }
                                    Tool::Line | Tool::Arrow => selection::snap45(start, p),
                                    _ => p,
                                };
                                p = clamp_sel(p, self.sel);
                            }
                            let shape = match self.tool {
                                Tool::Pen => {
                                    let mut pts = match self.current.take() {
                                        Some(Annot {
                                            shape: Shape::Pen(v),
                                            ..
                                        }) => v,
                                        _ => vec![start],
                                    };
                                    if pts.last() != Some(&p) {
                                        pts.push(p);
                                    }
                                    Some(Shape::Pen(pts))
                                }
                                Tool::Line => Some(Shape::Line(start, p)),
                                Tool::Arrow => Some(Shape::Arrow(start, p)),
                                Tool::Rect => Some(Shape::Rect(start, p)),
                                Tool::Ellipse => Some(Shape::Ellipse(start, p)),
                                Tool::Highlight => Some(Shape::Highlight(start, p)),
                                Tool::Redact => Some(Shape::Redact(start, p)),
                                _ => None,
                            };
                            self.current = shape.map(|shape| self.make_annot(self.tool, shape));
                        }
                    }
                }
            }

            let mut quick = false;
            if resp.drag_stopped() {
                match self.drag.take() {
                    Some(Drag::New { .. }) => {
                        if self
                            .sel
                            .is_some_and(|[l, t, r, b]| r - l < 4.0 || b - t < 4.0)
                        {
                            self.sel = None;
                        } else if self.sel.is_some() {
                            self.tool = Tool::Select;
                            quick = !self.cfg.after.open_editor;
                        }
                    }
                    Some(Drag::Draw(_)) => {
                        if let Some(a) = self.current.take() {
                            self.push_annot(a);
                        }
                    }
                    Some(Drag::ResizeAnnot { idx, .. }) => {
                        if let Some(before) = self.resize_orig.take() {
                            self.history.push(Action::Edited {
                                idx,
                                before,
                                restyle: false,
                            });
                            self.redo.clear();
                        }
                        if self.is_redact(idx) {
                            self.rebake();
                        }
                    }
                    Some(Drag::MoveAnnot { idx, total, .. }) if total != [0.0, 0.0] => {
                        self.history.push(Action::Moved { idx, delta: total });
                        self.redo.clear();
                        if self.is_redact(idx) {
                            self.rebake();
                        }
                    }
                    _ => {}
                }
                if quick {
                    self.do_primary(&ctx);
                }
            }

            // Texto e número: um clique dentro da seleção.
            if resp.clicked() && matches!(self.tool, Tool::Text | Tool::Number) {
                if let (Some(p), Some(s)) = (pos, self.sel) {
                    if selection::contains(s, p) {
                        self.commit_text();
                        if self.tool == Tool::Number {
                            let n = self.next_number();
                            let a = self.make_annot(Tool::Number, Shape::Number { pos: p, n });
                            self.push_annot(a);
                        } else {
                            self.editing = Some(Editing {
                                pos: p,
                                text: String::new(),
                                focused: false,
                            });
                        }
                    }
                }
            }

            // Mover: um clique só escolhe o elemento (para apagar com Delete).
            if resp.clicked() && self.tool == Tool::Select {
                if let Some(p) = pos {
                    let on_handle = self
                        .picked
                        .and_then(|i| self.annots.get(i))
                        .is_some_and(|a| {
                            a.handles()
                                .iter()
                                .any(|h| (h.pos[0] - p[0]).hypot(h.pos[1] - p[1]) <= hit_r)
                        });
                    if !on_handle {
                        self.picked = self.annots.iter().rposition(|a| a.hit(p, tol));
                    }
                }
            }

            // Cursor
            if resp.hovered() {
                let hover = ctx.pointer_hover_pos().map(to_i);
                let icon = match (hover, self.sel) {
                    _ if self.eyedropper => CursorIcon::Crosshair,
                    (Some(h), Some(s)) => {
                        let on_handle = self.tool == Tool::Select
                            && self
                                .picked
                                .and_then(|i| self.annots.get(i))
                                .is_some_and(|a| {
                                    a.handles()
                                        .iter()
                                        .any(|k| (k.pos[0] - h[0]).hypot(k.pos[1] - h[1]) <= hit_r)
                                });
                        if matches!(self.drag, Some(Drag::MoveAnnot { .. })) {
                            CursorIcon::Grabbing
                        } else if on_handle || matches!(self.drag, Some(Drag::ResizeAnnot { .. })) {
                            CursorIcon::Crosshair
                        } else if self.tool == Tool::Select
                            && self.annots.iter().any(|a| a.hit(h, tol))
                        {
                            CursorIcon::Grab
                        } else if let Some(hd) = selection::hit_handle(s, h, hit_r) {
                            handle_cursor(hd)
                        } else if self.tool == Tool::Select && selection::contains(s, h) {
                            CursorIcon::Move
                        } else if self.tool == Tool::Text {
                            CursorIcon::Text
                        } else {
                            CursorIcon::Crosshair
                        }
                    }
                    _ => CursorIcon::Crosshair,
                };
                ctx.set_cursor_icon(icon);
            }
        } else if resp.hovered() && self.tool == Tool::Select {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }

        // --- desenho ---
        match (mine, self.sel) {
            (true, Some([l, t, r, b])) => {
                let sr = Rect::from_min_max(to_s([l, t]), to_s([r, b]));
                out = Some((screen, sr, scale));
                painter.rect_filled(
                    Rect::from_min_max(screen.min, Pos2::new(screen.right(), sr.top())),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(screen.left(), sr.bottom()), screen.max),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(screen.left(), sr.top()),
                        Pos2::new(sr.left(), sr.bottom()),
                    ),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(sr.right(), sr.top()),
                        Pos2::new(screen.right(), sr.bottom()),
                    ),
                    0.0,
                    dim,
                );
                painter.rect_stroke(
                    sr,
                    0.0,
                    Stroke::new(1.5, theme::accent()),
                    StrokeKind::Outside,
                );

                let clipped = painter.with_clip_rect(sr);
                for a in self.annots.iter().chain(self.current.iter()) {
                    draw_annot(&clipped, a, &to_s, scale, &mut self.text_cache, &ctx);
                }
                for f in self.exposed() {
                    let [fl, ft, fr, fb] = f.rect.map(|v| v as f32);
                    clipped.rect_stroke(
                        Rect::from_min_max(to_s([fl, ft]), to_s([fr, fb])).expand(2.0),
                        2.0,
                        Stroke::new(2.0, theme::PINK),
                        StrokeKind::Outside,
                    );
                }
                if let Some(a) = self.picked.and_then(|i| self.annots.get(i)) {
                    let bx = a.bounds();
                    let r =
                        Rect::from_min_max(to_s([bx[0], bx[1]]), to_s([bx[2], bx[3]])).expand(4.0);
                    clipped.rect_stroke(
                        r,
                        3.0,
                        Stroke::new(1.5, theme::accent_hover()),
                        StrokeKind::Middle,
                    );
                    for h in a.handles() {
                        let hr = Rect::from_center_size(to_s(h.pos), egui::vec2(9.0, 9.0));
                        clipped.rect_filled(hr, 2.0, Color32::WHITE);
                        clipped.rect_stroke(
                            hr,
                            2.0,
                            Stroke::new(1.5, theme::accent()),
                            StrokeKind::Outside,
                        );
                    }
                }

                for h in selection::HANDLES {
                    let c = to_s(selection::handle_pos([l, t, r, b], h));
                    let hr = Rect::from_center_size(c, egui::vec2(9.0, 9.0));
                    painter.rect_filled(hr, 2.0, Color32::WHITE);
                    painter.rect_stroke(
                        hr,
                        2.0,
                        Stroke::new(1.5, theme::accent()),
                        StrokeKind::Outside,
                    );
                }
                if self.cfg.appearance.show_dimensions {
                    self.badges(&painter, screen, sr, [l, t, r, b]);
                }
                self.legend(&painter, screen);
            }
            _ => {
                painter.rect_filled(screen, 0.0, dim);
            }
        }

        // O aviso aparece também no monitor de destino, que é para onde se está olhando.
        if !mine && self.message.as_deref() == Some(t(MONITOR_DISCARDS)) {
            self.hint(&painter, screen, t(MONITOR_DISCARDS));
        } else if self.active.is_none()
            || (mine && self.fresh)
            || (!mine && self.tool == Tool::Select)
        {
            self.hint(
                &painter,
                screen,
                t(
                    "Arraste para selecionar a região   ·   Ctrl+A monitor inteiro   ·   C copia a cor   ·   Esc cancela",
                ),
            );
        }

        // Lupa de pixels: enquanto se escolhe a região.
        let choosing = if mine {
            matches!(self.drag, Some(Drag::New { .. }))
        } else {
            self.active.is_none()
        };
        let choosing = choosing || self.eyedropper;
        if choosing
            && (self.cfg.appearance.magnifier || self.eyedropper)
            && (resp.hovered() || resp.dragged())
        {
            if let Some(ptr) = ctx.pointer_latest_pos() {
                self.loupe(&ctx, &painter, m, screen, scale, ptr);
            }
        }
        out
    }
}

/// Traço contínuo ou tracejado no preview.
fn add_stroke(
    p: &egui::Painter,
    pts: Vec<Pos2>,
    stroke: Stroke,
    dash: Option<(f32, f32)>,
    scale: f32,
) {
    match dash {
        None => {
            p.add(egui::Shape::line(pts, stroke));
        }
        Some((on, off)) => {
            p.extend(egui::Shape::dashed_line(
                &pts,
                stroke,
                on / scale,
                off / scale,
            ));
        }
    }
}

fn draw_annot(
    p: &egui::Painter,
    a: &Annot,
    to_s: &impl Fn(P) -> Pos2,
    scale: f32,
    cache: &mut TextCache,
    ctx: &egui::Context,
) {
    if a.shadow {
        for s in annot::shadow_layers(a) {
            draw_annot(p, &s, to_s, scale, cache, ctx);
        }
    }
    let col = Color32::from_rgba_unmultiplied(a.color[0], a.color[1], a.color[2], a.color[3]);
    let stroke = Stroke::new(a.width / scale, col);
    let dash = annot::dash_pattern(a.dash, a.width);
    let pt = |q: &P| to_s(*q);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    match &a.shape {
        Shape::Pen(pts) => {
            if pts.len() > 1 {
                p.add(egui::Shape::line(pts.iter().map(pt).collect(), stroke));
            }
        }
        Shape::Line(s, e) => add_stroke(p, vec![pt(s), pt(e)], stroke, dash, scale),
        Shape::Arrow(s, e) => {
            if let Some((base, tri)) = annot::arrow_head(*s, *e, a.width) {
                add_stroke(p, vec![pt(s), to_s(base)], stroke, dash, scale);
                p.add(egui::Shape::convex_polygon(
                    tri.iter().map(pt).collect(),
                    col,
                    Stroke::NONE,
                ));
            }
        }
        Shape::Rect(s, e) => {
            let r = Rect::from_two_pos(pt(s), pt(e));
            if a.filled {
                p.rect_filled(r, 0.0, col);
            } else if dash.is_some() {
                let pts = vec![
                    r.left_top(),
                    r.right_top(),
                    r.right_bottom(),
                    r.left_bottom(),
                    r.left_top(),
                ];
                add_stroke(p, pts, stroke, dash, scale);
            } else {
                p.rect_stroke(r, 0.0, stroke, StrokeKind::Middle);
            }
        }
        Shape::Ellipse(s, e) => {
            let r = Rect::from_two_pos(pt(s), pt(e));
            if a.filled {
                p.add(egui::epaint::EllipseShape::filled(
                    r.center(),
                    r.size() / 2.0,
                    col,
                ));
            } else if dash.is_some() {
                let (c, rad) = (r.center(), r.size() / 2.0);
                let pts = (0..=96)
                    .map(|i| {
                        let t = i as f32 / 96.0 * std::f32::consts::TAU;
                        Pos2::new(c.x + rad.x * t.cos(), c.y + rad.y * t.sin())
                    })
                    .collect();
                add_stroke(p, pts, stroke, dash, scale);
            } else {
                p.add(egui::epaint::EllipseShape::stroke(
                    r.center(),
                    r.size() / 2.0,
                    stroke,
                ));
            }
        }
        Shape::Highlight(s, e) => {
            let c = Color32::from_rgba_unmultiplied(
                a.color[0],
                a.color[1],
                a.color[2],
                annot::HIGHLIGHT_ALPHA,
            );
            p.rect_filled(Rect::from_two_pos(pt(s), pt(e)), 0.0, c);
        }
        Shape::Redact(s, e) => {
            let [l, t, r, b] = annot::bar_rect(*s, *e);
            let area = Rect::from_min_max(to_s([l, t]), to_s([r, b]));
            if a.filled {
                p.rect_filled(area, 0.0, col);
                return;
            }
            // O pixelado já está na textura; só um contorno.
            p.rect_stroke(
                area,
                0.0,
                Stroke::new(1.0, Color32::WHITE),
                StrokeKind::Middle,
            );
        }
        Shape::Text { pos, text: s } => {
            let px = text::size_for(a.width);
            let mut tc = a.color;
            if a.filled {
                if let Some(b) = annot::text_box(a) {
                    let r = Rect::from_min_max(
                        to_s([b[0].round(), b[1].round()]),
                        to_s([b[2].round(), b[3].round()]),
                    );
                    p.rect_filled(r, annot::label_radius(px) / scale, col);
                }
                tc = annot::contrast_color(a.color);
            }
            if let Some((tex, ox, oy, w, h)) = cache.get(ctx, s, px, tc, Anchor::TopLeft) {
                let tl = to_s([pos[0].round() + *ox as f32, pos[1].round() + *oy as f32]);
                p.image(
                    tex.id(),
                    Rect::from_min_size(tl, egui::vec2(*w as f32, *h as f32) / scale),
                    uv,
                    Color32::WHITE,
                );
            }
        }
        Shape::Number { pos, n } => {
            let (r, px) = annot::number_geometry(*n, a.width);
            let c = [pos[0].round(), pos[1].round()];
            p.circle_filled(to_s(c), r / scale, col);
            if let Some((tex, ox, oy, w, h)) = cache.get(
                ctx,
                &n.to_string(),
                px,
                annot::contrast_color(a.color),
                Anchor::Center,
            ) {
                let tl = to_s([c[0] + *ox as f32, c[1] + *oy as f32]);
                p.image(
                    tex.id(),
                    Rect::from_min_size(tl, egui::vec2(*w as f32, *h as f32) / scale),
                    uv,
                    Color32::WHITE,
                );
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn pick_save_file(
    title: &str,
    current_name: &str,
    dir: Option<&std::path::Path>,
) -> Option<std::path::PathBuf> {
    use ashpd::desktop::file_chooser::SelectedFiles;
    let mut req = SelectedFiles::save_file()
        .title(title)
        .current_name(current_name)
        .modal(true);
    if let Some(d) = dir.filter(|p| p.is_dir()) {
        req = req.current_folder(d).ok()?;
    }
    let resp = pollster::block_on(async { req.send().await?.response() }).ok()?;
    let uri = resp.uris().first()?.to_string();
    url::Url::parse(&uri).ok()?.to_file_path().ok()
}

#[cfg(not(target_os = "linux"))]
fn pick_save_file(_: &str, _: &str, _: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // Dois monitores iguais, lado a lado.
    const A: Option<[f32; 4]> = Some([0.0, 0.0, 1920.0, 1080.0]);
    const B: Option<[f32; 4]> = Some([1920.0, 0.0, 1920.0, 1080.0]);

    fn app() -> App {
        let img = RgbaImage::from_pixel(40, 40, image::Rgba([255; 4]));
        let ctx = egui::Context::default();
        let mut a = App::new(
            &ctx,
            vec![(img.clone(), None), (img, None)],
            Config::default(),
            None,
        );
        a.active = Some(0);
        a
    }

    #[test]
    fn esc_closes_at_once_without_annotations() {
        assert!(app().confirm_discard(ESC_DISCARDS));
    }

    #[test]
    fn esc_asks_before_discarding_annotations() {
        let mut a = app();
        let line = |a: &App| a.make_annot(Tool::Line, Shape::Line([1.0, 1.0], [9.0, 9.0]));
        a.push_annot(line(&a));
        assert!(!a.confirm_discard(ESC_DISCARDS), "o primeiro Esc avisa");
        a.push_annot(line(&a));
        assert!(
            !a.confirm_discard(ESC_DISCARDS),
            "desenhar de novo rearma o aviso"
        );
        assert!(
            a.confirm_discard(ESC_DISCARDS),
            "o segundo Esc seguido fecha"
        );
    }

    #[test]
    fn changing_monitor_asks_before_discarding_annotations() {
        let mut a = app();
        let line = a.make_annot(Tool::Line, Shape::Line([1.0, 1.0], [9.0, 9.0]));
        a.push_annot(line);
        // O aviso do Esc não vale como confirmação da troca.
        assert!(!a.confirm_discard(ESC_DISCARDS));
        assert!(!a.switch_monitor(1));
        assert_eq!((a.active, a.annots.len()), (Some(0), 1), "nada se perde");
        assert!(a.switch_monitor(0), "ficar no mesmo monitor é livre");
        assert!(a.switch_monitor(1));
        assert_eq!((a.active, a.annots.len()), (Some(1), 0));
        assert!(a.message.is_none());
        assert!(a.switch_monitor(0), "sem anotações, troca direto");
    }

    #[test]
    fn select_all_never_carries_annotations_to_another_monitor() {
        let mut a = app();
        let bar = a.make_annot(Tool::Redact, Shape::Redact([1.0, 1.0], [9.0, 9.0]));
        a.push_annot(bar);
        a.select_all(0);
        assert_eq!(a.annots.len(), 1, "no mesmo monitor, mantém");
        a.select_all(1);
        assert_eq!((a.active, a.annots.len()), (Some(0), 1), "primeiro avisa");
        a.select_all(1);
        assert_eq!((a.active, a.annots.len()), (Some(1), 0));
        assert_eq!(a.sel, Some([0.0, 0.0, 40.0, 40.0]));
    }

    #[test]
    fn switching_between_bar_and_pixelate_updates_the_base_image() {
        let mut a = app();
        let bar = a.make_annot(Tool::Redact, Shape::Redact([1.0, 1.0], [30.0, 30.0]));
        a.push_annot(bar);
        assert!(a.screens[0].baked.is_none());
        a.tool = Tool::Select;
        a.picked = Some(0);
        let mut st = a.current_style();
        st.filled = false;
        a.restyle_picked(st);
        assert!(a.screens[0].baked.is_some());
        a.undo();
        assert!(a.screens[0].baked.is_none());
    }

    #[test]
    fn position_decides_when_sizes_are_equal() {
        // A janela 0 caiu no monitor da direita: só a posição denuncia.
        assert_eq!(
            pick_screen(&[A, B], Some((2900.0, 500.0)), Some((1920.0, 1080.0)), 0),
            1
        );
        assert_eq!(
            pick_screen(&[A, B], Some((900.0, 500.0)), Some((1920.0, 1080.0)), 1),
            0
        );
    }

    #[test]
    fn without_position_the_size_decides() {
        let small = Some([3840.0, 0.0, 1280.0, 720.0]);
        // Wayland: só o tamanho. A janela 0 está num monitor 1280x720.
        assert_eq!(pick_screen(&[A, small], None, Some((1280.0, 720.0)), 0), 1);
        // Tamanhos iguais e sem posição: fica a ordem original.
        assert_eq!(pick_screen(&[A, B], None, Some((1920.0, 1080.0)), 1), 1);
    }

    #[test]
    fn bogus_position_falls_back_to_size() {
        // Posição (0,0) caiu no monitor A, mas a janela diz estar num 1280x720.
        let small = Some([1920.0, 0.0, 1280.0, 720.0]);
        assert_eq!(
            pick_screen(&[A, small], Some((10.0, 10.0)), Some((1280.0, 720.0)), 0),
            1
        );
    }

    #[test]
    fn nothing_known_keeps_the_window_index() {
        assert_eq!(pick_screen(&[None, None], None, None, 1), 1);
        assert_eq!(pick_screen(&[A, B], Some((9999.0, 9999.0)), None, 0), 0);
    }
}
