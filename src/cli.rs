// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Argumentos da linha de comando.

use crate::i18n::{t, tf};

/// O que o processo deve fazer.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    /// Capturar (com seleção de região, ou a tela inteira se `fullscreen`).
    Capture,
    Settings,
    /// Processo filho, sem janela: segura o clipboard e mostra a notificação.
    Post,
    /// Processo filho: escolhe com que programa abrir o arquivo (`--open-with ARQUIVO`).
    OpenWith,
    /// Processo filho: janela flutuante com a captura (`--pin ARQUIVO`).
    Pin,
    /// Procura dados sensíveis num arquivo de imagem (`--scan ARQUIVO`).
    Scan,
}

/// Onde gravar a captura quando especificada na linha de comando.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum OutputTarget {
    File(std::path::PathBuf),
    Stdout,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Cli {
    pub mode: Mode,
    /// Arquivo de `--pin`, `--open-with` e `--scan`.
    pub file: Option<std::path::PathBuf>,
    /// Captura toda a área de trabalho e age direto, sem selecionar região.
    pub fullscreen: bool,
    /// `None`: sem a opção. `Some(None)`: `--delay` sem número. `Some(Some(n))`: `--delay n`.
    pub delay: Option<Option<u32>>,
    /// Destino explícito (`-o`/`--output` ou `--stdout`).
    pub output: Option<OutputTarget>,
}

/// Espera usada por `--delay` sem número quando o atraso das configurações é 0.
pub const DEFAULT_FLAG_DELAY: u32 = 3;

/// O que `parse` devolve quando não há o que capturar: ajuda, versão ou um erro de uso.
#[derive(Debug, PartialEq, Eq)]
pub enum CliError {
    Help,
    Version,
    BadDelay(String),
    Unknown(String),
}

impl CliError {
    /// Ajuda e versão saem com sucesso; o resto é falha.
    pub fn is_info(&self) -> bool {
        matches!(self, CliError::Help | CliError::Version)
    }

    /// Texto para o terminal, no idioma atual.
    pub fn render(&self) -> String {
        match self {
            CliError::Help => usage(),
            CliError::Version => version(),
            CliError::BadDelay(v) => {
                format!("{}\n\n{}", tf("atraso inválido: {v}", &[("v", v)]), usage())
            }
            CliError::Unknown(o) => format!(
                "{}\n\n{}",
                tf("opção desconhecida: {opt}", &[("opt", o)]),
                usage()
            ),
        }
    }
}

/// Texto de `--help`, no idioma atual.
pub fn usage() -> String {
    let opts: [(String, &str); 8] = [
        (
            "(sem opções)".to_string(),
            t("escolhe uma região e abre o editor"),
        ),
        (
            "--fullscreen".to_string(),
            t("captura toda a tela e copia/salva direto, sem selecionar"),
        ),
        (
            format!("--delay [{}]", t("SEGUNDOS")),
            t("espera antes de capturar; sem número, usa o atraso das"),
        ),
        (
            format!("-o, --output {}", t("ARQUIVO")),
            t("salva no arquivo indicado (ou - para stdout em PNG)"),
        ),
        (
            "--stdout".to_string(),
            t("envia a captura em PNG para stdout"),
        ),
        (
            "--settings".to_string(),
            t("abre a janela de configurações"),
        ),
        (
            format!("--scan {}", t("ARQUIVO")),
            t("procura dados sensíveis na imagem (experimental); -o grava com tarjas"),
        ),
        ("-V, --version".to_string(), t("mostra a versão")),
    ];
    let mut out = format!("{}\n\n", t("Uso: recorte [opções]"));
    for (i, (opt, what)) in opts.iter().enumerate() {
        out.push_str(&format!("  {opt:<20}{what}\n"));
        if i == 2 {
            out.push_str(&format!(
                "  {:<20}{}\n",
                "",
                t("configurações (ou 3 s se ele for 0). --delay 0 captura na hora")
            ));
        }
    }
    out.push_str(&format!(
        "  {:<20}{}\n",
        "-h, --help",
        t("mostra esta ajuda")
    ));
    out.push_str(&format!(
        "\n{}\n{}",
        t("O atraso definido em Configurações > Geral vale para toda captura (0 = na hora)."),
        t("As opções --fullscreen e --delay podem ser combinadas.")
    ));
    out
}

