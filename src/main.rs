// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

mod annot;
mod app;
mod capture;
mod cli;
mod clip;
mod config;
mod demo;
mod external;
mod feedback;
mod files;
mod i18n;
mod icons;
mod instance;
mod monitors;
mod notify;
mod ocr;
mod pin;
mod post;
mod region;
mod scan;
mod selection;
mod sensitive;
mod settings;
mod shortcut;
mod text;
mod theme;
mod tools;
mod widgets;

use crate::i18n::t;
use app::{App, window_builder};
use eframe::egui;
use image::RgbaImage;

/// Medição de tempo por fase, ligada por `RECORTE_DEBUG=1` (imprime no stderr).
pub(crate) fn mark(label: &str) {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    static ON: OnceLock<bool> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    if *ON.get_or_init(|| std::env::var_os("RECORTE_DEBUG").is_some()) {
        eprintln!("[{:>5} ms] {label}", start.elapsed().as_millis());
    }
}

fn main() -> eframe::Result<()> {
    mark("processo iniciou");
    let cli = match cli::parse(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            // --help também chega aqui: não é erro. O idioma vem da configuração.
            let _ = config::load();
            let msg = e.render();
            if e.is_info() {
                println!("{msg}")
            } else {
                eprintln!("recorte: {msg}")
            }
            std::process::exit(if e.is_info() { 0 } else { 2 });
        }
    };
    match cli.mode {
        cli::Mode::Post => {
            post::child_main();
            return Ok(());
        }
        cli::Mode::Settings => return settings::run(),
        cli::Mode::OpenWith => {
            if let Some(f) = &cli.file {
                external::open_with(f);
            }
            return Ok(());
        }
        cli::Mode::Pin => {
            let _ = config::load();
            return match &cli.file {
                Some(f) => pin::run(f),
                None => Ok(()),
            };
        }
        cli::Mode::Scan => {
            let _ = config::load(); // idioma das mensagens
            if let Some(Err(e)) = cli.file.as_ref().map(|f| scan::run(f, cli.output.as_ref())) {
                eprintln!("recorte: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        cli::Mode::Capture => {}
    }
    // Já capturando? Ignora o segundo atalho em vez de abrir outro Recorte por cima.
    let Some(_lock) = instance::acquire() else {
        return Ok(());
    };
    let cfg = config::load();
    mark("configuração lida");

    let demo = std::env::var_os("RECORTE_DEMO").is_some();
    if !demo {
        if let Some(secs) = cli::resolve_delay(&cli, cfg.capture.delay) {
            if cfg.after.notify {
                notify::countdown(secs);
            } else {
                std::thread::sleep(std::time::Duration::from_secs(secs as u64));
            }
            mark("atraso concluído");
        }
    }
    let shot = if demo {
        None
    } else {
        match capture::capture() {
            Ok(img) => Some(img),
            Err(e) => {
                // Aberto pela tecla Print não há terminal: sem o aviso, nada aconteceria.
                eprintln!("recorte: {e}");
                notify::simple(t("Não foi possível concluir a captura"), &e);
                std::process::exit(1);
            }
        }
    };

    mark("captura pronta (portal + decodificação)");
    if cli.fullscreen {
        if let Some(img) = &shot {
            return run_fullscreen(img, &cfg, cli.output.as_ref());
        }
    }
    let mons = monitors::list();
    mark("layout dos monitores");
    let shot = shot.unwrap_or_else(|| {
        let w = mons.iter().map(|m| m.x + m.w).max().unwrap_or(1920)
            - mons.iter().map(|m| m.x).min().unwrap_or(0);
        let h = mons.iter().map(|m| m.y + m.h).max().unwrap_or(1080)
            - mons.iter().map(|m| m.y).min().unwrap_or(0);
        demo::image(w as u32, h as u32)
    });
    let crops = monitors::crops(&mons, shot.width(), shot.height());
    if std::env::var_os("RECORTE_DEBUG").is_some() {
        eprintln!(
            "imagem {}x{}\nmonitores {mons:?}\nrecortes {crops:?}",
            shot.width(),
            shot.height()
        );
    }
    // Um monitor só, cobrindo a captura toda: usa a própria imagem, sem copiar.
    let whole = crops.len() == 1 && crops[0] == [0, 0, shot.width(), shot.height()];
    let mut shot = Some(shot);
    let pieces: Vec<(RgbaImage, Option<[f32; 4]>)> = crops
        .iter()
        .enumerate()
        .map(|(i, [x, y, w, h])| {
            let logical = mons
                .get(i)
                .map(|m| [m.x as f32, m.y as f32, m.w as f32, m.h as f32]);
            let img = if whole {
                shot.take().expect("captura")
            } else {
                let src = shot.as_ref().expect("captura");
                image::imageops::crop_imm(src, *x, *y, *w, *h).to_image()
            };
            (img, logical)
        })
        .collect();
    drop(shot);
    mark("recortes por monitor");

    let output = cli.output.clone();
    let options = eframe::NativeOptions {
        viewport: window_builder(0),
        ..Default::default()
    };
    eframe::run_native(
        "recorte",
        options,
        Box::new(move |cc| {
            mark("janela e contexto GL criados");
            let mut app = App::new(&cc.egui_ctx, pieces, cfg, output);
            mark("app criado (fontes, tema, texturas)");
            if demo {
                app.load_demo();
            } else {
                app.preselect();
            }
            Ok(Box::new(Overlay {
                app,
                first_frame: true,
            }))
        }),
    )
}

/// Tela inteira: captura toda a área de trabalho e age direto, sem seleção nem editor.
fn run_fullscreen(
    img: &RgbaImage,
    cfg: &config::Config,
    output: Option<&cli::OutputTarget>,
) -> eframe::Result<()> {
    let res: Result<Option<std::path::PathBuf>, String> = match output {
        Some(cli::OutputTarget::Stdout) => write_png_stdout(img).map(|()| None),
        Some(cli::OutputTarget::File(path)) => {
            files::save_to(img, path, cfg.files.quality, cfg.files.format).map(Some)
        }
        None => post::finish(img, cfg, post::Action::Primary),
    };
    match res {
        Ok(Some(path)) => println!("{}", path.display()),
        Ok(None) => {}
        Err(e) => {
            eprintln!("recorte: {e}");
            notify::simple(t("Não foi possível concluir a captura"), &e);
            std::process::exit(1);
        }
    }
    mark("tela inteira concluída");
    Ok(())
}

pub(crate) fn write_png_stdout(img: &RgbaImage) -> Result<(), String> {
    use std::io::Write;
    let bytes = files::encode(img, config::Format::Png, 100)?;
    std::io::stdout()
        .write_all(&bytes)
        .map_err(|e| e.to_string())
}

/// Liga o `App` ao eframe: uma janela por monitor, a primeira é a raiz.
struct Overlay {
    app: App,
    first_frame: bool,
}

impl eframe::App for Overlay {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if std::mem::take(&mut self.first_frame) {
            mark("primeiro quadro desenhado");
        }
        self.app.draw_window(ui, 0);
        for win in 1..self.app.screen_count() {
            let id = egui::ViewportId::from_hash_of(("monitor", win));
            ctx.show_viewport_immediate(id, window_builder(win), |ui, _class| {
                self.app.draw_window(ui, win);
            });
        }
    }
}
