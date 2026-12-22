"""RAMPART, the second amp: a black head behind a sheet of punched steel.

The holes draw the rampart: a wall of spruces that stays dark against the cold light behind the sheet. The
panel below holds one row of controls: the channel switch, a PRE and a POST for each channel under its lamp,
then the tone knobs, which both channels share.

    python3 tools/art/rampart.py <out dir>      # the mockups: the head on its own, and in the window
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gear
from gear2 import corners, f, handle, jack_nut, jewel, knob, minitoggle, silk, toggle
from textpath import text_path

SHEET_H = 66                    # height of the punched sheet
PITCH, HOLE = 2.7, 1.02         # between holes on a row; radius of an open hole
LIGHT, DARK = (190, 232, 240), (7, 10, 13)
SMALL = .72                     # the two stacked switches, next to a full-size one
NAME_PLATE = (26, 29, 158, 32)  # x, y, w, h in the head: a click there changes the amp
LAMPS = {'RHYTHM': 'var(--aurora-400)', 'LEAD': '#ff5a3d'}      # the colours of FORGE's channels I and III


def _spruces(w):
    """(centre, height, half width) of the trees along a sheet of width w; the same ones every time."""
    rng = random.Random(7)
    trees, x = [], -4.0
    while x < w + 8:
        # low behind the name, on the left, then a wall that climbs and falls
        wall = .36 + .56 * math.exp(-((x / w - .66) / .2) ** 2)
        h = SHEET_H * wall * rng.uniform(.55, 1)
        trees.append((x, h, 3 + h * .19))
        x += rng.uniform(.5, .9) * (8 + h * .32)
    return trees


def _in_tree(x, up, trees):
    """Is the point at x, `up` above the foot of the sheet, inside a spruce?"""
    if up < 9:                                              # the undergrowth
        return True
    for cx, h, half in trees:
        if up < h:
            down = 1 - up / h                               # 0 at the top, 1 at the foot
            tier = (down * h / 8) % 1                       # branches spread, then tuck in, every 8 units
            if abs(x - cx) < half * down * (.45 + .75 * tier) + .7:
                return True
    return False


def sheet(x, y, w, h, on=True):
    """The punched sheet, its light and its trees."""
    g = [f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2" fill="url(#rampartSheet)"/>']
    trees = _spruces(w)
    rows = int((h - 6) / (PITCH * .866))
    for j in range(rows + 1):
        cy = 3 + j * PITCH * .866
        if cy > h - 3:
            break
        i = 0
        while (cx := 4 + (i + (j % 2) * .5) * PITCH) < w - 3:
            i += 1
            up = h - cy
            tree = _in_tree(cx, up, trees)
            # brightest low in the sky, over the highest trees
            k = 0 if tree or not on else (.16 + .84 * math.exp(-((cx / w - .66) / .27) ** 2)) * (1 - .62 * (up / h) ** 1.5)
            color = '#' + ''.join(f'{round(d + (l - d) * k):02x}' for l, d in zip(LIGHT, DARK))
            g.append(f'<circle cx="{f(x + cx)}" cy="{f(y + cy)}" r="{.55 if tree else HOLE}" fill="{color}"/>')
    g.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2" fill="none" stroke="#59616a" stroke-width="1.1"/>')
    return ''.join(g)


def ice_jewel(cx, cy, r, on):
    """The kit's power jewel, cold: the colour of the light behind the sheet."""
    return jewel(cx, cy, r, on).replace('var(--ember-500)', '#bee8f0').replace('url(#jewelOn)', 'url(#rampartJewel)')


def small_toggle(cx, cy, up, label):
    """One of the two stacked switches; `label` names it for the export."""
    return f'<g transform="translate({cx} {f(cy)}) scale({SMALL})">{toggle(0, 0, up)}</g>'


def channel_lamp(cx, cy, name, on):
    c = LAMPS[name]
    return ((f'<circle cx="{f(cx)}" cy="{f(cy)}" r="5" style="fill:{c}" opacity=".6" filter="url(#glow)"/>' if on else '')
            + f'<circle cx="{f(cx)}" cy="{f(cy)}" r="3.2" fill="#050607"/>'
            f'<circle cx="{f(cx)}" cy="{f(cy)}" r="2.3" style="fill:{c if on else "#2a2d31"}"/>')


DEFS = ('<radialGradient id="rampartJewel" cx=".4" cy=".35" r=".7"><stop offset="0" stop-color="#ffffff"/>'
        '<stop offset=".5" stop-color="#bee8f0"/><stop offset="1" stop-color="#4f8d9c"/></radialGradient>'
        '<linearGradient id="rampartSheet" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a3037"/>'
        '<stop offset="1" stop-color="#171b20"/></linearGradient>'
        '<linearGradient id="rampartName" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fbfdfe"/>'
        '<stop offset="1" stop-color="#b9c4cc"/></linearGradient>')