/// Texto de `--version`.
pub fn version() -> String {
    format!("recorte {}", env!("CARGO_PKG_VERSION"))
}

pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, CliError> {
    let mut cli = Cli {
        mode: Mode::Capture,
        file: None,
        fullscreen: false,
        delay: None,
        output: None,
    };
    let mut it = args.into_iter().peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--settings" => cli.mode = Mode::Settings,
            "--post" => cli.mode = Mode::Post,
            "--pin" | "--open-with" | "--scan" => {
                cli.mode = match a.as_str() {
                    "--pin" => Mode::Pin,
                    "--scan" => Mode::Scan,
                    _ => Mode::OpenWith,
                };
                cli.file = Some(
                    it.next()
                        .ok_or_else(|| CliError::Unknown(a.clone()))?
                        .into(),
                );
            }
            "--fullscreen" | "--screen" => cli.fullscreen = true,
            "--stdout" => cli.output = Some(OutputTarget::Stdout),
            "-o" | "--output" => {
                let target = it.next().ok_or_else(|| CliError::Unknown(a.clone()))?;
                cli.output = Some(if target == "-" {
                    OutputTarget::Stdout
                } else {
                    OutputTarget::File(target.into())
                });
            }
            "--delay" => {
                // O número é opcional.
                let n = match it.peek().and_then(|v| v.parse::<u32>().ok()) {
                    Some(n) => {
                        it.next();
                        Some(n)
                    }
                    None => None,
                };
                cli.delay = Some(n);
            }
            "-h" | "--help" => return Err(CliError::Help),
            "-V" | "--version" => return Err(CliError::Version),
            other => {
                if let Some(v) = other.strip_prefix("--delay=") {
                    let n: u32 = v.parse().map_err(|_| CliError::BadDelay(v.to_string()))?;
                    cli.delay = Some(Some(n));
                } else if let Some(v) = other.strip_prefix("--output=") {
                    cli.output = Some(if v == "-" {
                        OutputTarget::Stdout
                    } else {
                        OutputTarget::File(v.into())
                    });
                } else {
                    return Err(CliError::Unknown(other.to_string()));
                }
            }
        }
    }
    Ok(cli)
}

