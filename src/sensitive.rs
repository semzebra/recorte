// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Valdecir Junior

//! Procura dados sensíveis no texto lido da captura. Só recebe palavras e posições (ver `ocr`):
//! nada aqui lê imagem, grava arquivo ou usa a rede.
//!
//! A leitura de texto erra; por isso o resultado é sempre "encontrei isto", nunca "está seguro".

use crate::i18n::n;

/// Palavra lida da imagem. `rect` é [esquerda, topo, direita, base], em pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub rect: [u32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Password,
    Token,
    Email,
    Cnpj,
    Card,
    Cpf,
    PixKey,
    Phone,
    Ip,
    Plate,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Password => n("senha"),
            Kind::Token => n("token ou chave"),
            Kind::Email => n("e-mail"),
            Kind::Cnpj => "CNPJ",
            Kind::Card => n("cartão"),
            Kind::Cpf => "CPF",
            Kind::PixKey => n("chave Pix"),
            Kind::Phone => n("telefone"),
            Kind::Ip => n("endereço IP"),
            Kind::Plate => n("placa de veículo"),
        }
    }
}

/// Um achado e a área a cobrir. Não guarda o valor, para ele não ir parar num log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finding {
    pub kind: Kind,
    pub rect: [u32; 4],
}

/// Intervalo [início, fim) em caracteres da linha.
type Span = (usize, usize);

/// Procura em cada linha. As palavras de uma linha vêm na ordem de leitura.
pub fn find(lines: &[Vec<Word>]) -> Vec<Finding> {
    lines.iter().flat_map(|l| find_in_line(l)).collect()
}

fn find_in_line(words: &[Word]) -> Vec<Finding> {
    let mut chars: Vec<char> = vec![];
    let mut spans: Vec<Span> = vec![];
    for w in words {
        if !chars.is_empty() {
            chars.push(' ');
        }
        let start = chars.len();
        chars.extend(w.text.chars());
        spans.push((start, chars.len()));
    }
    spans_in(&chars)
        .into_iter()
        .filter_map(|(kind, (s, e))| {
            // Cobre as palavras inteiras: dividir uma palavra por estimativa poderia deixar
            // um pedaço do dado à mostra.
            words
                .iter()
                .zip(&spans)
                .filter(|(_, (ws, we))| *ws < e && *we > s)
                .map(|(w, _)| w.rect)
                .reduce(|a, b| {
                    [
                        a[0].min(b[0]),
                        a[1].min(b[1]),
                        a[2].max(b[2]),
                        a[3].max(b[3]),
                    ]
                })
                .map(|rect| Finding { kind, rect })
        })
        .collect()
}

/// Achados na linha, sem sobreposição. A ordem dos testes é a prioridade.
fn spans_in(c: &[char]) -> Vec<(Kind, Span)> {
    type Finder = fn(&[char], usize) -> Option<usize>;
    const FINDERS: [(Kind, Finder); 9] = [
        (Kind::Token, token),
        (Kind::Email, email),
        (Kind::Cnpj, cnpj),
        (Kind::Card, card),
        (Kind::Cpf, cpf),
        (Kind::PixKey, pix_uuid),
        (Kind::Phone, phone),
        (Kind::Ip, ip),
        (Kind::Plate, plate),
    ];
    let mut out: Vec<(Kind, Span)> = passwords(c)
        .into_iter()
        .map(|s| (Kind::Password, s))
        .collect();
    for (kind, finder) in FINDERS {
        let mut i = 0;
        while i < c.len() {
            match finder(c, i) {
                Some(end) if end > i => {
                    if out.iter().all(|(_, (s, e))| end <= *s || i >= *e) {
                        out.push((kind, (i, end)));
                    }
                    i = end;
                }
                _ => i += 1,
            }
        }
    }
    out.sort_by_key(|(_, s)| *s);
    out
}

/// `i` é começo de palavra (o anterior não é letra nem número)?
fn starts(c: &[char], i: usize) -> bool {
    i == 0 || !c[i - 1].is_alphanumeric()
}

