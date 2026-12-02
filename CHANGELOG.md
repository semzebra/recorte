# Histórico de mudanças

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).
Versionamento: [SemVer](https://semver.org/lang/pt-BR/).

## [Não lançado]

### Idiomas
- A interface fala português (Brasil), inglês (EUA) e espanhol (Espanha). Escolha em **Configurações > Geral > Idioma**; "Automático" segue o idioma do sistema (e cai em inglês se não for pt ou es). Vale na hora.
- Mensagens técnicas de erro e a ajuda de `recorte --help` continuam em português.

### Aviso de captura
- Clarão curto na seleção e som de obturador ao copiar ou salvar (a captura só "vale" nesse momento). Desligue em **Configurações > Geral > Flash e som ao confirmar**. No GNOME o efeito do próprio sistema ainda dispara ao abrir o Recorte, porque vem do portal de captura. O som usa `canberra-gtk-play`, `paplay` ou `pw-play`, o que existir; sem nenhum, fica em silêncio.

### Correções
- O nome da ferramenta no painel de opções do editor agora também é traduzido.
- Só uma captura por vez: apertar o atalho com o Recorte aberto não abre outro por cima (`RECORTE_ALLOW_MULTIPLE=1` desliga).

### Instalação
- `./install.sh --update [RAMO]` baixa a versão mais recente do ramo, recompila e reinstala.

### Captura
- Em sessões X11 (Linux Mint/Cinnamon, Ubuntu em Xorg) a tela é lida direto do servidor, sem o portal. Se falhar, volta ao portal. Em Wayland nada muda.

## [0.1.0] - 2026-12-02

Primeira versão pública.

### Captura
- Seleção de região com lupa de pixels (cor em hex) e vários monitores, uma janela por monitor.
- `--fullscreen`: captura toda a tela e copia/salva direto, sem selecionar.
- Atraso antes de capturar (configurável de 0 a 10 s; `--delay [SEGUNDOS]`), com aviso que some antes do print.
- Captura pelo portal `xdg-desktop-portal`, sem bibliotecas de desenvolvimento do sistema.

### Editor
- Ferramentas: lápis, linha, seta, retângulo, círculo, marca-texto, texto (com estilo "etiqueta"),
  marcador numerado e pixelar.
- Linhas sólidas, tracejadas ou pontilhadas; sombra; cor e espessura por ferramenta.
- Mover e redimensionar a seleção; mover e apagar elementos; desfazer e refazer.
- `Espaço` move a seleção ao arrastar; `Shift` mantém proporção ou ângulos de 45°.

### Depois de capturar
- Copiar para a área de transferência e/ou salvar (PNG, JPG ou WebP, com modelo de nome e subpastas por mês).
- Notificação com miniatura e botões (abrir, abrir pasta, salvar), sem processo residente.
- Modo sem editor: copia e sai assim que a região é solta.

### Configurações
- Janela de configurações (`recorte --settings`) com salvamento automático em `~/.config/recorte/config.toml`.
- Tema (sistema, escuro, claro), cor de destaque, escurecimento fora da seleção.
- Três atalhos globais no GNOME (região, tela inteira, região com atraso), com devolução dos atalhos do sistema ao remover.

### Distribuição
- Pacote `.deb` e instalador `install.sh` para uso local.
- Licença GPL-3.0-or-later.
