"""Builds the DropVid logo masters in brand/logo/ (dependency-free).

The symbol is an uppercase D whose counter is a play button turned down: the D
drops the video in. The wordmark is drawn with the same rounded monoline stroke
as the app's icons; the dot of the i is a small down-pointing triangle.

    python brand/build_logo.py
"""

import math
from pathlib import Path

OUT = Path(__file__).parent / "logo"
TANGERINE = "#FF7A1A"
INK = "#17171A"
WHITE = "#FFFFFF"


def rpoly(pts, r):
    """Polygon with rounded corners (quadratic joins); r per vertex or one value."""
    n = len(pts)
    rs = r if isinstance(r, list) else [r] * n

    def toward(a, b, d):
        dx, dy = b[0] - a[0], b[1] - a[1]
        length = math.hypot(dx, dy)
        return (a[0] + dx / length * d, a[1] + dy / length * d)

    def f(p):
        return f"{p[0]:.2f} {p[1]:.2f}"

    parts = []
    for i in range(n):
        p, v, nx = pts[i - 1], pts[i], pts[(i + 1) % n]
        a, b = toward(v, p, rs[i]), toward(v, nx, rs[i])
        parts.append(("M" if i == 0 else "L") + f" {f(a)} Q {f(v)} {f(b)}")
    return " ".join(parts) + " Z"


def down_triangle(cx, top, width, r):
    h = width * math.sqrt(3) / 2
    return rpoly([(cx - width / 2, top), (cx + width / 2, top), (cx, top + h)], r)


# Symbol on a 256 grid: D outline 46..212 × 40..216, bowl radius 88.
D_OUTER = (
    "M 66 40 H 124 A 88 88 0 0 1 124 216 H 66 "
    "A 20 20 0 0 1 46 196 V 60 A 20 20 0 0 1 66 40 Z"
)
COUNTER = down_triangle(124, 80, 88, 9)
# Small-size cut (≤ 32 px): bigger counter, softer corners, so the cut stays open.
D_OUTER_SMALL = (
    "M 70 40 H 124 A 88 88 0 0 1 124 216 H 70 "
    "A 24 24 0 0 1 46 192 V 64 A 24 24 0 0 1 70 40 Z"
)
COUNTER_SMALL = down_triangle(122, 74, 104, 8)


def symbol_path(small=False):
    outer, counter = (D_OUTER_SMALL, COUNTER_SMALL) if small else (D_OUTER, COUNTER)
    return f"{outer} {counter}"


def svg(body, w, h, title="DropVid"):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" '
        f'width="{w}" height="{h}"><title>{title}</title>{body}</svg>\n'
    )


def symbol(color, small=False):
    return f'<path fill="{color}" fill-rule="evenodd" d="{symbol_path(small)}"/>'


# Wordmark: cap height 112 (72..184), x-height 84 (100..184), stroke 22.
S = 22
H = S / 2


def wordmark(x, color):
    """Returns (svg body, right edge). Strokes are centred on the paths below."""
    strokes, fills = [], []
    # D
    xb = x + H + 10
    strokes.append(f"M {x + H} {72 + H} H {xb} A 45 45 0 0 1 {xb} {184 - H} H {x + H} Z")
    x += 77 + 14
    # r
    strokes.append(f"M {x + H} {100 + H} V {184 - H}")
    strokes.append(f"M {x + H} {142} A 31 31 0 0 1 {x + H + 31} {100 + H} H {x + 50}")
    x += 61 + 11
    # o
    strokes.append(f"M {x + 42} {111} A 31 31 0 1 1 {x + 42} 173 A 31 31 0 1 1 {x + 42} 111 Z")
    x += 84 + 12
    # p
    strokes.append(f"M {x + H} {100 + H} V {220 - H}")
    strokes.append(f"M {x + 42} {111} A 31 31 0 1 1 {x + 42} 173 A 31 31 0 1 1 {x + 42} 111 Z")
    x += 84 + 12
    # V
    strokes.append(f"M {x + H} {72 + H} L {x + H + 38} {184 - H} L {x + H + 76} {72 + H}")
    x += 98 + 15
    # i: stem + triangle dot (echo of the symbol's counter)
    strokes.append(f"M {x + H} {100 + H} V {184 - H}")
    fills.append(down_triangle(x + H, 64, 30, 4))
    x += S + 13
    # d
    strokes.append(f"M {x + 42} {111} A 31 31 0 1 1 {x + 42} 173 A 31 31 0 1 1 {x + 42} 111 Z")
    strokes.append(f"M {x + 73} {72 + H} V {184 - H}")
    x += 84
    body = (
        f'<g fill="none" stroke="{color}" stroke-width="{S}" '
        f'stroke-linecap="round" stroke-linejoin="round">'
        + "".join(f'<path d="{d}"/>' for d in strokes)
        + "</g>"
        + "".join(f'<path fill="{color}" d="{d}"/>' for d in fills)
    )
    return body, x