/// Nada alfanumérico logo depois de `end`.
fn ends(c: &[char], end: usize) -> bool {
    c.get(end).is_none_or(|x| !x.is_alphanumeric())
}

/// Grupos de caracteres com até 2 separadores entre eles (a leitura às vezes põe um espaço a
/// mais). Devolve (fim, valores sem separador, separadores de cada intervalo).
fn groups(
    c: &[char],
    start: usize,
    sizes: &[usize],
    valid: fn(char) -> bool,
) -> Option<(usize, Vec<char>, Vec<String>)> {
    if !starts(c, start) {
        return None;
    }
    let (mut i, mut vals, mut seps) = (start, vec![], vec![]);
    for (g, size) in sizes.iter().enumerate() {
        if g > 0 {
            let from = i;
            while i < c.len() && i - from < 2 && matches!(c[i], '.' | '-' | '/' | ' ' | '–') {
                i += 1;
            }
            seps.push(c[from..i].iter().filter(|x| **x != ' ').collect());
        }
        let part = c.get(i..i + size)?;
        if !part.iter().all(|x| valid(*x)) {
            return None;
        }
        vals.extend_from_slice(part);
        i += size;
    }
    ends(c, i).then_some((i, vals, seps))
}

fn digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// Valor usado no cálculo: o CNPJ alfanumérico usa o código ASCII menos 48.
fn value(c: char) -> u32 {
    (c as u32).saturating_sub(48)
}

/// Dígito verificador (módulo 11) com pesos de 2 até `max`, da direita para a esquerda.
fn check_digit(v: &[char], max: u32) -> u32 {
    let mut weight = 2;
    let mut sum = 0;
    for c in v.iter().rev() {
        sum += value(*c) * weight;
        weight = if weight == max { 2 } else { weight + 1 };
    }
    match sum % 11 {
        0 | 1 => 0,
        r => 11 - r,
    }
}

fn checks(v: &[char], max: u32) -> bool {
    let n = v.len() - 2;
    v.iter().any(|x| *x != v[0])
        && check_digit(&v[..n], max) == value(v[n])
        && check_digit(&v[..n + 1], max) == value(v[n + 1])
}

/// Com a pontuação completa vale mesmo se o dígito não confere: a leitura pode ter trocado um
/// número, e deixar o dado à mostra é pior que cobrir a mais.
fn cpf(c: &[char], i: usize) -> Option<usize> {
    let (end, v, seps) = groups(c, i, &[3, 3, 3, 2], digit)?;
    (seps == [".", ".", "-"] || checks(&v, 11)).then_some(end)
}

fn cnpj(c: &[char], i: usize) -> Option<usize> {
    let alnum = |x: char| x.is_ascii_digit() || x.is_ascii_uppercase();
    let (end, v, seps) = groups(c, i, &[2, 3, 3, 4, 2], alnum)?;
    if !v[12..].iter().all(|x| digit(*x)) {
        return None;
    }
    let formatted = seps == [".", ".", "/", "-"];
    let all_digits = v.iter().all(|x| digit(*x));
    (formatted || (all_digits && checks(&v, 9))).then_some(end)
}

fn luhn(v: &[char]) -> bool {
    let sum: u32 = v
        .iter()
        .rev()
        .enumerate()
        .map(|(i, c)| match (i % 2, value(*c)) {
            (0, d) => d,
            (_, d) if d > 4 => d * 2 - 9,
            (_, d) => d * 2,
        })
        .sum();
    sum % 10 == 0 && v.iter().any(|x| *x != '0')
}

fn card(c: &[char], i: usize) -> Option<usize> {
    // 3, 4, 5, 6 e 2: Amex, Visa, Mastercard, Elo/Discover e a faixa nova da Mastercard.
    if !c.get(i).is_some_and(|x| ('2'..='6').contains(x)) {
        return None;
    }
    [&[4, 4, 4, 4][..], &[4, 6, 5][..]]
        .iter()
        .find_map(|sizes| groups(c, i, sizes, digit).filter(|(_, v, _)| luhn(v)))
        .map(|(end, ..)| end)
}

