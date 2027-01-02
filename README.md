<p align="center"><img src="packaging/recorte.svg" alt="Logo do Recorte" width="96"></p>

# Recorte

[![CI](https://github.com/semzebra/recorte/actions/workflows/ci.yml/badge.svg)](https://github.com/semzebra/recorte/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/semzebra/recorte)](https://github.com/semzebra/recorte/releases/latest)
[![Licença: GPL-3.0-or-later](https://img.shields.io/badge/licen%C3%A7a-GPL--3.0--or--later-blue.svg)](LICENSE)

**Português** · [English](README.en.md)

Captura de tela leve para Linux, escrita em Rust, com editor de anotações no estilo do Flameshot:
setas, texto, marcadores numerados, marca-texto, tarja e mais. É um executável único, não
mantém nenhum processo em segundo plano e não exige bibliotecas de desenvolvimento do sistema.

> **Situação:** projeto pessoal, desenvolvido e testado no Debian 12 + GNOME + Wayland. A captura em
> X11 e a instalação no Ubuntu/Mint estão implementadas, mas **ainda não foram validadas em máquinas
> reais** (veja [Compatibilidade](#compatibilidade)). Relatos são muito bem-vindos.

![Editor do Recorte com barra de ferramentas, painel da seta, marcadores numerados e elipse tracejada](docs/img/editor.png)

_Editor sobre uma imagem de demonstração (`RECORTE_DEMO=1`)._

## Recursos

- **Captura de região** com lupa de pixels (mostra a cor em hex) e suporte a vários monitores.
- **Tela inteira** direto, sem seleção, e **atraso** configurável antes de capturar.
- **Editor:** lápis, linha, seta, retângulo, círculo, marca-texto, texto (com fundo "etiqueta"),
  marcador numerado e ocultar (tarja ou pixelar); linhas tracejadas ou pontilhadas; sombra; mover, apagar, desfazer e refazer.
- **Dados sensíveis:** sugere tarjas para e-mails, CPF, senhas, tokens e outros, lendo a captura no próprio computador (opcional, com o Tesseract).
- **Depois de capturar:** copiar e/ou salvar (PNG, JPG ou WebP), com flash e som de obturador, notificação, miniatura e botões.
- **Configurações** em janela própria, tema claro/escuro e atalhos globais no GNOME.
- **Levar a captura adiante:** **fixar na tela** (janela flutuante, `Ctrl+P`) e **abrir com…** outro programa (`Ctrl+O`).
- **Idiomas:** português (Brasil), inglês (EUA) e espanhol (Espanha), em Configurações > Geral. "Automático" segue o idioma do sistema.
- **Wayland e X11:** no Wayland a captura vem do portal do sistema; no X11 a tela é lida direto do servidor.

## Instalação

### Pacote .deb (Debian, Ubuntu, Mint)

Baixe o `.deb` na página de [Releases](https://github.com/semzebra/recorte/releases) e instale:

```bash
sudo apt install ./recorte_*_amd64.deb
```

Depois, ligue a tecla Print ao Recorte. No GNOME, use **Configurações > Atalhos** do próprio Recorte
(`recorte --settings`). Em outros ambientes (Cinnamon do Mint, XFCE, KDE), crie o atalho nas
configurações de teclado do sistema, com o comando `recorte` (ou `recorte --fullscreen`).

### A partir do código-fonte

Precisa do [Rust](https://rustup.rs) 1.95 ou mais novo.

```bash
git clone https://github.com/semzebra/recorte.git
cd recorte
./install.sh --shortcut    # compila, instala em ~/.local/bin e liga a tecla Print (GNOME)
```

Outras opções do instalador: `./install.sh` (sem atalho), `--update [RAMO]` (baixa a versão mais recente do ramo do GitHub, recompila e reinstala; padrão: o ramo atual), `--remove-shortcut` e `--uninstall`.

Para gerar o `.deb` você mesmo:

```bash
cargo install cargo-deb --locked
./packaging/build-deb.sh   # saída em target/dist/debian/
```

## Compatibilidade

| Ambiente | Situação |
|---|---|
| Debian 12, GNOME, Wayland | testado |
| Sessão X11 (Mint/Cinnamon, Ubuntu em Xorg) | captura direta no servidor X, sem portal; implementada, **ainda em validação** |
| Ubuntu 22.04+ e Linux Mint 21+ | esperado (o executável exige glibc 2.35), ainda sem teste |
| KDE e outros no Wayland | a captura usa o portal do sistema; o atalho global não é configurado automaticamente |
| Windows | ainda não suportado |

Os atalhos globais configurados pelo Recorte só existem para o GNOME; nos demais ambientes o atalho
é criado à mão (veja acima). Relatos de teste em outros ambientes são bem-vindos nas [issues](https://github.com/semzebra/recorte/issues).

## Modos de captura

```bash
recorte                    # escolhe uma região e abre o editor (tecla Print)
recorte --fullscreen       # captura toda a tela e copia/salva direto, sem selecionar
recorte --delay [SEGUNDOS] # espera antes de capturar (0 = na hora; sem número: o configurado, ou 3 s)
recorte --fullscreen --delay 5
recorte --settings         # janela de configurações
recorte --version
```

No GNOME dá para ligar cada modo a uma tecla em **Configurações > Atalhos** (sugestões:
`Shift+Print` para a tela inteira e `Ctrl+Print` para a região com atraso). Os modos também estão
no menu do aplicativo (clique direito no ícone).

- **Tela inteira** captura todos os monitores juntos e age na hora, conforme **Configurações > Geral**,
  sem passar pelo editor.
- **Atraso** vale para toda captura: defina em **Configurações > Geral** (0 = na hora, o padrão).
  Mostra "Capturando em N s" e retira o aviso antes do print, para ele não aparecer na imagem.
  Serve para menus e dicas de ferramenta. `recorte --delay N` usa N segundos só naquela vez.

## Notificação

Depois de copiar ou salvar, o Recorte mostra uma notificação com miniatura e botões: **Abrir** e
**Abrir pasta** (se salvou) ou **Salvar** (se só copiou). Os botões respondem por cerca de 12
segundos; depois o processo sai. A notificação não fica guardada na lista do GNOME. Dá para
desligá-la, ou só a miniatura, em **Configurações > Geral**.

## Editor

Abra o Recorte (tecla Print) e **arraste** para escolher a região. Com vários monitores, cada um
ganha sua janela. Depois de escolher, a barra de ferramentas aparece junto à seleção. Cada
ferramenta lembra a própria cor, espessura e estilo, que ficam no painel logo abaixo da barra
(clique na bolinha de cor para abrir ou fechar).

| Ferramenta | Tecla | Observações |
|---|---|---|
| Mover | 1 ou M | arraste elementos, a seleção (por dentro) ou as alças; clique escolhe, `Delete` apaga; o elemento escolhido ganha alças para redimensionar e o painel muda sua cor e estilo |
| Lápis | 2 | desenho livre |
| Linha | 3 | sólida, tracejada ou pontilhada |
| Seta | 4 | idem |
| Retângulo | 5 | idem |
| Círculo | 6 | idem |
| Marca-texto | 7 | |
| Texto | 8 | clique e digite, Enter confirma; o estilo "Etiqueta" põe um fundo colorido |
| Número | 9 | marcadores 1, 2, 3… a cada clique |
| Ocultar | 0 | tarja opaca (padrão), para informação sensível; o estilo "Pixelar" é só efeito visual, pois texto pixelado pode ser recuperado |

Texto, números e traços aceitam **sombra**.

**Dados sensíveis:** com o pacote opcional `tesseract-ocr` instalado, o editor lê a região escolhida em
segundo plano, contorna e-mails, CPF, CNPJ, cartões, telefones, IPs, tokens, senhas, chaves Pix e placas, e
oferece **Cobrir** (tecla `T`) com tarjas ou **Ignorar**. Nada sai do computador. A leitura falha às
vezes: confira a imagem antes de compartilhar. Dá para desligar em Configurações > Geral. Para um arquivo
pronto, use `recorte --scan imagem.png -o saida.png`.

Teclas: `Enter` dispara a ação principal (copiar, por padrão; escolha em Configurações > Geral) · `Ctrl+C` copia e sai · `Ctrl+S` salva · `Ctrl+P` fixa na tela · `Ctrl+O` abre em outro programa · `Ctrl+Z` desfaz · `Ctrl+Shift+Z` ou
`Ctrl+Y` refaz · `Esc` cancela (com anotações feitas, pede um segundo `Esc`). Ao arrastar: `Espaço` move a seleção inteira · `Shift` mantém a
proporção (quadrado, ou linhas em múltiplos de 45°).

## Configurações

Abra pelo menu do aplicativo (clique direito no ícone), pela engrenagem da barra do editor ou com
`recorte --settings`. As alterações são salvas na hora em `~/.config/recorte/config.toml`.
`Esc` ou `Ctrl+W` fecham a janela.

![Janela de configurações do Recorte, aba Geral](docs/img/configuracoes.png)

- **Geral:** idioma da interface, flash e som ao confirmar, copiar, salvar automaticamente, abrir (ou não) o editor, notificação e miniatura, e o atraso antes de capturar.
- **Atalhos:** liga e troca os três atalhos globais no GNOME (região, tela inteira, região com atraso) e lista as teclas do editor.
- **Ferramentas:** cor, espessura, estilo e sombra iniciais de cada ferramenta.
- **Aparência:** tema (sistema, escuro, claro), cor de destaque, escurecimento, lupa e dimensões.
- **Arquivos:** pasta, modelo do nome (`{data}`, `{hora}`, `{contador}`), PNG, JPG ou WebP e qualidade.

## Como funciona

- **Captura:** em Wayland, pelo portal `xdg-desktop-portal`. Em sessão X11 pura (sem `WAYLAND_DISPLAY`),
  lê a janela raiz direto do servidor X, o que dispensa o portal. Se isso falhar, usa o portal.
  No XWayland a janela raiz vem vazia, por isso essa via só é usada em X11 de verdade.
- **Monitores:** o layout vem do protocolo xdg-output (Wayland) ou RandR (X11), e a imagem única da
  captura é recortada por monitor.
- **Clipboard e notificação (Linux):** o dono do clipboard precisa continuar vivo, então ao copiar um
  processo filho minúsculo (`recorte --post`) segura a imagem até você copiar outra coisa. É esse
  mesmo processo que mostra a notificação.
- **Render:** a pré-visualização e o arquivo final usam o mesmo desenho (tiny-skia + a mesma fonte),
  então o PNG sai igual ao que se vê.
- **Visual:** tema próprio sobre o [egui](https://github.com/emilk/egui), fonte
  [Inter](https://github.com/rsms/inter) embutida e ícones desenhados em código.

## Desenvolvimento

```bash
cargo test                           # testes unitários
cargo clippy --all-targets -- -D warnings
cargo fmt --check
RECORTE_DEBUG=1 cargo run --release  # mostra o layout de monitores e o tempo de cada fase
```

Só uma captura roda por vez: apertar o atalho com o Recorte aberto é ignorado. Para abrir várias
(por exemplo, para documentar a própria interface), use `RECORTE_ALLOW_MULTIPLE=1`.

`RECORTE_SNAPSHOT=/pasta cargo test --release editor_snapshot -- --ignored` roda o editor sem abrir
janela e grava imagens da interface (precisa do Tesseract).

`RECORTE_DEMO=1` abre uma tela cheia com imagem sintética (só para testes visuais; feche com `Esc`).

Módulos: `i18n` (idiomas e catálogo de traduções), `capture` (portal e X11), `instance` (uma captura por vez), `feedback` (flash e som), `external` e `pin` (abrir com… e fixar na tela), `monitors` (layout), `selection` (alças, mover/redimensionar), `annot`
(formas, hit-test e render final), `text` (fonte), `clip` (clipboard), `post` e `notify` (depois de
capturar), `cli` (argumentos), `shortcut` (atalhos do GNOME), `config` e `files` (configuração e
arquivos), `theme`, `icons` e `widgets` (aparência), `app` e `app/ui` (editor), `settings`
(janela de configurações) e `demo`.

## Contribuindo

Contribuições são bem-vindas: veja o [CONTRIBUTING.md](CONTRIBUTING.md) e abra uma issue ou um
pull request. Antes de enviar, rode `cargo fmt`, `cargo clippy --all-targets -- -D warnings` e
`cargo test`. Falhas de segurança: veja o [SECURITY.md](SECURITY.md). O código é em português do
Brasil. Textos novos da interface entram em `src/i18n/catalog.rs` (português, inglês e espanhol);
o teste `cargo test` falha se faltar tradução.

## Licença

Recorte é software livre, distribuído sob a **GNU General Public License, versão 3 ou posterior**
(GPL-3.0-or-later). Veja o arquivo [LICENSE](LICENSE).

A fonte Inter, embutida no programa, é distribuída sob a SIL Open Font License 1.1. Os avisos das
bibliotecas de terceiros estão em [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) (gerado por
`packaging/gen-third-party.py`).
