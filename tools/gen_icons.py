#!/usr/bin/env python3
"""Gera o ícone do aplicativo a partir de um ícone do Lucide (https://lucide.dev).

Uso (na raiz do projeto):
    python tools/gen_icons.py                       # clapperboard, verde-limão
    python tools/gen_icons.py --icon film
    python tools/gen_icons.py --icon popcorn --bg "#0f7f76" "#0a5a54" --fg white
    python tools/gen_icons.py --svg-only            # só gera os SVGs, sem rodar o Tauri

O que faz:
  1. Obtém o SVG do ícone (node_modules/lucide-static -> unpkg -> cópia embutida do clapperboard).
  2. Compõe um SVG 1024x1024: quadrado arredondado com degradê + o ícone centralizado.
  3. Grava src-tauri/app-icon.svg e public/favicon.svg.
  4. Roda `npx tauri icon`, que gera .ico, .icns e todos os PNG em src-tauri/icons.

Só usa a biblioteca padrão do Python. Precisa de Node/npm (já usado pelo projeto) e, para ícones
que não sejam o padrão, de internet na primeira vez (ou `npm i -D lucide-static`).
"""
from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LUCIDE_VERSION = "0.468.0"

# Cópia do Lucide "clapperboard" (ISC) para funcionar offline.
FALLBACK = {
    "clapperboard": (
        '<path d="M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3Z"/>'
        '<path d="m6.2 5.3 3.1 3.9"/><path d="m12.4 3.4 3.1 4"/>'
        '<path d="M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>'
    )
}


def lucide_inner(name: str) -> str:
    """Devolve o conteúdo (paths, círculos...) do SVG do ícone, sem o <svg> externo."""
    local = ROOT / "node_modules" / "lucide-static" / "icons" / f"{name}.svg"
    text = None
    if local.exists():
        text = local.read_text(encoding="utf-8")
    else:
        url = f"https://unpkg.com/lucide-static@{LUCIDE_VERSION}/icons/{name}.svg"
        try:
            with urllib.request.urlopen(url, timeout=20) as r:
                text = r.read().decode("utf-8")
        except Exception as e:  # sem rede / ícone inexistente
            if name in FALLBACK:
                return FALLBACK[name]
            sys.exit(f"Não consegui obter o ícone '{name}' ({e}). Veja os nomes em https://lucide.dev/icons")
    m = re.search(r"<svg[^>]*>(.*)</svg>", text, re.S)
    if not m:
        sys.exit(f"SVG inesperado para '{name}'.")
    return re.sub(r"<!--.*?-->", "", m.group(1), flags=re.S).strip()


def compose(inner: str, bg: tuple[str, str], fg: str, size: int, scale: float, stroke: float, radius: float) -> str:
    """Quadrado arredondado com degradê + ícone (viewBox 24) centralizado e escalado."""
    glyph = size * scale
    k = glyph / 24
    off = (size - glyph) / 2
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}">
  <defs>
    <linearGradient id="g" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="{bg[0]}"/>
      <stop offset="1" stop-color="{bg[1]}"/>
    </linearGradient>
  </defs>
  <rect width="{size}" height="{size}" rx="{size * radius:.1f}" fill="url(#g)"/>
  <g transform="translate({off:.2f} {off:.2f}) scale({k:.4f})" fill="none" stroke="{fg}"
     stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">
    {inner}
  </g>
</svg>
"""


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--icon", default="clapperboard", help="nome do ícone no Lucide (padrão: clapperboard)")
    ap.add_argument("--bg", nargs=2, default=["#e2e53a", "#6fbf2e"], metavar=("DE", "PARA"), help="cores do degradê")
    ap.add_argument("--fg", default="#10160a", help="cor do traço do ícone")
    ap.add_argument("--scale", type=float, default=0.56, help="tamanho do ícone em relação ao quadrado (0–1)")
    ap.add_argument("--stroke", type=float, default=1.8, help="espessura do traço (unidades do Lucide, 24x24)")
    ap.add_argument("--radius", type=float, default=0.22, help="arredondamento dos cantos (fração do lado)")
    ap.add_argument("--svg-only", action="store_true", help="não executar `tauri icon`")
    ap.add_argument("--keep-mobile", action="store_true", help="manter as pastas android/ e ios/ geradas pelo Tauri")
    args = ap.parse_args()

    inner = lucide_inner(args.icon)
    big = compose(inner, tuple(args.bg), args.fg, 1024, args.scale, args.stroke, args.radius)

    src = ROOT / "src-tauri" / "app-icon.svg"
    src.write_text(big, encoding="utf-8")
    fav = ROOT / "public" / "favicon.svg"
    fav.parent.mkdir(exist_ok=True)
    fav.write_text(compose(inner, tuple(args.bg), args.fg, 64, args.scale, args.stroke, args.radius), encoding="utf-8")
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
