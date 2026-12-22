"""Mockups of the pedal browser: python3 tools/art/browser_mockup.py <out dir>.

Under the rig: the categories on the left, the pedals on shelves, and the chosen one close up on the right,
already heard in its place on the board.
fuzz:  one category out of twenty, in a collection of a hundred pedals.
tout:  the first twelve pedals.

The pedals called "Exemple" do not exist: they stand for those to come, as do the counts.
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import board_mockup as bm
from case_mockup import face_at, stand_in, star
from gear2 import f
from picker_mockup import H, INK, SOFT, W, box, button, frame, pedal, pointer, run, text
from textpath import text_width

def tn1_alone():
    """The tuner without the plug its face carries on the board."""
    face = tn1_face()
    face.svg = f'<svg width="{face.w}" height="{face.h}" viewBox="0 0 {face.w} {face.h}">{face.svg}</svg>'
    return face


tn1_face = bm.FACES['tn1']
bm.FACES['tn1'] = tn1_alone

TOP, NAV, DETAIL = 236, 206, 286           # the panel's top, the widths of its left and right columns
GRID_X, GRID_W = NAV, W - NAV - DETAIL
HEAD = 58
GW, GH = 30, 14                            # a category's drawing


def curve(fn, n=60):
    """fn: 0..1 -> -1..1, drawn across the glyph's box."""
    pts = [(GW * i / n, GH / 2 - fn(i / n) * GH / 2) for i in range(n + 1)]
    return 'M' + ' L'.join(f'{x:.1f} {y:.1f}' for x, y in pts)


def bars(xs, heights):
    return ' '.join(f'M{x:.1f} {GH / 2 + h * GH / 2:.1f} V{GH / 2 - h * GH / 2:.1f}' for x, h in zip(xs, heights))


sin = lambda t, k: math.sin(2 * math.pi * k * t)
clip = lambda v, m: max(-m, min(m, v))
# What each kind of pedal does to the sound: a wave, a curve of tone or of time.
GLYPHS = {
    'Accordeur': [f'M0 {GH} H{GW}', f'M{GW / 2} {GH} V0', f'M6 {GH} V9 M{GW - 6} {GH} V9'],
    'Noise gate': [curve(lambda t: sin(t, 5) * (1 if .25 < t < .75 else 0), 90)],
    'Compresseur': [f'M0 {GH} L15 4 L{GW} 1'],
    'Égaliseur': [bars([3, 11, 19, 27], [1] * 4), 'M0.5 4 h5 M8.5 9 h5 M16.5 6 h5 M24.5 10.5 h5'],
    'Boost': [curve(lambda t: sin(t, 2) * (.25 + .75 * t))],
    'Overdrive': [curve(lambda t: math.tanh(1.9 * sin(t, 2)) / math.tanh(1.9) * .95)],
    'Distorsion': [curve(lambda t: clip(2.6 * sin(t, 2), .9), 90)],
    'Fuzz': [curve(lambda t: .9 if sin(t, 2) > .12 else -.55 - .35 * sin(t, 2) ** 2, 160)],
    'Wah': [curve(lambda t: 1.9 * math.exp(-((t - .52) / .13) ** 2) - .9)],
    'Filtre': [curve(lambda t: .75 - 1.7 / (1 + math.exp(-(t - .66) * 18)))],
    'Octaver': [curve(lambda t: .9 * sin(t, 1)), curve(lambda t: .45 * sin(t, 2))],
    'Transposeur': [curve(lambda t: .9 * math.sin(2 * math.pi * (1 * t + 2.2 * t * t)), 90)],
    'Harmoniseur': [curve(lambda t: .55 + .4 * sin(t, 2)), curve(lambda t: -.55 + .4 * sin(t, 2))],
    'Chorus': [curve(lambda t: .8 * sin(t, 1.5)), curve(lambda t: .8 * sin(t - .09, 1.5))],
    'Phaser': [curve(lambda t: .8 - 1.7 * math.exp(-((t - .3) / .07) ** 2) - 1.7 * math.exp(-((t - .7) / .07) ** 2), 90)],
    'Flanger': [curve(lambda t: 1.9 * abs(math.cos(math.pi * 4 * t)) ** .6 - .95, 120)],
    'Trémolo': [curve(lambda t: sin(t, 9) * abs(sin(t, 1)), 160)],
    'Vibrato': [curve(lambda t: .8 * math.sin(2 * math.pi * (4 * t + .35 * sin(t, 1.5))), 120)],
    'Delay': [bars([2, 9, 16, 23, 29], [1, .68, .44, .27, .15])],
    'Reverb': [bars([1 + 2.8 * i for i in range(11)], [1, .55, .8, .62, .5, .52, .36, .3, .24, .16, .1])],
}
GROUPS = [['Accordeur', 'Noise gate', 'Compresseur', 'Égaliseur'], ['Boost', 'Overdrive', 'Distorsion', 'Fuzz'],
          ['Wah', 'Filtre', 'Octaver', 'Transposeur', 'Harmoniseur'], ['Chorus', 'Phaser', 'Flanger', 'Trémolo', 'Vibrato'], ['Delay', 'Reverb']]
