# Contribuindo · Contributing

Obrigado pelo interesse! · Thanks for your interest!

[Português](#português) · [English](#english)

---

## Português

O Recorte é um projeto pessoal e pequeno; contribuições são bem-vindas, e o ritmo de resposta é o de
um mantenedor só.

### O que ajuda mais agora

- **Testes em outros ambientes:** Linux Mint, Ubuntu, sessões X11 e outros desktops. Diga a
  distribuição, a sessão (Wayland ou X11), o ambiente gráfico e o que aconteceu. Use o modelo de
  issue "Relato de bug".
- **Bugs de layout** nas telas traduzidas (inglês e espanhol) e em escalas de tela diferentes.
- Correções pequenas e focadas.

### Antes de abrir um pull request

1. Abra uma issue para mudanças maiores, para combinarmos antes de você gastar tempo.
2. Rode, na raiz do projeto:
   ```bash
   cargo fmt
   cargo clippy --all-targets --locked -- -D warnings
   cargo test --locked
   ```
   O CI roda os mesmos comandos.
3. Um assunto por pull request, com uma descrição curta do que mudou e por quê.

### Convenções

- **Código e comentários:** português do Brasil. Nomes de tipos, funções e variáveis seguem o
  estilo já usado no código.
- **Textos da interface:** a chave é o texto em português. Adicione cada texto novo em
  `src/i18n/catalog.rs` com as três traduções (português, inglês, espanhol) e use `t("texto")`,
  `tf("texto {nome}", &[("nome", valor)])` ou, em constantes, `n("texto")` (quem exibe chama `t`).
  O `cargo test` falha se faltar tradução ou se sobrar texto sem uso.
- **Cabeçalho dos arquivos `.rs`:** `// SPDX-License-Identifier: GPL-3.0-or-later` e a linha de
  copyright do autor.
- **Licença:** ao contribuir você concorda que o código entra sob a GPL-3.0-or-later, a mesma do
  projeto.
- **Dependências novas:** só quando necessário. O projeto evita bibliotecas de desenvolvimento do
  sistema (o executável precisa rodar sem elas) e mantém o `.deb` pequeno.
- **Interface:** não abra janelas de teste sem necessidade; `RECORTE_DEMO=1` mostra o editor sobre
  uma imagem sintética.

---

## English

Recorte is a small personal project; contributions are welcome, and replies come at the pace of a
single maintainer.

### What helps most right now

- **Testing on other environments:** Linux Mint, Ubuntu, X11 sessions and other desktops. Tell us
  the distribution, the session (Wayland or X11), the desktop environment and what happened. Use the
  "Bug report" issue template.
- **Layout bugs** in the translated screens (English and Spanish) and at different display scales.
- Small, focused fixes.

### Before opening a pull request

1. Open an issue for bigger changes so we can agree before you spend time on them.
2. Run, from the project root:
   ```bash
   cargo fmt
   cargo clippy --all-targets --locked -- -D warnings
   cargo test --locked
   ```
   CI runs the same commands.
3. One topic per pull request, with a short description of what changed and why.

### Conventions

- **Code and comments:** Brazilian Portuguese. Type, function and variable names follow the style
  already used in the code.
- **Interface texts:** the key is the Portuguese text. Add each new text to `src/i18n/catalog.rs`
  with all three translations (Portuguese, English, Spanish) and use `t("text")`,
  `tf("text {name}", &[("name", value)])` or, in constants, `n("text")` (whoever displays it calls
  `t`). `cargo test` fails if a translation is missing or a text is left unused.
- **Header of `.rs` files:** `// SPDX-License-Identifier: GPL-3.0-or-later` and the author's
  copyright line.
- **License:** by contributing you agree that your code is released under GPL-3.0-or-later, the same
  as the project.
- **New dependencies:** only when needed. The project avoids system development libraries (the
  executable must run without them) and keeps the `.deb` small.
- **UI:** don't open test windows needlessly; `RECORTE_DEMO=1` shows the editor over a synthetic image.
