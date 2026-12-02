# Segurança · Security

## Português

Encontrou uma falha de segurança? **Não abra uma issue pública.** Use o relato privado do GitHub:
na aba **Security** do repositório, **Report a vulnerability**.

Inclua a versão (`recorte --version`), o sistema e os passos para reproduzir. É um projeto pessoal,
então o prazo de resposta é "o melhor possível", e correções saem numa nova versão da série atual.

O que é relevante para este projeto: o Recorte lê a tela, grava arquivos na pasta escolhida, escreve
na área de transferência e inicia processos filhos (`--post`, `--pin`, `--open-with`) e programas do
sistema (`xdg-open`, `paplay`). Falhas nesses pontos, como gravar fora da pasta, expor a captura a
outros usuários ou executar algo inesperado, são o que mais interessa.

## English

Found a security problem? **Please don't open a public issue.** Use GitHub's private reporting: in
the repository's **Security** tab, choose **Report a vulnerability**.

Include the version (`recorte --version`), your system and the steps to reproduce. This is a
personal project, so the response time is best effort, and fixes ship in a new release of the
current series.

What matters most here: Recorte reads the screen, writes files to the chosen folder, writes to the
clipboard and starts child processes (`--post`, `--pin`, `--open-with`) and system programs
(`xdg-open`, `paplay`). Flaws in those areas, such as writing outside the folder, exposing a capture
to other users or running something unexpected, are what we care about most.

## Versões com suporte · Supported versions

Só a versão mais recente · Only the latest release.