fn phone(c: &[char], i: usize) -> Option<usize> {
    if !starts(c, i) {
        return None;
    }
    let skip_spaces = |mut k: usize| {
        while c.get(k) == Some(&' ') {
            k += 1;
        }
        k
    };
    let mut k = i;
    let mut marked = false; // tem algo que o distingue de um número qualquer
    if c[i..].starts_with(&['+', '5', '5']) {
        k = skip_spaces(i + 3);
        marked = true;
    }
    let paren = c.get(k) == Some(&'(');
    if paren {
        k += 1;
        marked = true;
    }
    let ddd = c.get(k..k + 2)?;
    if !ddd.iter().all(|x| ('1'..='9').contains(x)) {
        return None;
    }
    k += 2;
    if paren {
        if c.get(k) != Some(&')') {
            return None;
        }
        k += 1;
    }
    k = skip_spaces(k);
    for first in [5, 4] {
        let Some(head) = c.get(k..k + first) else {
            continue;
        };
        let prefix_ok = if first == 5 {
            head[0] == '9'
        } else {
            ('2'..='5').contains(&head[0])
        };
        if !prefix_ok || !head.iter().all(|x| digit(*x)) {
            continue;
        }
        let mut j = k + first;
        let sep = matches!(c.get(j), Some('-' | ' ' | '–'));
        let hyphen = matches!(c.get(j), Some('-' | '–'));
        if sep {
            j += 1;
        }
        if (marked || hyphen)
            && c.get(j..j + 4).is_some_and(|t| t.iter().all(|x| digit(*x)))
            && ends(c, j + 4)
        {
            return Some(j + 4);
        }
    }
    None
}

fn email(c: &[char], i: usize) -> Option<usize> {
    let local = |x: char| x.is_alphanumeric() || matches!(x, '.' | '_' | '%' | '+' | '-');
    if !c[i].is_alphanumeric() || (i > 0 && local(c[i - 1])) {
        return None;
    }
    let at = i + c[i..].iter().position(|x| !local(*x))?;
    // A leitura às vezes põe um espaço em volta do @ ou o troca por um símbolo parecido.
    let at = at + usize::from(c[at] == ' ');
    if !matches!(c.get(at), Some('@' | '©' | '®')) {
        return None;
    }
    let at = at + usize::from(c.get(at + 1) == Some(&' '));
    let dom = |x: &char| x.is_alphanumeric() || matches!(x, '.' | '-');
    let mut end = at + 1 + c[at + 1..].iter().take_while(|x| dom(x)).count();
    while end > at + 1 && !c[end - 1].is_alphanumeric() {
        end -= 1; // ponto final da frase
    }
    let dot = c[at + 1..end].iter().rposition(|x| *x == '.')?;
    let tld = &c[at + 1 + dot + 1..end];
    (dot > 0 && tld.len() >= 2 && tld.iter().all(|x| x.is_alphabetic())).then_some(end)
}

fn ip(c: &[char], i: usize) -> Option<usize> {
    if !starts(c, i) || (i > 0 && c[i - 1] == '.') {
        return None;
    }
    let len = c[i..]
        .iter()
        .take_while(|x| digit(**x) || **x == '.')
        .count();
    let raw: String = c[i..i + len].iter().collect();
    let s = raw.trim_end_matches('.');
    let addr: std::net::Ipv4Addr = s.parse().ok()?;
    let end = i + s.len();
    (ends(c, end) && !addr.is_loopback() && !addr.is_unspecified() && !addr.is_broadcast())
        .then_some(end)
}

fn token_char(x: char) -> bool {
    x.is_ascii_alphanumeric() || matches!(x, '_' | '-' | '.' | '+' | '/' | '=')
}

/// Letras que a leitura confunde viram uma só, para comparar prefixos ("gipat-" é "glpat-").
fn fold(s: &str) -> String {
    s.chars()
        .map(|x| match x {
            'l' | 'I' | '1' | '|' => 'i',
            '0' => 'O',
            x => x,
        })
        .collect()
}

