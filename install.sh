#!/usr/bin/env bash
# Instala o Recorte para o usuário atual (sem sudo).
#
#   ./install.sh                    compila e instala binário, ícone e entrada de menu
#   ./install.sh --shortcut         idem, e liga a tecla Print ao Recorte (GNOME)
#   ./install.sh --remove-shortcut  devolve a tecla Print ao GNOME
#   ./install.sh --update [RAMO]    baixa a versão mais recente do RAMO (padrão: o ramo atual)
#                                   do GitHub, recompila e reinstala (para quem testa as novidades)
#   ./install.sh --uninstall        remove tudo (inclusive o atalho)
set -euo pipefail
cd "$(dirname "$0")"

APP=recorte
BIN_DIR="$HOME/.local/bin"
APPS_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
BACKUP_DIR="$HOME/.config/$APP"
BACKUP="$BACKUP_DIR/show-screenshot-ui.backup"

MK_SCHEMA="org.gnome.settings-daemon.plugins.media-keys"
MK_BASE="/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings"
MK_PATH="$MK_BASE/$APP/"
SHELL_SCHEMA="org.gnome.shell.keybindings"

have_gnome() { command -v gsettings >/dev/null && gsettings list-schemas | grep -qx "$MK_SCHEMA"; }

# Lê uma lista do gsettings ("@as []" ou "['a', 'b']") e aplica uma operação.
list_op() { # $1=valor atual  $2=add|remove  $3=item
  python3 - "$1" "$2" "$3" <<'PY'
import ast, sys
cur, op, item = sys.argv[1:4]
cur = cur.removeprefix("@as ").strip()
items = ast.literal_eval(cur) if cur else []
if op == "add" and item not in items:
    items.append(item)
if op == "remove":
    items = [i for i in items if i != item]
print(repr(items))
PY
}

# Versões anteriores se chamavam "dprint": remove o que sobrou delas.
migrate_from_dprint() {
  rm -f "$BIN_DIR/dprint" "$APPS_DIR/dprint.desktop" "$ICON_DIR/dprint.svg"
  if have_gnome; then
    local old="$MK_BASE/dprint/" list
    list=$(gsettings get "$MK_SCHEMA" custom-keybindings)
    if [[ "$list" == *"$old"* ]]; then
      gsettings set "$MK_SCHEMA" custom-keybindings "$(list_op "$list" remove "$old")"
      gsettings reset-recursively "$MK_SCHEMA.custom-keybinding:$old" 2>/dev/null || true
    fi
  fi
  # O backup do atalho original do GNOME continua valendo.
  if [ -f "$HOME/.config/dprint/show-screenshot-ui.backup" ]; then
    mkdir -p "$BACKUP_DIR"
    [ -f "$BACKUP" ] || mv "$HOME/.config/dprint/show-screenshot-ui.backup" "$BACKUP"
    rmdir "$HOME/.config/dprint" 2>/dev/null || true
  fi
}

install_files() {
  command -v cargo >/dev/null || { echo "cargo não encontrado: instale o Rust (https://rustup.rs)"; exit 1; }
  cargo build --release
  migrate_from_dprint
  install -Dm755 "target/release/$APP" "$BIN_DIR/$APP"
  install -Dm644 "packaging/$APP.svg" "$ICON_DIR/$APP.svg"
  mkdir -p "$APPS_DIR"
  sed -e "s|^Exec=recorte |Exec=$BIN_DIR/$APP |" -e "s|^Exec=recorte$|Exec=$BIN_DIR/$APP|" "packaging/$APP.desktop" > "$APPS_DIR/$APP.desktop"
  command -v update-desktop-database >/dev/null && update-desktop-database "$APPS_DIR" || true
  command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
  echo "Instalado em $BIN_DIR/$APP"
}

set_shortcut() {
  have_gnome || { echo "GNOME não detectado: configure a tecla Print do seu ambiente para rodar $BIN_DIR/$APP"; return 0; }
  mkdir -p "$BACKUP_DIR"
  # O GNOME já usa Print para a captura dele: guarda o valor original e tira só o Print.
  local cur; cur=$(gsettings get "$SHELL_SCHEMA" show-screenshot-ui)
  [ -f "$BACKUP" ] || echo "$cur" > "$BACKUP"
  gsettings set "$SHELL_SCHEMA" show-screenshot-ui "$(list_op "$cur" remove Print)"

  local list; list=$(gsettings get "$MK_SCHEMA" custom-keybindings)
  gsettings set "$MK_SCHEMA" custom-keybindings "$(list_op "$list" add "$MK_PATH")"
  local k="$MK_SCHEMA.custom-keybinding:$MK_PATH"
  gsettings set "$k" name 'Recorte'
  gsettings set "$k" command "$BIN_DIR/$APP"
  gsettings set "$k" binding 'Print'
  echo "Atalho: Print abre o Recorte (o valor antigo do GNOME ficou em $BACKUP)"
}

remove_shortcut() {
  have_gnome || return 0
  local list; list=$(gsettings get "$MK_SCHEMA" custom-keybindings)
  # Tira as três vagas de atalho: região, tela inteira e região com atraso.
  for id in "$APP" "$APP-screen" "$APP-delay"; do
    local path="$MK_BASE/$id/"
    list=$(list_op "$list" remove "$path")
    gsettings reset-recursively "$MK_SCHEMA.custom-keybinding:$path" 2>/dev/null || true
  done
  gsettings set "$MK_SCHEMA" custom-keybindings "$list"
  # Devolve ao GNOME cada atalho de captura que tínhamos tirado.
  local restored=0
  for f in "$BACKUP_DIR"/*.backup; do
    [ -f "$f" ] || continue
    gsettings set "$SHELL_SCHEMA" "$(basename "$f" .backup)" "$(cat "$f")" && rm -f "$f" && restored=1
  done
  [ "$restored" = 1 ] || gsettings reset "$SHELL_SCHEMA" show-screenshot-ui
  echo "Atalhos removidos: as teclas de captura voltaram para o GNOME"
}

update_from_git() {
  local branch="${1:-$(git rev-parse --abbrev-ref HEAD)}"
  command -v git >/dev/null || { echo "git não encontrado"; exit 1; }
  if [ -n "$(git status --porcelain)" ]; then
    echo "Há alterações locais não commitadas: guarde-as (git stash) ou faça commit antes de atualizar."
    exit 1
  fi
  git fetch origin "$branch"
  git checkout "$branch"
  git merge --ff-only "origin/$branch"
  echo "Versão: $(git log -1 --format='%h %s')"
  install_files
}

case "${1:-}" in
  --update)          update_from_git "${2:-}" ;;
  "")                install_files ;;
  --shortcut)        install_files; set_shortcut ;;
  --remove-shortcut) remove_shortcut ;;
  --uninstall)       remove_shortcut
                     rm -f "$BIN_DIR/$APP" "$APPS_DIR/$APP.desktop" "$ICON_DIR/$APP.svg"
                     echo "Recorte removido" ;;
  *) sed -n '2,8p' "$0"; exit 1 ;;
esac