def amp_rampart(x, y, w, h, tag='A', on=True, lead=True):
    """The head, in the place of any other (548 x 180). Returns the drawing and the centre of its input jack,
    which is where FORGE has its own, so the cable does not move when the amp changes."""
    ink = 'var(--ink-100)'
    g = [f'<defs>{DEFS}</defs>',
         f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="7" fill="#131415" filter="url(#tolex)"/></g>',
         handle(x + w / 2, y)]
    fx, fy, fw = x + 12, y + 12, w - 24
    g.append(sheet(fx, fy, fw, SHEET_H, on))
    # the name, on its own plate screwed to the sheet
    nx, ny, nw, nh = x + NAME_PLATE[0], y + NAME_PLATE[1], *NAME_PLATE[2:]
    g.append(f'<g filter="url(#dropsm)"><rect x="{nx}" y="{ny}" width="{nw}" height="{nh}" rx="2" fill="#0c0f12" stroke="#59616a" stroke-width="1"/></g>')
    for sx in (nx + 6, nx + nw - 6):
        g.append(f'<circle cx="{sx}" cy="{ny + nh / 2}" r="2" fill="url(#chrome)"/><path d="M{sx - 1.3} {ny + nh / 2 + .6} l2.6 -1.2" stroke="#24282c" stroke-width=".6"/>')
    g.append(text_path('RAMPART', nx + nw / 2, ny + 22.8, 19.5, 800, 125, anchor='middle', spacing=.05, style='fill:url(#rampartName)'))
    ty = fy + SHEET_H / 2
    g.append(f'<rect x="{x + w - 50}" y="{f(ty - 11)}" width="22" height="22" rx="4" fill="#0b0c0d" stroke="#7a8087"/>'
             + silk(x + w - 39, ty + 5, tag, 13, ink, weight=800))
    # the panel
    px, py, pw = x + 12, fy + SHEET_H + 7, w - 24
    ph = y + h - 10 - py
    g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="2" fill="url(#plateBlack)" stroke="#3a3f46"/>')
    ky = y + h * .44 + 20 + (h * .56 - 30) / 2 + 8           # FORGE's row
    label_y = ky - 22
    g.append(ice_jewel(px + 17, ky, 6, on) + toggle(px + 40, ky, True) + silk(px + 40, label_y, 'POWER', 6, ink))
    g.append(minitoggle(px + 76, ky, lead, label='CHANNEL') + silk(px + 76, label_y, 'LEAD', 6, ink)
             + silk(px + 76, ky + 21, 'RHYTHM', 6, ink))
    knobs = (('PRE', 114, .6, 'RHYTHM PRE'), ('POST', 153, .5, 'RHYTHM POST'), ('PRE', 226, .6, 'LEAD PRE'),
             ('POST', 265, .5, 'LEAD POST'), ('LOW', 312, .5, None), ('MID', 351, .35, None),
             ('HIGH', 390, .65, None), ('RES', 429, .5, None), ('PRES', 468, .5, None))
    for name, kx, v, key in knobs:
        g.append(knob(px + kx, ky, 12.5, v, 'black', tick='var(--ink-200)', label=name, label_color=ink, label_y=label_y,
                      tick_gap=2, key=key))
    for name, sy, up in (('CRUNCH', ky - 8, True), ('BRIGHT', ky + 8, False)):
        g.append(small_toggle(px + 187, sy, up, name))
    g.append(silk(px + 187, label_y, 'CRUNCH', 6, ink) + silk(px + 187, ky + 23, 'BRIGHT', 6, ink))
    # the channels: a rule over their knobs, the lamp and the name in its middle
    for name, x0, x1, lit in (('RHYTHM', 99, 203, not lead), ('LEAD', 211, 280, lead)):
        mid, half = px + (x0 + x1) / 2, 28 if name == 'RHYTHM' else 21
        hy = py + 10
        g.append(f'<path d="M{px + x0} {f(hy + 4)} v-4 H{f(mid - half)} M{f(mid + half)} {f(hy)} H{px + x1} v4" fill="none" stroke="#7d8793" stroke-width=".8"/>')
        g.append(channel_lamp(mid - half + 7, hy, name, lit) + silk(mid + 5, hy + 2.6, name, 7.5, ink, weight=800))
    jx = px + pw - 16
    g.append(f'{jack_nut(jx, ky)}<circle cx="{jx}" cy="{f(ky)}" r="5" fill="url(#chromeLin)"/><circle cx="{jx}" cy="{f(ky)}" r="2.3" fill="#050505"/>')
    g.append(corners(x, y, w, h))
    return ''.join(g), (jx, ky)


def main(out):
    gear.OUTLINE = True
    import board_mockup
    import window3
    from tokens import resolve
    os.makedirs(out, exist_ok=True)
    heads = ''.join(f'<g transform="translate(26 {30 + i * 214})">{amp_rampart(0, 0, 548, 180, "A", lead=lead)[0]}</g>'
                    for i, lead in enumerate((True, False)))
    alone = resolve(f'<svg xmlns="http://www.w3.org/2000/svg" width="600" height="440" viewBox="0 0 600 440">{window3.DEFS}'
                    f'<rect width="600" height="440" style="fill:var(--bg-000)"/>{heads}</svg>\n')
    board_mockup.amp_forge = amp_rampart
    files = {'facade': alone, 'fenetre': board_mockup.window(**board_mockup.STATES['jeu'])}
    for name, svg in files.items():
        with open(os.path.join(out, f'rampart-{name}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(svg)


if __name__ == '__main__':
    main(sys.argv[1])