/// Pedaço de token depois de um espaço posto pela leitura: mistura letras com números, ou tem
/// maiúscula no meio. Uma palavra comum não passa.
fn token_piece(s: &[char]) -> bool {
    let has = |f: fn(&char) -> bool| s.iter().any(f);
    let inner_upper = s.iter().skip(1).any(char::is_ascii_uppercase);
    let letters = has(char::is_ascii_alphabetic);
    letters && (has(char::is_ascii_digit) || (inner_upper && has(char::is_ascii_lowercase)))
}

fn token(c: &[char], i: usize) -> Option<usize> {
    const PREFIXES: [&str; 14] = [
        "sk-",
        "sk_live_",
        "rk_live_",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "xoxb-",
        "xoxp-",
        "AKIA",
        "AIza",
        "eyJ",
        "npm_",
    ];
    if !token_char(c[i]) || (i > 0 && token_char(c[i - 1]) && c[i - 1] != '=') {
        return None;
    }
    let chunk = |from: usize| c[from..].iter().take_while(|x| token_char(**x)).count();
    let mut len = chunk(i);
    let s: String = c[i..i + len].iter().collect();
    // "chave=valor": o valor é avaliado sozinho, na volta seguinte.
    if s.trim_end_matches('=').contains('=') {
        return None;
    }
    let folded = fold(&s);
    let known = PREFIXES.iter().any(|p| folded.starts_with(&fold(p)));
    if known {
        // Uma letra lida como ")" ou "|" não pode cortar o token ao meio.
        len = c[i..]
            .iter()
            .take_while(|x| !matches!(x, ' ' | '"' | '\'' | '`' | ',' | ';'))
            .count();
    }
    // Sem prefixo conhecido: longo e misturado. Caminhos, domínios e palavras-com-hífen ficam fora.
    let count = |f: fn(&char) -> bool| s.chars().filter(f).count();
    let (up, low, num) = (
        count(char::is_ascii_uppercase),
        count(char::is_ascii_lowercase),
        count(char::is_ascii_digit),
    );
    let random =
        len >= 24 && up >= 3 && low >= 3 && num >= 3 && count(|x| matches!(x, '/' | '.')) <= 1;
    // Hash (commit, sha256), com as trocas comuns da leitura: não é segredo.
    let hash = s
        .chars()
        .all(|x| x.is_ascii_hexdigit() || matches!(x, 'S' | 'O' | 'o' | 'l' | 'I'));
    if !known && (!random || hash) {
        return None;
    }
    let mut end = i + len;
    while c.get(end) == Some(&' ') {
        let n = chunk(end + 1);
        if !token_piece(&c[end + 1..end + 1 + n]) {
            break;
        }
        end += 1 + n;
    }
    (random || end - i >= 16).then_some(end)
}

/// Chave Pix aleatória. O formato é o de um UUID qualquer, então exige "pix" na linha.
fn pix_uuid(c: &[char], i: usize) -> Option<usize> {
    if !starts(c, i) || !line_has(c, "pix") {
        return None;
    }
    let s = c.get(i..i + 36)?;
    let ok = s.iter().enumerate().all(|(k, x)| {
        if matches!(k, 8 | 13 | 18 | 23) {
            *x == '-'
        } else {
            x.is_ascii_hexdigit()
        }
    });
    (ok && ends(c, i + 36)).then_some(i + 36)
}

/// Placa Mercosul (ABC1D23). A antiga (ABC-1234) parece código de tarefa: exige "placa" na linha.
fn plate(c: &[char], i: usize) -> Option<usize> {
    if !starts(c, i) || !c.get(i..i + 3)?.iter().all(char::is_ascii_uppercase) {
        return None;
    }
    let shape = |s: &[char], upper: usize| {
        s.iter().enumerate().all(|(k, x)| {
            if k == upper {
                x.is_ascii_uppercase()
            } else {
                digit(*x)
            }
        })
    };
    let k = i + 3;
    if c.get(k..k + 4).is_some_and(|s| shape(s, 1)) && ends(c, k + 4) {
        return Some(k + 4);
    }
    let k = k + usize::from(matches!(c.get(k), Some('-' | ' ')));
    (line_has(c, "placa") && c.get(k..k + 4).is_some_and(|s| shape(s, 9)) && ends(c, k + 4))
        .then_some(k + 4)
}

