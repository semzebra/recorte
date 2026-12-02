// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Argumentos da linha de comando.

/// O que o processo deve fazer.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    /// Capturar (com seleção de região, ou a tela inteira se `fullscreen`).
    Capture,
    Settings,
    /// Processo filho, sem janela: segura o clipboard e mostra a notificação.
    Post,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Cli {
    pub mode: Mode,
    /// Captura toda a área de trabalho e age direto, sem selecionar região.
    pub fullscreen: bool,
    /// `None`: sem a opção. `Some(None)`: `--delay` sem número. `Some(Some(n))`: `--delay n`.
    pub delay: Option<Option<u32>>,
}

/// Espera usada por `--delay` sem número quando o atraso das configurações é 0.
pub const DEFAULT_FLAG_DELAY: u32 = 3;

pub const USAGE: &str = "\
Uso: recorte [opções]

  (sem opções)        escolhe uma região e abre o editor
  --fullscreen        captura toda a tela e copia/salva direto, sem selecionar
  --delay [SEGUNDOS]  espera antes de capturar; sem número, usa o atraso das
                      configurações (ou 3 s se ele for 0). --delay 0 captura na hora

O atraso definido em Configurações > Geral vale para toda captura (0 = na hora).
  --settings          abre a janela de configurações
  -V, --version       mostra a versão
  -h, --help          mostra esta ajuda

As opções --fullscreen e --delay podem ser combinadas.";

/// Texto de `--version`.
pub fn version() -> String {
    format!("recorte {}", env!("CARGO_PKG_VERSION"))
}

/// Mensagens de `--help` e `--version` chegam como "erro" do `parse`, mas não são falhas.
pub fn is_info(msg: &str) -> bool {
    msg.starts_with("Uso:") || msg.starts_with("recorte ")
}

pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
    let mut cli = Cli {
        mode: Mode::Capture,
        fullscreen: false,
        delay: None,
    };
    let mut it = args.into_iter().peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--settings" => cli.mode = Mode::Settings,
            "--post" => cli.mode = Mode::Post,
            "--fullscreen" | "--screen" => cli.fullscreen = true,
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
            "-h" | "--help" => return Err(USAGE.to_string()),
            "-V" | "--version" => return Err(version()),
            other => {
                if let Some(v) = other.strip_prefix("--delay=") {
                    let n: u32 = v
                        .parse()
                        .map_err(|_| format!("atraso inválido: {v}\n\n{USAGE}"))?;
                    cli.delay = Some(Some(n));
                } else {
                    return Err(format!("opção desconhecida: {other}\n\n{USAGE}"));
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

    fn p(args: &[&str]) -> Result<Cli, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn default_is_region_capture() {
        let c = p(&[]).unwrap();
        assert_eq!(
            c,
            Cli {
                mode: Mode::Capture,
                fullscreen: false,
                delay: None
            }
        );
    }

    #[test]
    fn modes() {
        assert_eq!(p(&["--settings"]).unwrap().mode, Mode::Settings);
        assert_eq!(p(&["--post"]).unwrap().mode, Mode::Post);
        assert!(p(&["--fullscreen"]).unwrap().fullscreen);
        assert!(p(&["--screen"]).unwrap().fullscreen);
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
        assert!(p(&["--banana"]).unwrap_err().contains("opção desconhecida"));
        assert!(p(&["--delay=abc"]).unwrap_err().contains("atraso inválido"));
        assert!(p(&["--help"]).unwrap_err().starts_with("Uso:"));
    }

    #[test]
    fn version_flag_reports_the_crate_version() {
        for flag in ["--version", "-V"] {
            let msg = p(&[flag]).unwrap_err();
            assert_eq!(msg, format!("recorte {}", env!("CARGO_PKG_VERSION")));
            assert!(is_info(&msg), "versão não é falha");
        }
        assert!(is_info(USAGE));
        assert!(!is_info("opção desconhecida: --x"));
    }

    fn cli(d: Option<Option<u32>>) -> Cli {
        Cli {
            mode: Mode::Capture,
            fullscreen: false,
            delay: d,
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
