#!/usr/bin/env bash
# Monta o pacote .deb sem gravar no executável os caminhos da máquina de quem compilou.
#
#   ./packaging/build-deb.sh        (precisa de: cargo install cargo-deb --locked)
#
# Usa um diretório de build próprio (target/dist) para não misturar com o `cargo build` comum.
set -euo pipefail
cd "$(dirname "$0")/.."

CARGO_HOME_DIR="${CARGO_HOME:-$HOME/.cargo}"
RUSTUP_HOME_DIR="${RUSTUP_HOME:-$HOME/.rustup}"

# CARGO_ENCODED_RUSTFLAGS separa as opções por 0x1f, então caminhos com espaço funcionam.
# Com várias regras que casam, o rustc usa a última: da mais geral para a mais específica.
sep=$'\x1f'
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/home/build${sep}--remap-path-prefix=$PWD=/build/recorte${sep}--remap-path-prefix=$CARGO_HOME_DIR=/cargo${sep}--remap-path-prefix=$RUSTUP_HOME_DIR=/rustup"

export CARGO_TARGET_DIR="$PWD/target/dist"
# LTO completo só no pacote distribuído: executável ~10% menor, ao custo de uma compilação
# bem mais lenta (o `cargo build` e o install.sh continuam com o LTO "thin", mais rápido).
export CARGO_PROFILE_RELEASE_LTO=true
cargo deb --locked

bin=target/dist/release/recorte
for secret in "$HOME" "$PWD"; do
  [ -n "$secret" ] || continue
  if strings -a "$bin" | grep -qF -- "$secret"; then
    echo "ERRO: o executável ainda contém '$secret'" >&2
    exit 1
  fi
done
echo "ok: nenhum caminho da máquina no executável"
ls -1 target/dist/debian/*.deb