fn line_has(c: &[char], word: &str) -> bool {
    let s: String = c.iter().collect();
    s.to_lowercase().contains(word)
}

/// O valor depois de "senha:", "password=" e afins. Só o valor: o rótulo fica visível.
fn passwords(c: &[char]) -> Vec<Span> {
    // (rótulo, aceita qualquer valor). Em código, "token: string" é um tipo, não um segredo.
    const LABELS: [(&str, bool); 9] = [
        ("senha", true),
        ("contraseña", true),
        ("password", false),
        ("passwd", false),
        ("pwd", false),
        ("api_key", false),
        ("apikey", false),
        ("secret", false),
        ("token", false),
    ];
    let lower: Vec<char> = c
        .iter()
        .map(|x| x.to_lowercase().next().unwrap_or(*x))
        .collect();
    let skip = |mut k: usize| {
        while matches!(c.get(k), Some(' ' | '"' | '\'' | '`')) {
            k += 1;
        }
        k
    };
    let mut out: Vec<Span> = vec![];
    for (label, any) in LABELS {
        let label: Vec<char> = label.chars().collect();
        for i in 0..c.len() {
            if !lower[i..].starts_with(&label) {
                continue;
            }
            let k = skip(i + label.len());
            if !matches!(c.get(k), Some(':' | '=')) {
                continue;
            }
            let start = skip(k + 1);
            let end = start
                + c[start.min(c.len())..]
                    .iter()
                    .take_while(|x| !matches!(x, ' ' | '"' | '\'' | '`'))
                    .count();
            let v = &c[start.min(c.len())..end.min(c.len())];
            let masked = v.iter().all(|x| matches!(x, '*' | '•' | '.' | '●'));
            let plain = v
                .iter()
                .all(|x| x.is_alphabetic() || matches!(x, ',' | ';'));
            if v.len() >= 4 && !masked && (any || !plain) && !out.contains(&(start, end)) {
                out.push((start, end));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(s: &str) -> Vec<Kind> {
        let c: Vec<char> = s.chars().collect();
        spans_in(&c).into_iter().map(|(k, _)| k).collect()
    }

    fn found(s: &str) -> Vec<String> {
        let c: Vec<char> = s.chars().collect();
        spans_in(&c)
            .into_iter()
            .map(|(_, (a, b))| c[a..b].iter().collect())
            .collect()
    }

    #[test]
    fn cpf_with_and_without_punctuation() {
        assert_eq!(found("CPF: 529.982.247-25."), ["529.982.247-25"]);
        assert_eq!(kinds("52998224725"), [Kind::Cpf]);
        assert_eq!(kinds("529.982.247- 25"), [Kind::Cpf], "espaço da leitura");
        assert_eq!(kinds("529.982.241-25"), [Kind::Cpf], "um dígito mal lido");
        assert!(kinds("52998224724").is_empty(), "sem pontuação, confere");
        assert!(kinds("11111111111").is_empty());
        assert!(kinds("pedido 9952998224725").is_empty(), "número maior");
    }

    #[test]
    fn cnpj_numeric_and_alphanumeric() {
        assert_eq!(kinds("11.222.333/0001-81"), [Kind::Cnpj]);
        assert_eq!(kinds("11222333000181"), [Kind::Cnpj]);
        assert!(kinds("11222333000182").is_empty());
        assert_eq!(kinds("12.ABC.345/01DE-35"), [Kind::Cnpj]);
        let v: Vec<char> = "12ABC34501DE35".chars().collect();
        assert!(checks(&v, 9), "exemplo oficial da Receita");
    }

    #[test]
    fn cards_need_a_valid_check_digit() {
        assert_eq!(kinds("4111 1111 1111 1111"), [Kind::Card]);
        assert_eq!(kinds("5555-5555-5555-4444"), [Kind::Card]);
        assert_eq!(kinds("3782 822463 10005"), [Kind::Card]);
        assert!(kinds("4111 1111 1111 1112").is_empty());
    }

    #[test]
    fn emails() {
        assert_eq!(
            found("fale com ana.b+x@exemplo.com.br."),
            ["ana.b+x@exemplo.com.br"]
        );
        assert!(kinds("@usuario e a@b e x@1.2").is_empty());
        assert_eq!(
            found("ana @exemplo.com"),
            ["ana @exemplo.com"],
            "espaço da leitura"
        );
    }

    #[test]
    fn phones() {
        for s in [
            "(11) 98765-4321",
            "+55 11 98765-4321",
            "11 98765-4321",
            "(11) 3456-7890",
            "(11)987654321",
        ] {
            assert_eq!(found(s), [s]);
        }
        assert!(
            kinds("11987654321").is_empty(),
            "sem marca, é um número qualquer"
        );
        assert!(kinds("2024-2025 10 1234-5678").is_empty());
    }

    #[test]
    fn ips_but_not_versions_or_localhost() {
        assert_eq!(found("host 192.168.0.12:8080"), ["192.168.0.12"]);
        assert!(kinds("127.0.0.1 0.0.0.0 1.2.3 1.2.3.4.5 300.1.1.1").is_empty());
    }

    #[test]
    fn tokens() {
        assert_eq!(kinds("ghp_abcdefghijklmnop1234"), [Kind::Token]);
        assert_eq!(kinds("AKIAIOSFODNN7EXAMPLE"), [Kind::Token]);
        assert_eq!(
            kinds("gipat-JKUm6yvR76vdPAOZrip"),
            [Kind::Token],
            "l lido como i"
        );
        assert_eq!(
            found("sk-1ItA3jK4iR6)WL1IKDb até"),
            ["sk-1ItA3jK4iR6)WL1IKDb"]
        );
        let split = "ghp_I36iK6dY4W61uF GAMY6JhwvaqgDRAgk";
        assert_eq!(
            found(&format!("{split} obrigado")),
            [split],
            "partido em dois"
        );
        assert_eq!(kinds("X=aB3dE6gH9jK2mN5pQ8sT1vW4"), [Kind::Token]);
        for s in [
            "/home/ana/Projetos/Recorte2026/src/main.rs",
            "05ba4c7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b3c",
            "OSba4c7e8f9a0b1c2d3e4fSa6b7c8d9e0fla2b3C",
            "sk-curto",
            "sk-curto para Maria e João",
            "uma-palavra-bem-comprida-com-hifens",
        ] {
            assert!(kinds(s).is_empty(), "{s}");
        }
    }

    #[test]
    fn password_covers_only_the_value() {
        assert_eq!(found("Senha: abacaxi"), ["abacaxi"]);
        assert_eq!(found("DB_PASSWORD=\"x9!kk\""), ["x9!kk"]);
        assert!(kinds("senha: ******** password: string esqueci a senha").is_empty());
    }

    #[test]
    fn pix_key_and_plates_use_the_context() {
        let id = "123e4567-e89b-12d3-a456-426614174000";
        assert_eq!(kinds(&format!("Chave Pix {id}")), [Kind::PixKey]);
        assert!(kinds(id).is_empty());
        assert_eq!(kinds("BRA2E19"), [Kind::Plate]);
        assert_eq!(kinds("Placa ABC-1234"), [Kind::Plate]);
        assert!(kinds("tarefa ABC-1234").is_empty());
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        for s in [
            "Reunião em 12/03/2026 às 14:30, sala 1204",
            "Total: R$ 1.234.567,89 (12,5%)",
            "versão 0.4.0 de 2026-12-04",
            "https://github.com/semzebra/recorte/pull/26",
            "1920 × 1080   x 120 · y 340",
        ] {
            assert!(kinds(s).is_empty(), "{s}: {:?}", found(s));
        }
    }

    #[test]
    fn area_joins_the_words_of_the_value() {
        let w = |text: &str, x: u32| Word {
            text: text.into(),
            rect: [x, 10, x + 40, 30],
        };
        let line = vec![
            w("Tel", 0),
            w("(11)", 50),
            w("98765-4321", 100),
            w("ok", 150),
        ];
        let f = find(&[line]);
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].kind, f[0].rect), (Kind::Phone, [50, 10, 140, 30]));
    }
}