COUNTS = dict(zip([n for g in GROUPS for n in g], [2, 4, 5, 4, 5, 9, 8, 13, 4, 5, 4, 2, 3, 7, 5, 4, 3, 2, 6, 5]))

DEFS = '''<linearGradient id="wall" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0c1016"/><stop offset=".62" stop-color="#171d26"/><stop offset="1" stop-color="#1c232d"/></linearGradient>
<linearGradient id="plank" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#39424e"/><stop offset=".14" stop-color="#252c36"/><stop offset="1" stop-color="#12161c"/></linearGradient>
<radialGradient id="spot" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="#ffd9ae" stop-opacity=".26"/><stop offset=".55" stop-color="#ffb266" stop-opacity=".08"/><stop offset="1" stop-color="#ffb266" stop-opacity="0"/></radialGradient>
<filter id="contact" x="-30%" y="-200%" width="160%" height="500%"><feGaussianBlur stdDeviation="5 2.6"/></filter>
<clipPath id="grid"><rect x="''' + f'{GRID_X}" y="{TOP + HEAD}" width="{GRID_W}" height="{H - TOP - HEAD}"/></clipPath>'


def nav(groups, active, counts):
    """The categories, kin together; a drawing, a name, how many pedals."""
    g = [f'<rect x="0" y="{TOP}" width="{NAV}" height="{H - TOP}" style="fill:var(--bg-100)"/>']
    rows = sum(len(x) for x in groups) + 2
    step, gap = min(28, (H - TOP - 24 - 11 * len(groups)) / rows), 11
    y = TOP + 13
    total = sum(counts[n] for x in groups for n in x)
    for group in [['Toutes', 'Favorites']] + groups:
        for name in group:
            on = name == active
            color = INK if on else SOFT
            if on:
                g.append(f'<rect x="10" y="{f(y)}" width="{NAV - 20}" height="{f(step)}" rx="4" style="fill:var(--bg-400)"/>')
            mid = y + step / 2
            if name in GLYPHS:
                g.append(f'<g transform="translate(22 {f(mid - GH / 2)})" fill="none" style="stroke:{"var(--ember-500)" if on else "var(--ink-300)"}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">'
                         + ''.join(f'<path d="{d}"/>' for d in GLYPHS[name]) + '</g>')
            elif name == 'Favorites':
                g.append(star(37, mid, 7, False).replace('stroke:' + INK, 'stroke:var(--ink-300)'))
            else:
                g.append(''.join(f'<rect x="{x}" y="{f(mid + dy)}" width="5" height="5" rx="1" fill="none" style="stroke:var(--ink-300)" stroke-width="1.4"/>' for x in (30, 39) for dy in (-7, 2)))
            n = {'Toutes': total, 'Favorites': 6 if total > 20 else 2}.get(name, counts.get(name))
            g.append(text(66, mid + 5, name, 14, color, 700 if on else 500) + (text(NAV - 22, mid + 5, str(n), 13, color, 500, 'end') if total > 20 else ''))
            y += step
        y += gap
    return ''.join(g)


