#!/usr/bin/env python3
"""Gera os ícones do Crowdpleaser (Joinha + 3 Estrelas: verde, limão, amarelo — vetor plano sem degradê).

Uso (na raiz do projeto):
    python tools/gen_icons.py              # gera SVGs e todos os ícones do Tauri
    python tools/gen_icons.py --svg-only   # só gera src-tauri/app-icon.svg e public/favicon.svg
"""
from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

THUMB_PATH = (
    "M8.3 10.8 L11.4 3.4 C11.9 2.2 13.3 1.7 14.5 2.3 "
    "C15.4 2.8 15.9 3.8 15.6 4.9 L14.6 9.4 L19.4 9.4 "
    "C21.1 9.4 22.2 10.9 21.9 12.6 L20.5 18.7 "
    "C20.2 20.0 19.0 21.0 17.6 21.0 L9.9 21.0 "
    "C9.0 21.0 8.3 20.3 8.3 19.4 Z"
)
STAR_PATH = "M12 1.8l3.1 6.3 6.9 1-5 4.9 1.2 6.9L12 17.6 5.8 20.9 7 14 2 9.1l6.9-1z"


def compose(size: int, bg: str, accent: str, stars: tuple[str, str, str]) -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 128 128">
  <rect width="128" height="128" rx="28" fill="{bg}"/>
  <g transform="translate(26 14) scale(3.15)" fill="{accent}">
    <rect x="2" y="10.5" width="4.4" height="10.5" rx="2"/>
    <path d="{THUMB_PATH}"/>
  </g>
  <g transform="translate(25.7 91) scale(0.98)" fill="{stars[0]}"><path d="{STAR_PATH}"/></g>
  <g transform="translate(52.24 91) scale(0.98)" fill="{stars[1]}"><path d="{STAR_PATH}"/></g>
  <g transform="translate(78.78 91) scale(0.98)" fill="{stars[2]}"><path d="{STAR_PATH}"/></g>
</svg>
"""


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bg", default="#141920", help="cor sólida do fundo")
    ap.add_argument("--accent", default="#c6dc2e", help="cor do joinha")
    ap.add_argument("--stars", nargs=3, default=["#3ec97a", "#c6dc2e", "#f5c518"], metavar=("S1", "S2", "S3"), help="cores das 3 estrelas")
    ap.add_argument("--svg-only", action="store_true", help="não executar `tauri icon`")
    ap.add_argument("--keep-mobile", action="store_true", help="manter as pastas android/ e ios/ geradas pelo Tauri")
    args = ap.parse_args()

    src = ROOT / "src-tauri" / "app-icon.svg"
    src.write_text(compose(1024, args.bg, args.accent, tuple(args.stars)), encoding="utf-8")
    fav = ROOT / "public" / "favicon.svg"
    fav.parent.mkdir(exist_ok=True)
    fav.write_text(compose(64, args.bg, args.accent, tuple(args.stars)), encoding="utf-8")
    print(f"✓ {src.relative_to(ROOT)}\n✓ {fav.relative_to(ROOT)}")

    if args.svg_only:
        return
    npx = shutil.which("npx") or shutil.which("npx.cmd")
    if not npx:
        sys.exit("npx não encontrado. Instale o Node.js ou rode com --svg-only e use `npx tauri icon src-tauri/app-icon.svg`.")
    subprocess.run([npx, "tauri", "icon", str(src)], cwd=ROOT, check=True)
    if not args.keep_mobile:
        for d in ("android", "ios"):
            shutil.rmtree(ROOT / "src-tauri" / "icons" / d, ignore_errors=True)
    print("✓ ícones gerados em src-tauri/icons (reinicie o `tauri dev`/rebuild para ver)")


if __name__ == "__main__":
    main()
