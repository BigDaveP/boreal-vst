"""Art for the installers (task 10): the Windows wizard's side and small images, and the icon.

`export.py` writes these as SVG in `<out>/installer/`; `cargo xtask art` rasterises them at 1x into
`installer/assets/`: `.bmp` for the wizard (Inno Setup picks the size that fits the screen's scale,
100 % to 200 %), one multi-size `boreal.ico` (16 to 256), `boreal.icns` for macOS and
`icon-<size>.png` for Linux. Only the project's own drawings: the
enamel plate on dark tolex (wizard) and the logo's icon.
"""
from logo5 import logo_a2
from logo6 import icon6

# Inno Setup 6 sizes (WizardImageFile / WizardSmallImageFile) for 100, 125, 150, 175 and 200 % scaling.
WIZARD_LARGE = [(164, 314), (192, 386), (246, 459), (273, 556), (328, 604)]
WIZARD_SMALL = [(55, 55), (64, 68), (83, 80), (92, 97), (110, 106)]
# 512 and 1024 are for macOS and Linux: an .ico stops at 256.
ICON_SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024]


def f(v):
    return f'{v:.2f}'


def wizard_large(w, h, grain=2.4):
    """The side picture: dark tolex (fine grain, lit from the upper left), a soft aurora glow from the top,
    a vignette, a thin chrome piping near the bottom like an amp's front, and the enamel plate. Drawn in
    164 units of width at every size. `grain` is the tolex's noise frequency (lower at small sizes)."""
    W = 164.0
    H = W * h / w
    g = [f'<rect width="{W}" height="{f(H)}" fill="#0d0e10"/>',
         # ids are prefixed `wz` so they cannot clash with the gear2 / kit definitions
         '<defs><filter id="wzTolex" x="0" y="0" width="100%" height="100%">'
         f'<feTurbulence type="fractalNoise" baseFrequency="{grain}" numOctaves="3" seed="7"/>'
         '<feDiffuseLighting surfaceScale="1.6" lighting-color="#fff"><feDistantLight azimuth="235" elevation="58"/></feDiffuseLighting>'
         '<feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  .22 0 0 0 -.12"/><feComposite in2="SourceGraphic" operator="in"/></filter>'
         '<radialGradient id="wzGlow" cx=".5" cy="0" r=".9"><stop offset="0" stop-color="#3fd0a8" stop-opacity=".28"/>'
         '<stop offset=".6" stop-color="#1b6f6a" stop-opacity=".07"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>'
         '<radialGradient id="wzVig" cx=".5" cy=".42" r=".75"><stop offset=".55" stop-color="#000" stop-opacity="0"/>'
         '<stop offset="1" stop-color="#000" stop-opacity=".55"/></radialGradient></defs>',
         f'<rect width="{W}" height="{f(H)}" fill="#fff" filter="url(#wzTolex)"/>',
         f'<rect width="{W}" height="{f(H * .6)}" fill="url(#wzGlow)"/>',
         f'<rect width="{W}" height="{f(H)}" fill="url(#wzVig)"/>',
         f'<rect x="10" y="{f(H * .86)}" width="{W - 20}" height="1.6" rx=".8" fill="url(#l5Chrome)"/>',
         logo_a2(W / 2, H * .40, 140, 46, 33)]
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
