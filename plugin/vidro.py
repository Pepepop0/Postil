#!/usr/bin/env python3
"""Fundo de vidro fosco para um widget da área de trabalho.

O KWin não desfoca as superfícies do Noctalia, mas atrás de um widget da área
de trabalho só existe o wallpaper, que é uma imagem parada: desfocar o pedaço
dele que fica atrás do widget dá o mesmo resultado que o desfoque de verdade.

  python3 vidro.py --wallpaper P --screen 3440 1440 --fill crop \
      --box cx cy largura altura --radius 20 --scale 1 --out destino.png

Só precisa do Pillow (python3-pil).
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import sys
import tempfile

from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

BLUR = 14  # raio do desfoque, em px de tela
TINT = 0.42  # quanto de preto vai por cima (o tema é preto)
SATURATION = 1.25  # vidro realça um pouco as cores de trás
BORDER_TOP = 0  # borda de 1 px: mais clara em cima (luz batendo no vidro)…
BORDER_BOTTOM = 0  # …e mais suave embaixo (0–255); 0 e 0 = sem borda
SHINE_ALPHA = 12  # brilho suave no topo (0–255)
SUPER = 4  # cantos desenhados 4× maiores e reduzidos por média (sem halo)


def mapping(source_size, screen, fill):
    """Escala e deslocamento do wallpaper na tela (como o Noctalia desenha)."""
    iw, ih = source_size
    sw, sh = screen
    if fill not in ("crop", "fill"):
        raise RuntimeError(f"wallpaper.fill_mode = {fill!r} não é suportado")
    scale = max(sw / iw, sh / ih)
    return scale, (iw * scale - sw) / 2, (ih * scale - sh) / 2


def behind(wallpaper: Image.Image, screen, fill, box, margin, scale_out):
    """Pedaço do wallpaper atrás da caixa (com margem), em px de saída."""
    cx, cy, w, h = box
    scale, ox, oy = mapping(wallpaper.size, screen, fill)
    sw, sh = screen
    # Retângulo na tela, preso aos limites dela; o que faltar é esticado da borda
    want = (cx - w / 2 - margin, cy - h / 2 - margin, cx + w / 2 + margin, cy + h / 2 + margin)
    have = (max(0, want[0]), max(0, want[1]), min(sw, want[2]), min(sh, want[3]))
    src = tuple((v + o) / scale for v, o in zip(have, (ox, oy, ox, oy)))
    size = (max(1, round((have[2] - have[0]) * scale_out)), max(1, round((have[3] - have[1]) * scale_out)))
    part = wallpaper.resize(size, Image.Resampling.LANCZOS, box=src)
    full = (round((want[2] - want[0]) * scale_out), round((want[3] - want[1]) * scale_out))
    canvas = Image.new("RGB", full)
    left, top = round((have[0] - want[0]) * scale_out), round((have[1] - want[1]) * scale_out)
    canvas.paste(part, (left, top))
    right, bottom = left + part.width, top + part.height
    if top > 0:
        canvas.paste(canvas.crop((0, top, full[0], top + 1)).resize((full[0], top)), (0, 0))
    if bottom < full[1]:
        canvas.paste(canvas.crop((0, bottom - 1, full[0], bottom)).resize((full[0], full[1] - bottom)), (0, bottom))
    if left > 0:
        canvas.paste(canvas.crop((left, 0, left + 1, full[1])).resize((left, full[1])), (0, 0))
    if right < full[0]:
        canvas.paste(canvas.crop((right - 1, 0, right, full[1])).resize((full[0] - right, full[1])), (right, 0))
    return canvas


def rounded(size, radius, inset=0.0):
    """Máscara do retângulo arredondado. Reduzir por média (BOX) evita o halo
    que o Lanczos cria em bordas finas."""
    w, h = size
    f = SUPER
    big = Image.new("L", (w * f, h * f), 0)
    i = round(inset * f)
    ImageDraw.Draw(big).rounded_rectangle((i, i, w * f - 1 - i, h * f - 1 - i), max(0, radius - inset) * f, fill=255)
    return big.resize(size, Image.Resampling.BOX)


def ring(size, radius, width):
    """Anel de `width` px rente à borda (a borda do vidro)."""
    outer = rounded(size, radius)
    inner = rounded(size, radius, inset=width)
    return ImageChops.subtract(outer, inner)


def glass(args) -> Image.Image:
    with Image.open(args.wallpaper) as source:
        wallpaper = source.convert("RGB")
    s = args.scale
    margin = BLUR * 3
    piece = behind(wallpaper, args.screen, args.fill, args.box, margin, s)
    piece = piece.filter(ImageFilter.GaussianBlur(BLUR * s))
    w, h = round(args.box[2] * s), round(args.box[3] * s)
    m = round(margin * s)
    piece = piece.crop((m, m, m + w, m + h))
    piece = ImageEnhance.Color(piece).enhance(SATURATION)
    piece = Image.blend(piece, Image.new("RGB", piece.size), TINT).convert("RGBA")

    # Brilho no topo: um degradê branco bem leve até a metade
    shine = Image.new("L", (1, h))
    for y in range(h):
        shine.putpixel((0, y), round(SHINE_ALPHA * max(0.0, 1 - y / (h * 0.5))))
    white = Image.new("RGBA", piece.size, (255, 255, 255, 0))
    white.putalpha(shine.resize(piece.size))
    piece = Image.alpha_composite(piece, white)

    # Borda de 1 px com degradê vertical (clara em cima, suave embaixo)
    radius = args.radius * s
    if BORDER_TOP or BORDER_BOTTOM:
        piece = border(piece, radius, s, h)

    piece.putalpha(rounded(piece.size, radius))
    return piece


def border(piece, radius, s, h):
    fade = Image.new("L", (1, h))
    for y in range(h):
        fade.putpixel((0, y), round(BORDER_TOP + (BORDER_BOTTOM - BORDER_TOP) * y / max(1, h - 1)))
    alpha = ImageChops.multiply(ring(piece.size, radius, max(1.0, s)), fade.resize(piece.size))
    line = Image.new("RGBA", piece.size, (255, 255, 255, 0))
    line.putalpha(alpha)
    return Image.alpha_composite(piece, line)


def prune(folder: Path, keep: int) -> None:
    files = sorted(folder.glob("*.png"), key=lambda p: p.stat().st_mtime_ns, reverse=True)
    for path in files[keep:]:
        path.unlink(missing_ok=True)


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--wallpaper", required=True)
    p.add_argument("--screen", required=True, type=float, nargs=2)
    p.add_argument("--fill", default="crop")
    p.add_argument("--box", required=True, type=float, nargs=4)
    p.add_argument("--radius", type=float, default=20)
    p.add_argument("--scale", type=float, default=1)
    p.add_argument("--out", required=True)
    args = p.parse_args()
    try:
        out = Path(args.out)
        out.parent.mkdir(parents=True, exist_ok=True)
        image = glass(args)
        with tempfile.NamedTemporaryFile("wb", dir=out.parent, delete=False, suffix=".tmp") as stream:
            image.save(stream, format="PNG")
        os.replace(stream.name, out)
        prune(out.parent, 48)
        return 0
    except Exception as error:
        print(str(error), file=sys.stderr, flush=True)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
