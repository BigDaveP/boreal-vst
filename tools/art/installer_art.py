"""Art for the Windows installer (task 10): the wizard's side and small images and the icon.

`export.py` writes these as SVG in `<out>/installer/`; `cargo xtask art` rasterises them at 1x into
`installer/assets/`: `.bmp` for the wizard (Inno Setup picks the size that fits the screen's scale,
100 % to 200 %) and one multi-size `boreal.ico` (16 to 256). Only the project's own drawings: the
enamel plate and the spruce on the night sky.
"""
import random

from logo5 import logo_a2, spruce_glyph, WIRE
from logo6 import icon6
from spruce2 import spruce_real

# Inno Setup 6 sizes (WizardImageFile / WizardSmallImageFile) for 100, 125, 150, 175 and 200 % scaling.
WIZARD_LARGE = [(164, 314), (192, 386), (246, 459), (273, 556), (328, 604)]
WIZARD_SMALL = [(55, 55), (64, 68), (83, 80), (92, 97), (110, 106)]
ICON_SIZES = [16, 24, 32, 48, 64, 128, 256]


def f(v):
    return f'{v:.2f}'


def wizard_large(w, h):
    """The side picture: the night sky with an aurora ribbon and stars, the enamel plate at the top, a
    ridge of spruces and the cream spruce in front. Drawn in 164 units of width at every size."""
    W = 164.0
    H = W * h / w
    g = [f'<rect width="{W}" height="{f(H)}" fill="url(#l5Sky)"/>']
    # aurora: two ribbons across the middle of the picture
    for y0, k, op in ((H * 0.40, 1.0, 0.85), (H * 0.47, 0.7, 0.45)):
        g.append(f'<path d="M0 {f(y0 + 20 * k)} C{f(W * .3)} {f(y0 - 26 * k)} {f(W * .6)} {f(y0 + 34 * k)} {f(W)} {f(y0 - 18 * k)} '
                 f'L{W} {f(y0 + 2 * k)} C{f(W * .6)} {f(y0 + 56 * k)} {f(W * .3)} {f(y0 + 6 * k)} 0 {f(y0 + 40 * k)}Z" '
                 f'fill="url(#l5Aur2)" opacity="{op}"/>')
    rnd = random.Random(4)
    for _ in range(26):
        g.append(f'<circle cx="{f(rnd.uniform(4, W - 4))}" cy="{f(rnd.uniform(H * 0.22, H * 0.62))}" '
                 f'r="{f(rnd.uniform(0.35, 0.8))}" fill="#e9dfc8" opacity="{f(rnd.uniform(0.35, 0.85))}"/>')
    # a ridge of far spruces, then the ground
    hy = H * 0.80
    rnd = random.Random(9)
    x = -6.0
    ridge = []
    while x < W + 6:
        ridge += spruce_glyph(x, hy + 2, rnd.uniform(16, 34), 3, 0.6)
        x += rnd.uniform(9, 15)
    g.append('<g fill="#05070a">' + ''.join(f'<path d="{p}"/>' for p in ridge) + '</g>')
    g.append(f'<rect x="0" y="{f(hy)}" width="{W}" height="{f(H - hy)}" fill="#05070a"/>'
             f'<line x1="0" y1="{f(hy)}" x2="{W}" y2="{f(hy)}" stroke="{WIRE}" stroke-width=".7"/>')
    th = H * 0.36
    g.append(f'<path d="{spruce_real(W / 2, hy + 12, th, seed=11, w_ratio=0.62, detail=1.0)}" style="fill:var(--gear-cream)"/>')
    g.append(f'<rect x="0" y="{f(hy + 10)}" width="{W}" height="{f(H - hy)}" fill="#05070a"/>')
    # the plate, near the top
    g.append(logo_a2(W / 2, 40, 140, 46, 33))
    return f'<g>{"".join(g)}</g>', (0, 0, W, H)


def wizard_small(w, h):
    """The small picture (top right of the inner pages): the icon on white."""
    W = 55.0
    H = W * h / w
    return (f'<rect width="{W}" height="{f(H)}" fill="#fff"/>' + icon6(W / 2, H / 2 - 0.5, 48, 'w'), (0, 0, W, H))


def icon(s):
    """The logo's icon on a transparent square of s pixels."""
    d = s * 0.94
    return icon6(s / 2, s / 2 - s * 0.015, d, f'k{s}'), (0, 0, s, s)


def layers():
    """(file name without extension, pixel width, pixel height, body, view box) for every image."""
    out = []
    for w, h in WIZARD_LARGE:
        body, view = wizard_large(w, h)
        out.append((f'wizard-large-{w}x{h}', w, h, body, view))
    for w, h in WIZARD_SMALL:
        body, view = wizard_small(w, h)
        out.append((f'wizard-small-{w}x{h}', w, h, body, view))
    for s in ICON_SIZES:
        body, view = icon(s)
        out.append((f'icon-{s}', s, s, body, view))
    return out