def header(title, sort):
    x, y = GRID_X + 24, TOP + 37
    sx = GRID_X + GRID_W - 264
    return (f'<rect x="{GRID_X}" y="{TOP}" width="{GRID_W}" height="{HEAD}" style="fill:var(--bg-100)"/>'
            + text(x, y, title, 22, INK, 700)
            + text(sx - 34, y - 2, sort, 14, SOFT, 500, 'end') + f'<path d="M{sx - 27} {y - 9} l4.5 5 l4.5 -5" fill="none" style="stroke:{SOFT}" stroke-width="1.6"/>'
            + f'<rect x="{sx}" y="{TOP + 13}" width="240" height="32" rx="4" style="fill:var(--bg-000);stroke:var(--line-control)"/>'
              f'<circle cx="{sx + 17}" cy="{TOP + 28}" r="5" fill="none" style="stroke:{SOFT}" stroke-width="1.6"/><path d="M{sx + 21} {TOP + 32} l4 4" style="stroke:{SOFT}" stroke-width="1.6"/>'
            + text(sx + 33, TOP + 34, 'Chercher une pédale', 14, SOFT, 500))


def shelves(items, chosen, w, columns=5, in_use=()):
    """items: (pedal or face, name, starred). Each stands on its shelf, its name on the shelf's edge. The
    pedals already on the board (`in_use`) are dimmed and ticked: there is one of each."""
    step, tall, plank = (GRID_W - 24) / columns, w * 778 / 440, 40
    pitch, g = tall + plank + 21, []
    for r in range(math.ceil(H / pitch)):
        y0 = TOP + HEAD + r * pitch
        floor = y0 + 21 + tall
        g.append(f'<rect x="{GRID_X}" y="{f(y0)}" width="{GRID_W}" height="{f(pitch - plank)}" fill="url(#wall)"/>'
                 f'<rect x="{GRID_X}" y="{f(floor - 5)}" width="{GRID_W}" height="9" fill="#2a323d"/>'
                 f'<rect x="{GRID_X}" y="{f(floor + 4)}" width="{GRID_W}" height="{plank - 4}" fill="url(#plank)"/>')
        for k, (what, name, starred) in enumerate(items[r * columns:(r + 1) * columns]):
            cx, on = GRID_X + 12 + step * (k + .5), name == chosen
            pw, ph = box(what, w) if isinstance(what, str) else (w, tall)
            if on:
                g.append(f'<ellipse cx="{f(cx)}" cy="{f(floor - tall / 2)}" rx="{f(step * .78)}" ry="{f(tall * .72)}" fill="url(#spot)"/>')
            g.append(f'<ellipse cx="{f(cx + 2)}" cy="{f(floor + .5)}" rx="{f(pw / 2 + 3)}" ry="4.5" fill="#000" fill-opacity=".8" filter="url(#contact)"/>')
            used = what in in_use if isinstance(what, str) else False
            drawing = pedal(what, cx, floor - ph / 2, w) if isinstance(what, str) else face_at(what, cx, floor - ph / 2, w)
            g.append(f'<g opacity=".38">{drawing}</g>' if used else drawing)
            g.append(text(cx, floor + 27, name, 14, INK if on else SOFT, 700 if on else 500, 'middle'))
            if used:
                tx = cx - text_width(name, 14, 500, 100) / 2 - 16
                g.append(f'<path d="M{f(tx)} {f(floor + 22)} l3.5 3.5 l6 -7" fill="none" style="stroke:var(--ember-300)" stroke-width="1.9"/>')
            if starred:
                g.append(star(cx - pw / 2 + 2, floor - ph - 3, 7))
    return f'<g clip-path="url(#grid)">{"".join(g)}</g>'


