"""REGENT, the third amp: a small head in white birch, behind the lacing of a snowshoe.

The box is covered in birch bark and has finger joints where the others have metal corners. The name is cut into
the bark; the grille next to it is laced with rawhide, three ways, as a snowshoe is. The panel holds one row: the
mode switch, the knobs both modes share, the two of the lead mode under its lamp, then the five sliders. Three
knobs pull out (BRIGHT, SHIFT, DEEP): the word under the knob lights up and the knob stands on its shaft.

    python3 tools/art/regent.py <out dir>      # the mockups: the head on its own, and in the window
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gear
from gear2 import eq_sliders, f, handle, jack_nut, knob, minitoggle, silk, toggle
from rampart import DEFS as RAMPART_DEFS
from rampart import channel_lamp, ice_jewel
from textpath import text_path

FRONT_H = 66                    # height of the bark and of the grille above the panel
GRILLE_X = 172                  # where the grille starts, in the front
R = 11.5                        # radius of a knob
LACE, STRAND = 10.4, 2.3        # between two strands that run the same way; width of a strand
NAME = (20, 22, 158, 46)        # x, y, w, h in the head: a click there changes the amp
BARK, CUT = '#dfdfd8', '#1b1f22'


def bark(x, y, w, h, seed, n, scars=0, clear=None):
    """The dashes of birch bark, all level, and a few `scars`, where a branch was. `clear` (x0, y0, x1, y1) is
    kept free for the name."""
    rng = random.Random(seed)
    g, spots = [], []
    while len(spots) < n + scars:
        scar = len(spots) < scars
        length = rng.uniform(20, 34) if scar else rng.choice((3, 4, 5, 7, 9, 14)) * rng.uniform(.7, 1.2)
        lx, ly = x + rng.uniform(0, max(w - length, 1)), y + rng.uniform(2, h - 2)
        if clear and lx + length > clear[0] and lx < clear[2] and clear[1] < ly < clear[3]:
            continue
        spots.append((lx, ly, length))
        t = 2.6 if scar else rng.uniform(.45, .95)
        g.append(f'<path d="M{f(lx)} {f(ly)} q{f(length / 2)} {f(-t)} {f(length)} 0 q{f(-length / 2)} {f(t)} {f(-length)} 0Z" '
                 f'fill="#2b3033" opacity="{.8 if scar else rng.uniform(.35, .8):.2f}"/>')
        if scar:
            g.append(f'<path d="M{f(lx + 3)} {f(ly + 2.4)} q{f(length / 2 - 3)} 1.6 {f(length - 6)} 0" fill="none" stroke="#6d7375" stroke-width=".6"/>')
    return ''.join(g)


def _strands(x, y, w, h):
    """The three families of strands of the lacing: for each, its direction and its lines (a point of each)."""
    cx, cy, reach = x + w / 2, y + h / 2, math.hypot(w, h) / 2 + LACE
    out = []
    for deg, shift in ((90, 0), (210, 0), (330, .5)):       # half a step on the third, so three never meet
        n = (math.cos(math.radians(deg)), math.sin(math.radians(deg)))
        count = int(reach / LACE) + 1
        out.append((n, [(i + shift) * LACE for i in range(-count, count + 1)]))
    return cx, cy, reach, out


def _strand(x0, y0, x1, y1):
    line = f'x1="{f(x0)}" y1="{f(y0)}" x2="{f(x1)}" y2="{f(y1)}"'
    return (f'<line {line} stroke="#0a0c0e" stroke-width="{STRAND + 1.1:.1f}"/><line {line} stroke="#b9b29c" stroke-width="{STRAND}"/>'
            f'<line {line} stroke="#e6e1d0" stroke-width=".7"/>')


def lacing(x, y, w, h):
    """Rawhide laced three ways: each family passes over the next one, and the last over the first."""
    cx, cy, reach, families = _strands(x, y, w, h)
    g = []
    for (nx, ny), lines in families:
        for d in lines:
            px, py = cx + nx * d, cy + ny * d
            g.append(_strand(px + ny * reach, py - nx * reach, px - ny * reach, py + nx * reach))
    # the first family again, where it crosses the last
    (a, la), _, (c, lc) = families
    det = a[0] * c[1] - a[1] * c[0]
    for da in la:
        for dc in lc:
            qx, qy = cx + (da * c[1] - dc * a[1]) / det, cy + (dc * a[0] - da * c[0]) / det
            if x - 4 < qx < x + w + 4 and y - 4 < qy < y + h + 4:
                g.append(_strand(qx + a[1] * 2.6, qy - a[0] * 2.6, qx - a[1] * 2.6, qy + a[0] * 2.6))
    return ''.join(g)


def grille(x, y, w, h, on=True):
    glow = f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="url(#regentGlow)"/>' if on else ''
    return (f'<clipPath id="regentGrille"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="9"/></clipPath>'
            f'<g clip-path="url(#regentGrille)"><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#0b0f13"/>{glow}{lacing(x, y, w, h)}'
            f'<rect x="{x}" y="{y}" width="{w}" height="16" fill="url(#regentShade)"/></g>'
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="9" fill="none" stroke="#15191c" stroke-width="2"/>'
            f'<rect x="{x - 1.6}" y="{y - 1.6}" width="{w + 3.2}" height="{f(h + 3.2)}" rx="10.4" fill="none" stroke="#fff" stroke-opacity=".55" stroke-width=".8"/>')


def joints(x, y, w, h):
    """Finger joints down both sides, end grain and long grain in turn."""
    g, n = [], 9
    step = (h - 14) / n
    for side in (x, x + w - 9):
        for i in range(0, n, 2):
            g.append(f'<rect x="{f(side)}" y="{f(y + 7 + i * step)}" width="9" height="{f(step)}" fill="#c3beae"/>'
                     f'<path d="M{f(side + 2)} {f(y + 9 + i * step)} v{f(step - 4)} m2.5 0 v{f(4 - step)} m2.5 0 v{f(step - 4)}" stroke="#a8a292" stroke-width=".5" fill="none"/>'
                     f'<rect x="{f(side)}" y="{f(y + 7 + i * step)}" width="9" height="{f(step)}" fill="none" stroke="#85806f" stroke-width=".6"/>')
    return ''.join(g)


def pull_word(cx, cy, word, out):
    """The word under a knob that pulls: dim, or lit when the knob is out."""
    return silk(cx, cy, word, 6, '#bee8f0' if out else 'var(--ink-300)', weight=800)


def pulled(cx, cy, r):
    """The shaft and the wider shadow of a knob that is out."""
    return (f'<circle cx="{f(cx)}" cy="{f(cy + 3)}" r="{f(r + 2.5)}" fill="#000" opacity=".55" filter="url(#glow)"/>'
            f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r + 1.6)}" fill="none" stroke="url(#chromeLin)" stroke-width="1.8"/>')


DEFS = ('<radialGradient id="regentGlow" cx=".55" cy="1" r=".75"><stop offset="0" stop-color="#5f98a6" stop-opacity=".75"/>'
        '<stop offset="1" stop-color="#1b2c34" stop-opacity="0"/></radialGradient>'
        '<linearGradient id="regentShade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity=".6"/>'
        '<stop offset="1" stop-color="#000" stop-opacity="0"/></linearGradient>'
        '<linearGradient id="regentBark" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#eeeee9"/>'
        f'<stop offset=".5" stop-color="{BARK}"/><stop offset="1" stop-color="#b7b9b4"/></linearGradient>')

# name, x in the panel, position, name for the export, word of the pull switch
KNOBS = (('VOLUME', 113, .7, None, 'BRIGHT'), ('TREBLE', 151, .7, None, 'SHIFT'), ('BASS', 189, .2, None, None),
         ('MIDDLE', 227, .4, None, None), ('MASTER', 265, .4, None, 'DEEP'), ('DRIVE', 311, .65, 'LEAD DRIVE', None),
         ('MASTER', 349, .5, 'LEAD MASTER', None), ('PRES', 391, .5, None, None))
SLIDERS = (.71, .5, .29, .6, .71)


def amp_regent(x, y, w, h, tag='A', on=True, lead=True, out=()):
    """The head, in the place of any other (548 x 180); `out` names the knobs that are pulled. Returns the drawing
    and the centre of its input jack, which is where FORGE has its own."""
    ink = 'var(--ink-100)'
    g = [f'<defs>{RAMPART_DEFS}{DEFS}</defs>',
         f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="4" fill="url(#regentBark)"/></g>',
         handle(x + w / 2, y), bark(x + 10, y, w - 20, 11, 3, 34), bark(x + 10, y + h - 10, w - 20, 10, 5, 30),
         bark(x + 11, y + 11, GRILLE_X - 16, FRONT_H + 4, 11, 40, scars=5,
              clear=(x + 16, y + 26, x + 146, y + 56)), joints(x, y, w, h)]
    fx, fy, fw = x + 12, y + 12, w - 24
    g.append(grille(fx + GRILLE_X - 12, fy, fw - GRILLE_X + 12, FRONT_H, on))
    # the name, cut into the bark: dark, with light on the lower edge of the cut
    for dy, style in ((.9, 'fill:#ffffff'), (0, f'fill:{CUT}')):
        g.append(text_path('REGENT', fx + 8, fy + 41 + dy, 27, 800, 100, anchor='start', spacing=.03, style=style))
    g.append(f'<rect x="{x + w - 50}" y="{f(fy + FRONT_H / 2 - 11)}" width="22" height="22" rx="4" fill="#0b0c0d" stroke="#7a8087"/>'
             + silk(x + w - 39, fy + FRONT_H / 2 + 5, tag, 13, ink, weight=800))
    # the panel
    px, py, pw = x + 12, fy + FRONT_H + 7, w - 24
    ph = y + h - 10 - py
    g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="3" fill="url(#plateBlack)" stroke="#15191c" stroke-width="1.4"/>')
    ky = y + h * .44 + 20 + (h * .56 - 30) / 2 + 8           # FORGE's row
    label_y, under = ky - 22, ky + 24
    g.append(ice_jewel(px + 17, ky, 6, on) + toggle(px + 40, ky, True) + silk(px + 40, label_y, 'POWER', 6, ink))
    g.append(minitoggle(px + 76, ky, lead, label='MODE') + silk(px + 76, label_y, 'LEAD', 6, ink)
             + silk(px + 76, under, 'RHYTHM', 6, ink))
    for name, kx, v, key, word in KNOBS:
        if word in out:
            g.append(pulled(px + kx, ky, R))
        g.append(knob(px + kx, ky, R, v, 'cream', tick='var(--ink-200)', label=name, label_color=ink, label_y=label_y,
                      tick_gap=2, key=key, label_size=6))
        if word:
            g.append(pull_word(px + kx, under, word, word in out))
    # the lead mode's two knobs: a rule over them, its lamp and name in the middle
    x0, x1, mid, hy = px + 294, px + 366, px + 330, py + 10
    g.append(f'<path d="M{x0} {f(hy + 4)} v-4 H{f(mid - 21)} M{f(mid + 21)} {f(hy)} H{x1} v4" fill="none" stroke="#7d8793" stroke-width=".8"/>')
    g.append(channel_lamp(mid - 14, hy, 'LEAD', lead) + silk(mid + 5, hy + 2.6, 'LEAD', 7.5, ink, weight=800))
    g.append(minitoggle(px + 421, ky, True, label='EQ') + silk(px + 421, label_y, 'EQ', 6, ink))
    g.append(eq_sliders(px + 441, py + 14, SLIDERS, ph - 28))
    jx = px + pw - 16
    g.append(f'{jack_nut(jx, ky)}<circle cx="{jx}" cy="{f(ky)}" r="5" fill="url(#chromeLin)"/><circle cx="{jx}" cy="{f(ky)}" r="2.3" fill="#050505"/>')
    return ''.join(g), (jx, ky)


def main(out):
    gear.OUTLINE = True
    import board_mockup
    import window3
    from tokens import resolve
    os.makedirs(out, exist_ok=True)
    states = ({'lead': True}, {'lead': False, 'out': ('BRIGHT', 'DEEP')})
    heads = ''.join(f'<g transform="translate(26 {30 + i * 214})">{amp_regent(0, 0, 548, 180, "A", **s)[0]}</g>'
                    for i, s in enumerate(states))
    alone = resolve(f'<svg xmlns="http://www.w3.org/2000/svg" width="600" height="440" viewBox="0 0 600 440">{window3.DEFS}'
                    f'<rect width="600" height="440" style="fill:var(--bg-000)"/>{heads}</svg>\n')
    board_mockup.amp_forge = amp_regent
    files = {'facade': alone, 'fenetre': board_mockup.window(**board_mockup.STATES['jeu'])}
    for name, svg in files.items():
        with open(os.path.join(out, f'regent-{name}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(svg)


if __name__ == '__main__':
    main(sys.argv[1])
