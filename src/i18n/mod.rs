// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Idiomas da interface: português (Brasil), inglês (EUA) e espanhol (Espanha).
//!
//! A chave de cada texto é o próprio texto em português, então o código continua legível.
//! `t("texto")` devolve a tradução no idioma atual; `tf` troca marcadores `{nome}`;
//! `n("texto")` só marca um texto em contexto estático (constantes) para o teste de
//! cobertura, e quem exibe o texto chama `t` nele.

mod catalog;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;
#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, Ordering};

/// Idioma escolhido nas configurações.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Language {
    /// Segue o idioma do sistema.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en-US")]
    EnUs,
    #[serde(rename = "es-ES")]
    EsEs,
}

/// Idioma efetivo (nunca `Auto`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    Pt,
    En,
    Es,
}

impl Language {
    /// Nome do idioma na própria língua (não é traduzido).
    pub fn native_name(self) -> &'static str {
        match self {
            Language::Auto => "Auto",
            Language::PtBr => "Português (Brasil)",
            Language::EnUs => "English (US)",
            Language::EsEs => "Español (España)",
        }
    }

    pub const CHOICES: [Language; 4] = [
        Language::Auto,
        Language::PtBr,
        Language::EnUs,
        Language::EsEs,
    ];

    fn resolve(self) -> Lang {
        match self {
            Language::PtBr => Lang::Pt,
            Language::EnUs => Lang::En,
            Language::EsEs => Lang::Es,
            Language::Auto => from_locale(&system_locale()),
        }
    }
}

/// Primeiro valor útil entre as variáveis de ambiente de idioma.
fn system_locale() -> String {
    for var in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let first = v.split(':').next().unwrap_or("").trim().to_string();
            if !first.is_empty() && first != "C" && first != "POSIX" {
                return first;
            }
        }
    }
    String::new()
}

/// `pt_BR.UTF-8` → português, `es_MX` → espanhol; o resto cai em inglês.
fn from_locale(loc: &str) -> Lang {
    let l = loc.to_ascii_lowercase();
    if l.starts_with("pt") {
        Lang::Pt
    } else if l.starts_with("es") {
        Lang::Es
    } else {
        Lang::En
    }
}

#[cfg(not(test))]
const UNSET: u8 = 255;
#[cfg(not(test))]
static CURRENT: AtomicU8 = AtomicU8::new(UNSET);

fn to_u8(l: Lang) -> u8 {
    match l {
        Lang::Pt => 0,
        Lang::En => 1,
        Lang::Es => 2,
    }
}

// Nos testes o idioma é por thread (os testes rodam em paralelo) e começa em português.
#[cfg(test)]
thread_local! {
    static TEST_LANG: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Define o idioma da interface (chamar ao ler a configuração e ao mudá-la).
pub fn set(lang: Language) {
    #[cfg(test)]
    TEST_LANG.with(|c| c.set(to_u8(lang.resolve())));
    #[cfg(not(test))]
    CURRENT.store(to_u8(lang.resolve()), Ordering::Relaxed);
}

#[cfg(test)]
fn current() -> Lang {
    match TEST_LANG.with(|c| c.get()) {
        1 => Lang::En,
        2 => Lang::Es,
        _ => Lang::Pt,
    }
}

#[cfg(not(test))]
fn current() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        0 => Lang::Pt,
        1 => Lang::En,
        2 => Lang::Es,
        _ => {
            let l = Language::Auto.resolve();
            CURRENT.store(to_u8(l), Ordering::Relaxed);
            l
        }
    }
}

fn table() -> &'static HashMap<&'static str, (&'static str, &'static str)> {
    static T: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    T.get_or_init(|| {
        catalog::CATALOG
            .iter()
            .map(|(pt, en, es)| (*pt, (*en, *es)))
            .collect()
    })
}

