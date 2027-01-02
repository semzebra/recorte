# Histórico de mudanças

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).
Versionamento: [SemVer](https://semver.org/lang/pt-BR/).

## [Não lançado]

## [0.5.0] - 2027-01-01

### Segurança
- **Ocultar** (tecla `0`, antes "Pixelar") agora cobre a área com uma **tarja opaca** por padrão: texto pixelado pode ser recuperado. Pixelar continua disponível como estilo, com um aviso no painel. A cor e o estilo iniciais ficam em Configurações > Ferramentas.
- Dependências atualizadas: `zbus` 6.12 corrige três falhas em que uma mensagem podia travar ou cortar a comunicação com o sistema (RUSTSEC-2026-0724, 0740 e 0752); `serde` e `owned_ttf_parser` saem de versões retiradas.

### Adicionado
- **Sugestão de tarjas:** o editor procura dados sensíveis na região escolhida (e-mail, CPF, CNPJ, cartão, telefone, IP, tokens, senhas, chave Pix e placa), contorna o que achar e oferece **Cobrir** (tecla `T`) ou **Ignorar**. As tarjas são anotações comuns, e um `Ctrl+Z` desfaz todas. Roda em segundo plano e só no computador; precisa do pacote `tesseract-ocr`. A leitura pode deixar passar dados: confira antes de compartilhar. Desligue em Configurações > Geral.
- **Experimental:** `recorte --scan IMAGEM` procura dados sensíveis (e-mail, CPF, CNPJ, cartão, telefone, IP, tokens, senhas, chave Pix e placa) e, com `-o SAÍDA`, grava uma cópia com tarjas. Precisa do Tesseract (pacote `tesseract-ocr`); tudo roda no computador. A leitura pode deixar passar dados.

### Alterado
- Com anotações feitas, o primeiro `Esc` avisa e só o segundo descarta e fecha o editor.
- Com vários monitores, passar a seleção para outro monitor também avisa antes de descartar as anotações.

### Corrigido
- Se o sistema recusar ou falhar na captura, aparece uma notificação. Antes, apertar Print parecia não fazer nada.
- `Ctrl+A` em outro monitor levava as anotações junto, fora do lugar (inclusive as que escondem informação).
- A documentação pedia Rust 1.85 para compilar, mas as dependências já exigiam o 1.95.

## [0.4.0] - 2026-12-04

### Adicionado
- **Editar elementos já desenhados:** com a ferramenta Mover, o elemento escolhido ganha alças para redimensionar (pontas de linha e seta, cantos de retângulo, círculo, marca-texto, pixelar e lápis), e o painel de cor, espessura, estilo e sombra passa a alterar esse elemento. Redimensionar e mudar a aparência entram no Ctrl+Z e no Ctrl+Shift+Z.
- **Região inicial:** o editor abre com a última região capturada (a tela inteira não conta) ou, na primeira vez, um trecho pequeno no centro. Dá para mover, ajustar ou arrastar uma nova. Desligue em Configurações > Captura.
- **Ação principal configurável:** em Configurações > Geral, escolha o que o `Enter` e o botão em destaque fazem (Copiar, Salvar, Salvar como…, Fixar ou Abrir com…). As outras ações seguem no menu ⋯ e nos atalhos; `Ctrl+C` sempre copia.
- **Nova aba Sobre** nas configurações, com versão, links (projeto, site, novas versões, problemas), licença GPL-3.0-or-later, licenças de terceiros e créditos ao autor e à SemZebra.

### Alterado
- **Barra de ferramentas mais enxuta:** Salvar como…, Fixar na tela, Abrir com… e Monitor inteiro passaram para o menu **⋯ Mais ações**, que mostra o atalho de cada um. Os atalhos continuam os mesmos; salvar, desfazer, refazer, conta-gotas, configurações e copiar seguem na barra.
- A ação principal e o idioma são escolhidos em listas suspensas.
- O ícone de Salvar como… ficou diferente do de Salvar (folha com seta).
- O botão Fechar das configurações ficou abaixo do aviso de salvamento, ocupando toda a largura da barra lateral.
- O cartão "Sobre" repetido em Geral e Avançado saiu; está só na nova aba.

## [0.3.0] - 2026-12-03

### Adicionado
- **Retângulo e Elipse preenchidos:** o painel da ferramenta alterna entre Contorno e Preenchido.
- **Monitor inteiro** (`Ctrl+A` ou o botão da barra): seleciona o monitor todo.
- **Salvar como…** (`Ctrl+Shift+S` ou o botão da barra): escolhe nome e pasta no seletor do sistema.
- **Conta-gotas** (tecla `C` ou o botão da barra): copia a cor do pixel em `#RRGGBB`. A lupa mostra uma amostra da cor ao lado do hex.
- **Modo para scripts:** `-o/--output ARQUIVO` e `--stdout` gravam a captura sem abrir o editor (por exemplo `recorte --fullscreen -o /tmp/teste.png`).
- A legenda do canto inferior direito e o texto inicial listam salvar como, monitor inteiro e copiar cor.

### Alterado
- O programa não embute mais as fontes padrão do eframe; a fonte monoespaçada passa a ser a Inter.

## [0.2.2] - 2026-12-03

### Segurança
- `recorte --pin ARQUIVO` só apaga o arquivo se for o temporário criado pelo próprio editor. Antes, qualquer arquivo passado na linha de comando era apagado depois de aberto.
- A pasta de temporários (`~/.cache/recorte`) passa a ser acessível só pelo dono, e não cai mais em `/tmp` quando não há pasta de cache.
- Salvar nunca sobrescreve um arquivo (nem segue um link) que surja com o mesmo nome entre escolher o nome e gravar.
- Atalhos do GNOME e entrada de menu funcionam com caminhos que têm espaço.
- Trava de "uma captura por vez" fora de `$XDG_RUNTIME_DIR` leva o usuário no nome, para outro usuário não bloquear as capturas.
- CI: ações do GitHub fixadas por commit, checkout sem credencial guardada, publicação da release num passo separado sem cache, verificação de dependências (`cargo audit`) e Dependabot.
- Site: política de segurança de conteúdo (CSP) e script em arquivo próprio.

### Desempenho
- O editor guarda uma cópia a menos da tela inteira por monitor (a cópia com pixelados só existe quando há pixelados).
- Com um monitor, a captura não é mais copiada ao montar o editor.
- Salvar em JPG não copia a imagem inteira antes de converter.
- Dependências duplicadas removidas (`tiny-skia` e `x11rb`) e LTO completo no pacote: o `.deb` caiu de 4,2 MB para 4,0 MB.

### Alterado
- Datas dos nomes de arquivo agora usam a biblioteca `jiff` no lugar de `chrono` (sem manutenção). O formato dos nomes não muda.

### Removido
- Migração automática de instalações antigas com o nome "dprint" no `install.sh`.

## [0.2.1] - 2026-12-03

### Alterado
- **Fixar na tela** agora abre uma janela comum, com barra de título, que dá para mover e redimensionar. A imagem se ajusta à janela mantendo a proporção; a roda do mouse continua ampliando e reduzindo. Esc ou o botão da barra fecham (o botão direito e o duplo clique na imagem deixaram de fechar).
- Depois de selecionar a área, o editor começa na ferramenta **Mover** (antes, na seta). Dá para reposicionar e redimensionar a seleção antes de escolher uma ferramenta.

## [0.2.0] - 2026-12-02

Fecha o conjunto de funcionalidades da série 0.x por enquanto: a próxima fase é validação, aprimoramento e correções.

### Adicionado
- **Fixar na tela** (`Ctrl+P` ou o alfinete da barra): a captura vira uma janela flutuante sem borda. Arraste para mover, role o mouse para ampliar; Esc, botão direito ou duplo clique fecham. No GNOME com Wayland o sistema ignora "sempre por cima": use o menu da janela (Alt+Espaço > Sempre no topo).
- **Abrir com…** (`Ctrl+O` ou o botão da barra): mostra o seletor de programas do sistema e abre a captura nele. Com "salvar" ligado o arquivo vai para a pasta das capturas; senão, para `~/.cache/recorte`, limpo depois de um dia.
- **Idiomas:** português (Brasil), inglês (EUA) e espanhol (Espanha), em **Configurações > Geral > Idioma**. "Automático" segue o idioma do sistema e cai em inglês se não for pt nem es. Vale na hora. `recorte --help` e os erros de uso também seguem o idioma.
- **Flash e som de obturador** ao copiar ou salvar, quando a captura "vale". Desligue em **Configurações > Geral > Flash e som ao confirmar**. O som usa `canberra-gtk-play`, `paplay` ou `pw-play`, o que existir; sem nenhum, fica em silêncio. No GNOME o efeito do próprio sistema ainda dispara ao abrir o Recorte, porque vem do portal de captura.
- **Captura direta no X11** (Mint/Cinnamon, Ubuntu em Xorg), sem o portal; se falhar, volta ao portal. Em Wayland nada muda. **Ainda não foi validada em um X11 real.**
- `./install.sh --update [RAMO]`: baixa a versão mais recente do ramo, recompila e reinstala.

### Alterado
- **Nova identidade visual:** logo, paleta (Grafite, Superfície, Névoa, Cinza e Violeta) e textos mais diretos ("Copiado.", "Salvo.").
- Janela e monitor são associados pela posição quando o sistema a informa (X11), o que resolve monitores de mesmo tamanho. No Wayland o sistema não informa a posição e continua valendo o tamanho.

### Corrigido
- O nome da ferramenta no painel de opções do editor agora também é traduzido.
- Só uma captura por vez: apertar o atalho com o Recorte aberto não abre outro por cima (`RECORTE_ALLOW_MULTIPLE=1` desliga).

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