/// Segundos a esperar antes de capturar (limitados a 60), ou `None` para capturar na hora.
///
/// - `--delay N`: N segundos (`--delay 0` captura na hora, mesmo com atraso configurado).
/// - `--delay` sem número: o atraso configurado, ou 3 s se ele for 0.
/// - sem a opção: o atraso configurado (0 = na hora).
pub fn resolve_delay(cli: &Cli, configured: u8) -> Option<u32> {
    let secs = match cli.delay {
        Some(Some(n)) => n,
        Some(None) if configured == 0 => DEFAULT_FLAG_DELAY,
        Some(None) | None => configured as u32,
    };
    (secs > 0).then_some(secs.min(60))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Cli, CliError> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn default_is_region_capture() {
        let c = p(&[]).unwrap();
        assert_eq!(
            c,
            Cli {
                mode: Mode::Capture,
                file: None,
                fullscreen: false,
                delay: None,
                output: None,
            }
        );
    }

    #[test]
    fn output_targets() {
        assert_eq!(
            p(&["-o", "/tmp/a.png"]).unwrap().output,
            Some(OutputTarget::File("/tmp/a.png".into()))
        );
        assert_eq!(
            p(&["--output=/tmp/b.jpg"]).unwrap().output,
            Some(OutputTarget::File("/tmp/b.jpg".into()))
        );
        assert_eq!(
            p(&["--output", "-"]).unwrap().output,
            Some(OutputTarget::Stdout)
        );
        assert_eq!(p(&["--stdout"]).unwrap().output, Some(OutputTarget::Stdout));
        assert!(matches!(p(&["--output"]), Err(CliError::Unknown(_))));
    }

    #[test]
    fn modes() {
        assert_eq!(p(&["--settings"]).unwrap().mode, Mode::Settings);
        assert_eq!(p(&["--post"]).unwrap().mode, Mode::Post);
        assert!(p(&["--fullscreen"]).unwrap().fullscreen);
        assert!(p(&["--screen"]).unwrap().fullscreen);
    }

    #[test]
    fn child_modes_take_a_file() {
        let c = p(&["--pin", "/tmp/a.png"]).unwrap();
        assert_eq!((c.mode, c.file), (Mode::Pin, Some("/tmp/a.png".into())));
        let c = p(&["--open-with", "b.png"]).unwrap();
        assert_eq!(c.mode, Mode::OpenWith);
        let c = p(&["--scan", "c.png", "-o", "d.png"]).unwrap();
        assert_eq!((c.mode, c.file), (Mode::Scan, Some("c.png".into())));
        assert_eq!(c.output, Some(OutputTarget::File("d.png".into())));
        assert!(p(&["--pin"]).is_err(), "sem arquivo é erro de uso");
    }

    #[test]
    fn delay_forms() {
        assert_eq!(p(&["--delay", "5"]).unwrap().delay, Some(Some(5)));
        assert_eq!(p(&["--delay=7"]).unwrap().delay, Some(Some(7)));
        assert_eq!(p(&["--delay"]).unwrap().delay, Some(None), "sem número");
        assert_eq!(
            p(&["--delay", "0"]).unwrap().delay,
            Some(Some(0)),
            "zero explícito"
        );
        // --delay seguido de outra opção não engole a opção.
        let c = p(&["--delay", "--fullscreen"]).unwrap();
        assert_eq!((c.delay, c.fullscreen), (Some(None), true));
        let c = p(&["--fullscreen", "--delay", "4"]).unwrap();
        assert_eq!((c.delay, c.fullscreen), (Some(Some(4)), true));
    }

    #[test]
    fn errors_carry_the_usage() {
        let e = p(&["--banana"]).unwrap_err();
        assert_eq!(e, CliError::Unknown("--banana".into()));
        assert!(e.render().contains("opção desconhecida: --banana"));
        assert!(e.render().contains("Uso: recorte"));
        let e = p(&["--delay=abc"]).unwrap_err();
        assert!(e.render().contains("atraso inválido: abc"));
        assert_eq!(p(&["--help"]).unwrap_err(), CliError::Help);
    }

    #[test]
    fn help_is_translated() {
        crate::i18n::set(crate::i18n::Language::EnUs);
        let h = usage();
        assert!(h.starts_with("Usage: recorte [options]"), "{h}");
        assert!(h.contains("--delay [SECONDS]"));
        assert!(h.contains("shows this help"));
        let e = CliError::Unknown("--x".into()).render();
        assert!(e.contains("unknown option: --x"), "{e}");
        crate::i18n::set(crate::i18n::Language::EsEs);
        assert!(usage().starts_with("Uso: recorte [opciones]"));
        crate::i18n::set(crate::i18n::Language::PtBr);
        assert!(usage().contains("mostra esta ajuda"));
    }

    #[test]
    fn version_flag_reports_the_crate_version() {
        for flag in ["--version", "-V"] {
            let e = p(&[flag]).unwrap_err();
            assert_eq!(e.render(), format!("recorte {}", env!("CARGO_PKG_VERSION")));
            assert!(e.is_info(), "versão não é falha");
        }
        assert!(CliError::Help.is_info());
        assert!(!CliError::Unknown("--x".into()).is_info());
    }

    fn cli(d: Option<Option<u32>>) -> Cli {
        Cli {
            mode: Mode::Capture,
            file: None,
            fullscreen: false,
            delay: d,
            output: None,
        }
    }

    #[test]
    fn no_flag_follows_the_setting_and_zero_means_now() {
        assert_eq!(
            resolve_delay(&cli(None), 0),
            None,
            "padrão: captura na hora"
        );
        assert_eq!(
            resolve_delay(&cli(None), 5),
            Some(5),
            "a configuração vale para o Print normal"
        );
    }

    #[test]
    fn explicit_flag_overrides_the_setting() {
        assert_eq!(resolve_delay(&cli(Some(Some(8))), 0), Some(8));
        assert_eq!(resolve_delay(&cli(Some(Some(8))), 5), Some(8));
        assert_eq!(
            resolve_delay(&cli(Some(Some(0))), 5),
            None,
            "--delay 0 captura na hora"
        );
        assert_eq!(resolve_delay(&cli(Some(Some(9999))), 0), Some(60));
    }

    #[test]
    fn bare_flag_uses_setting_or_three_seconds() {
        assert_eq!(resolve_delay(&cli(Some(None)), 0), Some(3));
        assert_eq!(resolve_delay(&cli(Some(None)), 6), Some(6));
    }
}