def write(name, body, w, h):
    (OUT / name).write_text(svg(body, w, h), encoding="utf-8")


def main():
    OUT.mkdir(exist_ok=True)
    # Symbol
    write("dropvid-symbol.svg", symbol(TANGERINE), 256, 256)
    write("dropvid-symbol-ink.svg", symbol(INK), 256, 256)
    write("dropvid-symbol-white.svg", symbol(WHITE), 256, 256)
    write("dropvid-symbol-small.svg", symbol(TANGERINE, small=True), 256, 256)

    # Wordmark alone (origin shifted so it starts at 0)
    wm, right = wordmark(0, INK)
    write("dropvid-wordmark.svg", f'<g transform="translate(0 -40)">{wm}</g>', right, 192)
    wm_w, _ = wordmark(0, WHITE)
    write("dropvid-wordmark-white.svg", f'<g transform="translate(0 -40)">{wm_w}</g>', right, 192)

    # Horizontal lockup: symbol, gap of one counter width (~44), wordmark.
    gap = 266
    for name, mark, text in (
        ("dropvid-horizontal.svg", TANGERINE, INK),
        ("dropvid-horizontal-reversed.svg", TANGERINE, WHITE),
        ("dropvid-horizontal-ink.svg", INK, INK),
        ("dropvid-horizontal-white.svg", WHITE, WHITE),
    ):
        wm, right = wordmark(gap, text)
        write(name, symbol(mark) + wm, right + 20, 256)

    # Stacked lockup: symbol over wordmark, centred.
    wm, right = wordmark(0, INK)
    width = right
    total_w = max(width, 256) + 40
    sx = (total_w - 256) / 2
    wx = (total_w - width) / 2
    for name, mark, text in (
        ("dropvid-stacked.svg", TANGERINE, INK),
        ("dropvid-stacked-reversed.svg", TANGERINE, WHITE),
    ):
        wm, _ = wordmark(0, text)
        body = (
            f'<g transform="translate({sx:.1f} 0)">{symbol(mark)}</g>'
            f'<g transform="translate({wx:.1f} 196)">{wm}</g>'
        )
        write(name, body, round(total_w), 420)

    # App icons: tangerine tile, ink D; the counter shows the tile. Uses the
    # small-size cut so the counter stays open at 16-32 px.
    #   -macos: 824 tile on a 1024 canvas (Apple's icon grid)
    #   default (Windows/Linux): fuller tile, so it isn't tiny in a taskbar
    for name, pad, rx in (
        ("dropvid-app-icon-macos.svg", 100, 185),
        ("dropvid-app-icon.svg", 40, 210),
    ):
        size = 1024 - 2 * pad
        scale = size * 0.42 / 166  # mark width ≈ 42 % of the tile
        tx = 512 - 129 * scale
        ty = 512 - 128 * scale - size * 0.01  # optical lift
        tile = (
            f'<rect x="{pad}" y="{pad}" width="{size}" height="{size}" '
            f'rx="{rx}" fill="{TANGERINE}"/>'
        )
        mark = (
            f'<g transform="translate({tx:.1f} {ty:.1f}) scale({scale:.4f})">'
            f"{symbol(INK, small=True)}</g>"
        )
        write(name, tile + mark, 1024, 1024)

if __name__ == "__main__":
    main()
