#!/usr/bin/env python3
"""Gera THIRD_PARTY_LICENSES.txt: avisos e textos de licença das dependências do binário Linux.

Uso (na raiz do projeto, com as dependências já baixadas): python3 packaging/gen-third-party.py
Reúne os arquivos LICENSE/COPYING/NOTICE de cada crate e agrupa os textos idênticos.
"""
import collections
import json
import pathlib
import re
import subprocess

TARGET = "x86_64-unknown-linux-gnu"
LICENSE_NAME = re.compile(r"^(licen[sc]e|copying|unlicense|notice|copyright)([-_.].*)?$", re.I)
SKIP_EXT = {".rs", ".toml", ".json", ".py", ".sh", ".yml", ".yaml", ".html", ".js"}

meta = json.loads(
    subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET])
)
root = pathlib.Path.cwd()

def read(path: pathlib.Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()

groups = collections.defaultdict(list)   # texto -> [(crate, versão)]
no_file = []                             # crates sem arquivo de licença no pacote

for pkg in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
    if pkg["name"] == "recorte":
        continue
    d = pathlib.Path(pkg["manifest_path"]).parent
    files = [f for f in d.iterdir() if f.is_file() and LICENSE_NAME.match(f.name) and f.suffix.lower() not in SKIP_EXT]
    if pkg["name"] == "epaint_default_fonts":  # fontes embutidas pelo egui: licenças ficam em fonts/
        files += [f for f in (d / "fonts").glob("*.txt") if "license" in f.name.lower() or f.name in ("OFL.txt", "UFL.txt")]
    texts = {read(f) for f in files if read(f)}
    if not texts:
        no_file.append((pkg["name"], pkg["version"], pkg.get("license") or "não declarada"))
    for t in texts:
        groups[t].append((pkg["name"], pkg["version"]))

out = []
out.append("AVISOS DE LICENÇAS DE TERCEIROS DO RECORTE\n")
out.append(
    "O Recorte é distribuído sob a GPL-3.0-or-later (arquivo LICENSE). O executável inclui as bibliotecas\n"
    "e fontes abaixo, cada uma sob a sua licença. Este arquivo é gerado por packaging/gen-third-party.py.\n"
)
inter = root / "assets/fonts/Inter-LICENSE.txt"
out.append("=" * 78 + "\nFonte Inter (assets/fonts), embutida no executável\n" + "=" * 78 + "\n" + read(inter) + "\n")

for text, crates in sorted(groups.items(), key=lambda kv: (kv[1][0][0], kv[0])):
    names = ", ".join(f"{n} {v}" for n, v in sorted(set(crates)))
    out.append("=" * 78 + f"\nUsada por: {names}\n" + "=" * 78 + "\n" + text + "\n")

if no_file:
    out.append("=" * 78 + "\nCrates sem arquivo de licença no pacote (licença declarada no Cargo.toml)\n" + "=" * 78)
    out.extend(f"  {n} {v}: {lic}" for n, v, lic in no_file)
    out.append("")

(root / "THIRD_PARTY_LICENSES.txt").write_text("\n".join(out), encoding="utf-8")
print(f"{len(groups)} textos de licença distintos; {len(no_file)} crates só com licença declarada")