def detail(name, title, kind, lines, place):
    """The chosen pedal, close up. It is already in the rig, so it is heard before it is kept."""
    x, cx, w = W - DETAIL, W - DETAIL / 2, 158
    ph = w * 778 / 440
    y = TOP + 24
    g = [f'<rect x="{x}" y="{TOP}" width="{DETAIL}" height="{H - TOP}" style="fill:var(--bg-100)"/>',
         f'<ellipse cx="{cx}" cy="{y + ph / 2}" rx="142" ry="178" fill="url(#spot)"/>', pedal(name, cx, y + ph / 2, w)]
    g.append(f'<path d="M{W - 30} {TOP + 18} l12 12 m0 -12 l-12 12" style="stroke:{SOFT}" stroke-width="1.8"/>')
    ty = y + ph + 44
    g += [text(x + 26, ty, title, 24, INK, 800, width=112), star(W - 38, ty - 8, 9, False).replace('stroke:' + INK, f'stroke:{SOFT}'), text(x + 26, ty + 23, kind, 15, SOFT, 500)]
    g += [text(x + 26, ty + 54 + 20 * k, line, 15, INK, 500) for k, line in enumerate(lines)]
    # with and without, then keep
    by = H - 118
    half = (DETAIL - 52) / 2
    g.append(f'<rect x="{x + 26}" y="{by}" width="{DETAIL - 52}" height="38" rx="5" style="fill:var(--bg-000);stroke:var(--line-control)"/>'
             f'<rect x="{x + 29}" y="{by + 3}" width="{half - 3}" height="32" rx="3" style="fill:var(--bg-400)"/>'
             + text(x + 26 + half / 2, by + 24.5, 'Avec', 15, INK, 700, 'middle') + text(x + 26 + half * 1.5, by + 24.5, 'Sans', 15, SOFT, 500, 'middle'))
    g.append(button(x + 26, by + 50, DETAIL - 52, 42, place, 15))
    return ''.join(g)


def window(rig, tried, *panel):
    line, (hx, hy, hw, hh) = run([None if n == tried else n for n in rig], 146, 82, amp_w=316, gap=34)
    return frame(f'<rect y="56" width="{W}" height="{TOP - 56}" fill="url(#rails)"/>' + line
                 + f'<g opacity=".94">{pedal(tried, hx + hw / 2, hy + hh / 2, 82)}</g>'
                   f'<rect x="{f(hx - 5)}" y="{f(hy - 5)}" width="{f(hw + 10)}" height="{f(hh + 10)}" rx="8" fill="none" style="stroke:var(--ember-500)" stroke-width="2.4"/>'
                 + ''.join(panel)
                 + f'<path d="M0 {TOP + .5} H{W} M{NAV - .5} {TOP} V{H} M{W - DETAIL + .5} {TOP} V{H}" style="stroke:var(--line-100)"/>', DEFS)


BAR = f'<rect x="{GRID_X + GRID_W - 9}" y="{TOP + HEAD + 8}" width="4" height="380" rx="2" style="fill:var(--ink-300)"/>'
RIG = ['tn1', 'clamp', 'burr', 'ember', 'amp', 'whorl']
BURR = ('burr', 'BURR', 'Fuzz', ['Épais et rugueux, au bord', 'de la panne.'], 'Garder sur le pédalier')


def fuzz():
    rnd = random.Random(8)
    items = [(stand_in(n, rnd), f'Exemple {n:02d}', n in (2, 9)) for n in range(1, 13)]
    items.insert(2, ('burr', 'BURR', False))
    grid = shelves(items, 'BURR', 98)
    step = (GRID_W - 24) / 5
    return window(RIG, 'burr', grid, BAR, header('Fuzz', 'Du doux au féroce'), nav(GROUPS, 'Fuzz', COUNTS), detail(*BURR),
                  pointer(GRID_X + 12 + step * 2.5 + 14, TOP + HEAD + 130))


def tout():
    ours = [('tn1', 'TN-1'), ('clamp', 'CLAMP'), ('tamp', 'TAMP'), ('ember', 'EMBER'), ('anvil', 'ANVIL'), ('burr', 'BURR'), ('howl', 'HOWL'), ('delve', 'DELVE'),
            ('warp', 'WARP'), ('rime', 'RIME'), ('whorl', 'WHORL'), ('wake', 'WAKE')]
    have = {'Accordeur', 'Noise gate', 'Compresseur', 'Overdrive', 'Distorsion', 'Fuzz', 'Wah', 'Octaver', 'Transposeur', 'Chorus', 'Phaser', 'Flanger'}
    groups = [x for x in ([n for n in g if n in have] for g in GROUPS) if x]
    grid = shelves([(p, n, p in ('ember', 'rime')) for p, n in ours], 'BURR', 98, in_use=('tn1', 'clamp', 'ember', 'whorl'))
    return window(RIG, 'burr', grid, BAR, header('Toutes', 'Par catégorie'), nav(groups, 'Toutes', dict.fromkeys(have, 1)), detail(*BURR))


if __name__ == '__main__':
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, draw in (('fuzz', fuzz), ('tout', tout)):
        with open(os.path.join(out, f'selecteur-{name}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(draw())