/// Traduz um texto (a chave é o texto em português). Sem tradução, devolve a própria chave.
pub fn t(key: &'static str) -> &'static str {
    match current() {
        Lang::Pt => key,
        Lang::En => table().get(key).map_or(key, |v| v.0),
        Lang::Es => table().get(key).map_or(key, |v| v.1),
    }
}

/// Como `t`, trocando cada `{nome}` pelo valor dado.
pub fn tf(key: &'static str, args: &[(&str, &str)]) -> String {
    let mut s = t(key).to_string();
    for (name, value) in args {
        s = s.replace(&format!("{{{name}}}"), value);
    }
    s
}

/// Marca um texto estático (`const`/`static`) para tradução; quem o exibe chama `t`.
pub const fn n(key: &'static str) -> &'static str {
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_do_sistema() {
        assert_eq!(from_locale("pt_BR.UTF-8"), Lang::Pt);
        assert_eq!(from_locale("es_MX.UTF-8"), Lang::Es);
        assert_eq!(from_locale("en_GB"), Lang::En);
        assert_eq!(from_locale("de_DE"), Lang::En);
        assert_eq!(from_locale(""), Lang::En);
    }

    #[test]
    fn traduz_e_troca_marcadores() {
        set(Language::EnUs);
        assert_eq!(t("Cancelar"), "Cancel");
        assert_eq!(
            tf("Capturando em {secs} s", &[("secs", "3")]),
            "Capturing in 3 s"
        );
        set(Language::EsEs);
        assert_eq!(t("Cancelar"), "Cancelar");
        assert_eq!(t("Desfazer"), "Deshacer");
        set(Language::PtBr);
        assert_eq!(t("Desfazer"), "Desfazer");
        // sem tradução: devolve a chave
        assert_eq!(t("texto que não existe"), "texto que não existe");
    }

    #[test]
    fn serializa_como_codigo_de_idioma() {
        #[derive(Serialize, Deserialize)]
        struct W {
            l: Language,
        }
        let s = toml::to_string(&W { l: Language::EnUs }).unwrap();
        assert_eq!(s.trim(), "l = \"en-US\"");
        let w: W = toml::from_str("l = \"es-ES\"").unwrap();
        assert_eq!(w.l, Language::EsEs);
    }

    #[test]
    fn catalogo_sem_vazios_nem_marcadores_perdidos() {
        for (pt, en, es) in catalog::CATALOG {
            assert!(!en.is_empty() && !es.is_empty(), "vazio: {pt}");
            let marks = |s: &str| {
                let mut v: Vec<String> = s
                    .split('{')
                    .skip(1)
                    .filter_map(|r| r.split('}').next())
                    .map(String::from)
                    .collect();
                v.sort();
                v
            };
            assert_eq!(marks(pt), marks(en), "marcadores diferentes (en): {pt}");
            assert_eq!(marks(pt), marks(es), "marcadores diferentes (es): {pt}");
        }
    }

    /// Textos passados a `t("…")`, `tf("…")` e `n("…")` no código-fonte.
    fn used_keys() -> Vec<(String, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    if p.file_name().is_some_and(|n| n == "i18n") {
                        continue;
                    }
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let mut found = Vec::new();
        for f in files {
            let src = std::fs::read_to_string(&f).unwrap();
            let b = src.as_bytes();
            for pat in ["t(", "tf(", "n("] {
                let mut from = 0;
                while let Some(i) = src[from..].find(pat) {
                    let start = from + i;
                    from = start + pat.len();
                    let prev = if start == 0 { b' ' } else { b[start - 1] };
                    if prev.is_ascii_alphanumeric() || prev == b'_' {
                        continue;
                    }
                    // aceita quebra de linha/espaços entre "(" e o texto
                    let rest = src[from..].trim_start();
                    let Some(rest) = rest.strip_prefix('"') else {
                        continue;
                    };
                    let rb = rest.as_bytes();
                    let mut end = 0;
                    while end < rb.len() && !(rb[end] == b'"' && (end == 0 || rb[end - 1] != b'\\'))
                    {
                        end += 1;
                    }
                    found.push((rest[..end].to_string(), f.display().to_string()));
                }
            }
        }
        found
    }

    #[test]
    fn todo_texto_usado_tem_traducao() {
        let known: std::collections::HashSet<&str> = catalog::CATALOG.iter().map(|c| c.0).collect();
        let missing: Vec<_> = used_keys()
            .into_iter()
            .filter(|(k, _)| !known.contains(k.as_str()))
            .collect();
        assert!(missing.is_empty(), "sem tradução: {missing:#?}");
    }

    #[test]
    fn todo_texto_do_catalogo_e_usado() {
        let used: std::collections::HashSet<String> =
            used_keys().into_iter().map(|(k, _)| k).collect();
        let unused: Vec<_> = catalog::CATALOG
            .iter()
            .filter(|c| !used.contains(c.0))
            .map(|c| c.0)
            .collect();
        assert!(unused.is_empty(), "no catálogo mas sem uso: {unused:#?}");
    }
}
