"""SOVEREIGN, the fourth amp: a British head in dark spruce green, behind a woven arrow sash.

The grille cloth is a *ceinture fléchée*, the finger-woven wool sash worn over winter coats: arrowheads run from both
ends towards the name, which is woven into a plain field in the middle. The control panel is brushed pewter, with
black knobs. One row: lamp, power, standby, the six knobs, and two jacks. The guitar's cable sits in the input that
plays; a click on the other one moves it there.

    python3 tools/art/sovereign.py <out dir>      # the mockups: the head on its own, and in the window
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gear
from gear2 import corners, f, handle, jack_nut, knob, silk, toggle
from rampart import DEFS as RAMPART_DEFS
from rampart import ice_jewel
from textpath import text_path

CLOTH_H = 75                    # height of the sash above the panel
R = 12.5                        # radius of a knob
STITCH = (1.5, 1.5)             # one stitch of the weave
FIELD = 97                      # half width of the plain field, at the edges of the sash
NAME = (177, 28, 194, 43)       # x, y, w, h in the head: a click there changes the amp
JACKS = (('II', 484), ('I', 520))  # x of the inputs, in the head; I is where FORGE has its own
INK = '#11171a'
WOOL = {'night': '#12202c', 'spruce': '#1f463f', 'berry': '#7a2433', 'ice': '#7ea6ae', 'cream': '#d8d2be'}
# the threads from one arrowhead to the next: colour and width, in stitches
THREADS = (('berry', 12), ('cream', 1), ('night', 5), ('ice', 2), ('night', 3), ('spruce', 10), ('cream', 1),
           ('night', 4), ('berry', 4), ('ice', 1), ('night', 4))
PERIOD = sum(n for _, n in THREADS)


def _thread(d):
    d %= PERIOD
    for name, n in THREADS:
        if d < n:
            return name
        d -= n
    raise AssertionError


def sash(x, y, w, h):
    """The weave, stitch by stitch, mirrored left and right; one path per colour of wool."""
    sw, sh = STITCH
    cols, rows = round(w / sw), round(h / sh)
    runs = {name: [] for name in WOOL}
    for r in range(rows):
        off = abs(r - (rows - 1) / 2)                       # from the middle line
        flame = (0, 1, 2, 3, 2, 1)[int(off) % 6]            # the notched edge of every arrow
        start, last = 0, None
        for c in range(cols + 1):
            name = None
            if c < cols:
                mid = abs(c - (cols - 1) / 2)               # from the name
                tip = mid + off * .9 + flame * 1.6
                field = FIELD / sw + 14
                name = 'night' if tip < field else _thread(int(tip - field))
            if name != last:
                if last:
                    runs[last].append(f'M{f(x + start * sw)} {f(y + r * sh)}h{f((c - start) * sw)}v{sh}h{f((start - c) * sw)}z')
                start, last = c, name
    return ''.join(f'<path d="{"".join(d)}" fill="{WOOL[n]}"/>' for n, d in runs.items() if d)


def cloth(x, y, w, h):
    return (f'<clipPath id="sovereignCloth"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="3"/></clipPath>'
            f'<g clip-path="url(#sovereignCloth)">{sash(x, y, w, h)}'
            + ''.join(text_path('SOVEREIGN', x + w / 2, y + h / 2 + 8.6 + dy, 24, 800, 108, anchor='middle', spacing=.035, style=s)
                      for dy, s in ((1.1, 'fill:#050a0e'), (0, 'fill:#e6e1cf')))
            + f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="url(#sovereignWeave)"/>'
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="url(#sovereignShade)"/></g>'
            f'<rect x="{x - 1.5}" y="{y - 1.5}" width="{w + 3}" height="{h + 3}" rx="4.5" fill="none" stroke="url(#sovereignPewter)" stroke-width="2.4"/>'
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="3" fill="none" stroke="#04080a" stroke-width=".9"/>')


DEFS = ('<pattern id="sovereignWeave" width="3" height="3" patternUnits="userSpaceOnUse">'
        '<path d="M0 1.5h3M0 3h3" stroke="#000" stroke-opacity=".3" stroke-width=".35"/>'
        '<path d="M.2 1.4l1.1-1.3M1.7 1.4l1.1-1.3M.2 1.6l1.1 1.3M1.7 1.6l1.1 1.3" stroke="#000" stroke-opacity=".3" stroke-width=".38"/>'
        '<path d="M.7 1.4l.9-1.1M2.2 1.4l.8-1.1M.7 1.6l.9 1.1M2.2 1.6l.8 1.1" stroke="#fff" stroke-opacity=".15" stroke-width=".28"/></pattern>'
        '<linearGradient id="sovereignShade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity=".5"/>'
        '<stop offset=".22" stop-color="#000" stop-opacity=".06"/><stop offset=".8" stop-color="#000" stop-opacity=".04"/>'
        '<stop offset="1" stop-color="#000" stop-opacity=".3"/></linearGradient>'
        '<linearGradient id="sovereignPewter" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#c3cbcd"/>'
        '<stop offset=".5" stop-color="#a3adb0"/><stop offset="1" stop-color="#7f898d"/></linearGradient>')

# name, x in the panel, position
KNOBS = (('PRESENCE', 157, .5), ('BASS', 207, .5), ('MIDDLE', 257, .6), ('TREBLE', 307, .6), ('MASTER', 357, .5), ('GAIN', 407, .7))


def amp_sovereign(x, y, w, h, tag='A', on=True, high=True):
    """The head, in the place of any other (548 x 180). Returns the drawing and the centre of the jack that plays;
    input I is where FORGE has its own."""
    g = [f'<defs>{RAMPART_DEFS}{DEFS}</defs>',
         f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="7" fill="#12231f" filter="url(#tolex)"/></g>',
         handle(x + w / 2, y)]
    fx, fy, fw = x + 12, y + 12, w - 24
    g.append(cloth(fx, fy, fw, CLOTH_H))
    g.append(f'<rect x="{x + w - 50}" y="{f(fy + CLOTH_H / 2 - 11)}" width="22" height="22" rx="4" fill="#0b0c0d" stroke="#7a8087"/>'
             + silk(x + w - 39, fy + CLOTH_H / 2 + 5, tag, 13, 'var(--ink-100)', weight=800))
    # the panel
    px, py, pw = x + 12, fy + CLOTH_H + 7, w - 24
    ph = y + h - 10 - py
    g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="2" fill="url(#sovereignPewter)" filter="url(#brushed)"/>'
             f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="2" fill="none" stroke="#4d565a"/>')
    ky = y + h * .44 + 20 + (h * .56 - 30) / 2 + 8           # FORGE's row
    label_y = ky - 23
    g.append(ice_jewel(px + 20, ky, 6, on))
    for name, tx in (('POWER', 52), ('STANDBY', 97)):
        g.append(toggle(px + tx, ky, True) + silk(px + tx, label_y, name, 6.5, INK))
    for name, kx, v in KNOBS:
        g.append(knob(px + kx, ky, R, v, 'black', tick=INK, label=name, label_color=INK, label_y=label_y, tick_gap=2, label_size=7))
    jacks = {name: x + at for name, at in JACKS}
    for name, jx in jacks.items():
        g.append(f'{jack_nut(jx, ky)}<circle cx="{jx}" cy="{f(ky)}" r="5" fill="url(#chromeLin)"/><circle cx="{jx}" cy="{f(ky)}" r="2.3" fill="#050505"/>'
                 + silk(jx, label_y, name, 7.5, INK, weight=800))
    (_, x0), (_, x1) = JACKS
    mid, hy = x + (x0 + x1) / 2, py + 11
    g.append(f'<path d="M{x + x0 - 9} {f(hy + 4)} v-4 H{f(mid - 21)} M{f(mid + 21)} {f(hy)} H{x + x1 + 9} v4" fill="none" stroke="{INK}" stroke-width=".8"/>'
             + silk(mid, hy + 2.4, 'INPUTS', 6.5, INK))
    g.append(corners(x, y, w, h))
    return ''.join(g), (jacks['I' if high else 'II'], ky)


def main(out):
    gear.OUTLINE = True
    import board_mockup
    import window3
    from tokens import resolve
    os.makedirs(out, exist_ok=True)
    head = amp_sovereign(0, 0, 548, 180, "A")[0]
    alone = resolve(f'<svg xmlns="http://www.w3.org/2000/svg" width="600" height="240" viewBox="0 0 600 240">{window3.DEFS}'
                    f'<rect width="600" height="240" style="fill:var(--bg-000)"/><g transform="translate(26 34)">{head}</g></svg>\n')
    board_mockup.amp_forge = amp_sovereign
    files = {'facade': alone, 'fenetre': board_mockup.window(**board_mockup.STATES['jeu'])}
    for name, svg in files.items():
        with open(os.path.join(out, f'sovereign-{name}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(svg)


if __name__ == '__main__':
    main(sys.argv[1])
