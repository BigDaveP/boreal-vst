"""Mockups of the pedal case, made for a hundred pedals in twenty categories: python3 tools/art/case_mockup.py <out dir>.

A road case open under the rig: the categories are in its lid, the pedals lie in its foam.
categorie: one category open, from the softest pedal to the hardest.
recherche: a word typed, the matching pedals of every category.
debut:     the first twelve pedals, all in sight.

The pedals with a number for a name do not exist: they stand for those to come.
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import board_mockup as bm
import board_pedals as bp
import case_textures
import kit
from gear2 import f
from picker_mockup import CASE_DEFS, H, INK, SOFT, W, box, frame, pedal, pointer, run, text

# The kinds of sound share a colour; a category is one word a guitarist would say.
BLUE, BRICK, PURPLE, GREEN, INDIGO = '#2b526f', '#87391f', '#5d3a77', '#22695d', '#3a4690'
CATEGORIES = [('Accordeur', BLUE), ('Noise gate', BLUE), ('Compresseur', BLUE), ('Égaliseur', BLUE),
              ('Boost', BRICK), ('Overdrive', BRICK), ('Distorsion', BRICK), ('Fuzz', BRICK),
              ('Wah', PURPLE), ('Filtre', PURPLE), ('Octaver', PURPLE), ('Transposeur', PURPLE), ('Harmoniseur', PURPLE),
              ('Chorus', GREEN), ('Phaser', GREEN), ('Flanger', GREEN), ('Trémolo', GREEN), ('Vibrato', GREEN),
              ('Delay', INDIGO), ('Reverb', INDIGO)]
COLOR = dict(CATEGORIES)
PAINTS = ['sage', 'char', 'mustard', 'plum', 'coal', 'sea', 'indigo', 'rose', 'cream', 'steel', 'red', 'ember']
KNOBS = ['DRIVE', 'LEVEL', 'TONE', 'MIX']


def stand_in(number, rnd):
    """A pedal to come: a face of the kit, a number for a name."""
    pal, n, title = rnd.choice(PAINTS), rnd.choice((2, 3, 3, 4)), f'{number:02d}'
    grain = rnd.choice(list(kit.SEEDS))
    values = [rnd.uniform(.15, .85) for _ in range(n)]
    if rnd.random() < .45:
        return bp._compact(grain, pal, title, 'EXEMPLE', '', list(zip(KNOBS, values)), True, 'all', False)
    face = bp._stomp(grain, pal, True, 'all', False)
    ink = kit.PAL[pal]['silk']
    spots = {2: [(122, 170, 58), (318, 170, 58)], 3: [(118, 150, 50), (322, 150, 50), (220, 270, 38)],
             4: [(118, 132, 44), (322, 132, 44), (118, 290, 44), (322, 290, 44)]}[n]
    for (x, y, r), label, v in zip(spots, KNOBS, values):
        bp._label_knob(face, label, x, y, r, v, 'black' if ink == kit.INK else 'cream', ink)
    face.text(title, face.w / 2, 470, 110, 900, 125, fill=ink)
    face.text('EXEMPLE', face.w / 2, 508, 15, 800, 112, fill=ink, spacing=.2)
    return face.done()


def face_at(face, cx, cy, w):
    return f'<g filter="url(#dropsm)">{kit.place(face, cx - w / 2, cy - w * face.h / face.w / 2, w)}</g>'


def well(cx, cy, w, h):
    return f'<rect x="{f(cx - w / 2 - 3)}" y="{f(cy - h / 2 - 3)}" width="{f(w + 6)}" height="{f(h + 6)}" rx="6" fill="url(#hole)"/>'


def star(cx, cy, r, on=True):
    pts = ' '.join(f'{cx + (r if i % 2 == 0 else r * .45) * math.sin(i * math.pi / 5):.1f},{cy - (r if i % 2 == 0 else r * .45) * math.cos(i * math.pi / 5):.1f}' for i in range(10))
    return f'<polygon points="{pts}" style="fill:{"var(--ember-500)" if on else "none"};stroke:{"var(--ember-500)" if on else INK}" stroke-width="1.6" stroke-linejoin="round"/>'


def search(x, y, w, typed=''):
    g = [f'<rect x="{x}" y="{y}" width="{w}" height="33" rx="4" fill="#0a0c0f" style="stroke:{"var(--ember-500)" if typed else "var(--ink-300)"}" stroke-width="{2 if typed else 1.2}"/>',
         f'<circle cx="{x + 18}" cy="{y + 16}" r="5.5" fill="none" style="stroke:{SOFT}" stroke-width="1.8"/><path d="M{x + 22} {y + 20} l5 5" style="stroke:{SOFT}" stroke-width="1.8"/>',
         text(x + 34, y + 22, typed or 'Chercher un nom ou un son', 14.5, INK if typed else SOFT, 600 if typed else 500)]
    if typed:
        g.append(f'<path d="M{x + 37 + 8.1 * len(typed)} {y + 8} v18" style="stroke:{INK}" stroke-width="1.5"/>')
    return ''.join(g)


LID, BODY, FRONT = 226, 372, 816           # y of the lid's far edge, of the hinges, of the front wall
IN = (32, 392, 1136, 412)                  # the inside of the box: x, y, w, h
LABEL_W, LABEL_H, LABEL_GAP = 103, 33, 6


def aluminium(d, w=13):
    """A ribbed aluminium edge along the path."""
    ribs = [(w, '#3a3f45'), (w - 1.4, '#c3c8cd'), (w - 4, '#868d95'), (w - 5.6, '#e3e6e9'), (w - 9, '#959ca4'), (w - 10.6, '#d3d7db')]
    return '<g fill="none" stroke-linejoin="round">' + ''.join(f'<path d="{d}" stroke="{c}" stroke-width="{f(k)}"/>' for k, c in ribs) + f'<path d="{d}" stroke="url(#case-brushed)" stroke-width="{w}"/></g>'


def rivet(x, y):
    return f'<circle cx="{x}" cy="{y}" r="2.6" fill="url(#kit-screw)" stroke="#3a3f45" stroke-width=".7"/>'


def label(x, y, name, color, state='on', w=LABEL_W, h=LABEL_H):
    """A category's label in the lid. `state`: on, open (the category shown) or off (nothing to show)."""
    fill, ink = ('#efe8d8', '#17181a') if state == 'open' else (color, INK)
    body = (f'<g filter="url(#dropsm)"><rect x="{f(x)}" y="{y}" width="{w}" height="{h}" rx="4" fill="{fill}"/></g>'
            f'<rect x="{f(x)}" y="{y}" width="{w}" height="{h}" rx="4" fill="url(#case-carpet)" fill-opacity=".6"/>'
            f'<path d="M{f(x + 3)} {y + .8} h{w - 6}" stroke="#fff" stroke-opacity=".3" stroke-width="1.2"/>'
            + text(x + w / 2, y + h / 2 + 5, name, 14, ink, 700 if state == 'open' else 600, 'middle'))
    return body if state != 'off' else f'<rect x="{f(x)}" y="{y}" width="{w}" height="{h}" rx="4" fill="#15171a"/><g opacity=".38">{body}</g>'


def latch(cx, y):
    """A butterfly latch in its recessed dish."""
    return (f'<g filter="url(#dropsm)"><rect x="{cx - 46}" y="{y}" width="92" height="50" rx="6" fill="url(#chromeV)" stroke="#2c3036"/></g>'
            f'<rect x="{cx - 35}" y="{y + 8}" width="70" height="34" rx="4" fill="#101214"/><rect x="{cx - 35}" y="{y + 8}" width="70" height="34" rx="4" fill="url(#hole)"/>'
            f'<rect x="{cx - 9}" y="{y + 2}" width="18" height="20" rx="3" fill="url(#chromeV)" stroke="#2c3036" stroke-width=".8"/>'
            f'<path d="M{cx} {y + 27} C {cx - 12} {y + 14}, {cx - 30} {y + 17}, {cx - 30} {y + 27} S {cx - 12} {y + 40}, {cx} {y + 27} C {cx + 12} {y + 14}, {cx + 30} {y + 17}, {cx + 30} {y + 27} S {cx + 12} {y + 40}, {cx} {y + 27} Z" fill="url(#chromeLin)" stroke="#2c3036"/>'
            f'<circle cx="{cx}" cy="{y + 27}" r="5" fill="url(#kit-screw)" stroke="#2c3036"/>'
            + ''.join(rivet(cx + dx, y + dy) for dx in (-40, 40) for dy in (7, 43)))


def hinge(cx):
    return (f'<g filter="url(#dropsm)"><rect x="{cx - 34}" y="{BODY - 13}" width="68" height="26" rx="3" fill="#1a1c1f" stroke="#4b5159"/>'
            f'<rect x="{cx - 30}" y="{BODY - 4}" width="60" height="8" rx="4" fill="url(#chromeV)"/></g>'
            + ''.join(rivet(cx + dx, BODY + dy) for dx in (-24, 24) for dy in (-8.5, 8.5)))


def ball_corner(x, side):
    """The steel ball corner at the foot of the case; `side`: 1 left, -1 right."""
    e = lambda dx: x + side * dx
    return (f'<g filter="url(#dropsm)"><path d="M{e(0)} {FRONT + 6} L{e(26)} {FRONT + 12} L{e(34)} {FRONT + 26} L{e(58)} {FRONT + 34} L{e(64)} {H + 4} L{e(0)} {H + 4} Z" fill="url(#chromeV)" stroke="#2c3036" stroke-linejoin="round"/>'
            f'<circle cx="{e(16)}" cy="{H - 12}" r="15" fill="url(#ball)" stroke="#2c3036"/></g>'
            + rivet(e(17), FRONT + 18) + rivet(e(46), FRONT + 42))


def flight_case(shown, state, lining, typed=''):
    """The rig, and the road case open under it. `shown`: the categories in the lid; `state(name)`: their
    labels' states; `lining`: the colour of the carpet. Returns what is under the pedals, what is over, and
    the empty place on the board."""
    line, hole = run(['tn1', 'clamp', None, 'ember', 'amp', 'whorl'], 140, 78, amp_w=300, gap=34)
    hx, hy, hw, hh = hole
    ix, iy, iw, ih = IN
    lid = f'M46 {LID + 6} H{W - 46} L{W - 16} {BODY} H16 Z'
    g = [f'<rect y="56" width="{W}" height="{H - 56}" fill="url(#rails)"/>', line,
         f'<rect x="{f(hx)}" y="{f(hy)}" width="{f(hw)}" height="{f(hh)}" rx="6" style="fill:var(--ember-500);stroke:var(--ember-500)" fill-opacity=".14" stroke-width="2"/>',
         f'<path d="{lid}" fill="#000" filter="url(#drop)"/><path d="{lid}" fill="url(#case-foam)"/><path d="{lid}" fill="url(#lidShade)"/>', aluminium(lid)]
    # first line of the lid: everything, the usual ones, and the search; then the categories
    x0, y = (W - 10 * LABEL_W - 9 * LABEL_GAP) / 2, LID + 15
    g.append(label(x0, y, 'Tout', '#4a4f56', state('Tout')) + label(x0 + LABEL_W + LABEL_GAP, y, 'Habituelles', '#4a4f56', state('Habituelles')))
    g.append(search(round(x0 + 7 * (LABEL_W + LABEL_GAP)), y, 3 * LABEL_W + 2 * LABEL_GAP, typed))
    for i, name in enumerate(shown):
        g.append(label(x0 + (i % 10) * (LABEL_W + LABEL_GAP), y + (1 + i // 10) * (LABEL_H + 6), name, COLOR[name], state(name)))
    # the box: laminate outside, aluminium edges, carpet inside
    g.append(f'<rect x="10" y="{BODY}" width="{W - 20}" height="{H - BODY + 10}" fill="#1b1d20"/><rect x="10" y="{BODY}" width="{W - 20}" height="{H - BODY + 10}" fill="url(#case-laminate)"/>'
             f'<rect x="{ix - 8}" y="{iy - 8}" width="{iw + 16}" height="{ih + 16}" fill="#060708"/>'
             + ''.join(f'<rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" rx="3" fill="{c}"/>' for c in (lining, 'url(#case-carpet)', 'url(#well)')))
    g.append(aluminium(f'M17 {BODY + 7} H{W - 17} V{FRONT} H17 Z'))
    g += [hinge(210), hinge(W - 210)]
    over = (ball_corner(4, 1) + ball_corner(W - 4, -1) + latch(250, FRONT - 6) + latch(W - 250, FRONT - 6)
            + f'<g filter="url(#dropsm)"><rect x="498" y="{FRONT + 10}" width="204" height="40" rx="5" fill="url(#chromeV)" stroke="#2c3036"/>'
              f'<rect x="510" y="{FRONT + 16}" width="180" height="28" rx="4" fill="#0c0d0f"/><rect x="528" y="{FRONT + 21}" width="144" height="17" rx="8.5" fill="#23262a"/>'
              f'<rect x="528" y="{FRONT + 21}" width="144" height="17" rx="8.5" fill="url(#case-laminate)"/><path d="M536 {FRONT + 23} h128" stroke="#fff" stroke-opacity=".22" stroke-width="1.4"/></g>'
            + ''.join(rivet(x, FRONT + y) for x in (504, 696) for y in (16, 44)))
    return g, over, hole


def strip(cx, y, s):
    """A printed label, straight."""
    w = 20 + len(s) * 7.4
    return (f'<rect x="{f(cx - w / 2)}" y="{f(y)}" width="{f(w)}" height="21" rx="2" fill="#e6dfcf" filter="url(#dropsm)"/>'
            + text(cx, y + 15, s, 13, '#17181a', 700, 'middle'))


def lay(face_or_name, cx, cy, w, out=False):
    """A pedal in its hole of the foam; `out`: only the hole."""
    name = isinstance(face_or_name, str)
    bw, bh = box(face_or_name, w) if name else (w, w * kit.H / kit.W)
    hole = (well(cx, cy, bw, bh) + f'<path d="M{f(cx - bw / 2 + 3)} {f(cy + bh / 2 + 3.6)} h{f(bw - 6)}" stroke="#fff" stroke-opacity=".25" stroke-width="1.2"/>')
    return hole if out else hole + (pedal(face_or_name, cx, cy, w) if name else face_at(face_or_name, cx, cy, w))


DEFS = (CASE_DEFS + case_textures.defs()
        + '<linearGradient id="lidShade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".05"/><stop offset=".6" stop-color="#000" stop-opacity=".05"/><stop offset="1" stop-color="#000" stop-opacity=".5"/></linearGradient>'
          '<radialGradient id="ball" cx=".36" cy=".3" r=".8"><stop offset="0" stop-color="#fdfdfd"/><stop offset=".35" stop-color="#b9bfc5"/><stop offset=".75" stop-color="#5d646c"/><stop offset="1" stop-color="#2b2f34"/></radialGradient>')
NAMES = [n for n, _ in CATEGORIES]


def categorie():
    g, over, _ = flight_case(NAMES, lambda n: 'open' if n == 'Fuzz' else 'on', '#5b2717')
    ix, iy, iw, ih = IN
    w, step, rnd, number = 100, 139, random.Random(8), 1
    for k in range(13):
        cx, cy = ix + 82 + (k % 8) * step, iy + 106 + (k // 8) * 200
        if k == 5:
            spot = (cx, cy)
            g.append(lay('burr', cx, cy, w, out=True))
        else:
            g.append(lay(stand_in(number, rnd), cx, cy, w))
            number += 1
    g.append(text(ix + 82 + 5 * step - w / 2, iy + ih - 22, 'Du plus doux au plus féroce', 15, '#f1e7d6', 600))
    g.append(over)
    # the pedal under the pointer comes out of the foam, with its tag
    cx, cy, ink = spot[0], spot[1] + 14, '#17181a'
    tx, ty = cx + 84, cy + 6
    g.append(f'<path d="M{cx + 52} {cy + 50} Q {cx + 66} {cy + 78} {tx + 15} {ty + 66}" fill="none" stroke="#cbbf9f" stroke-width="2"/>'
             f'<path d="M{tx + 20} {ty} H{tx + 266} V{ty + 132} H{tx + 20} L{tx} {ty + 110} V{ty + 22} Z" fill="#e9e1cf" filter="url(#drop)"/>'
             f'<circle cx="{tx + 15}" cy="{ty + 66}" r="5" fill="#0c0d0f"/>'
             + text(tx + 38, ty + 34, 'BURR', 20, ink, 800, width=115) + star(tx + 240, ty + 27, 10, False).replace('stroke:' + INK, 'stroke:' + ink)
             + text(tx + 38, ty + 60, 'Épais et rugueux, au bord', 14.5, '#3a3a38', 500) + text(tx + 38, ty + 79, 'de la panne.', 14.5, '#3a3a38', 500)
             + f'<path d="M{tx + 39} {ty + 99} l11 6.5 l-11 6.5 Z" fill="{ink}"/>' + text(tx + 57, ty + 111, 'Écouter', 15, ink, 700))
    g.append(pedal('burr', cx, cy, 128) + pointer(cx + 12, cy + 34))
    return frame(''.join(g), DEFS)


def debut():
    """The same case with the first twelve pedals: they all fit, and the lid only names what is there."""
    ours = [('tn1', 'Accordeur'), ('clamp', 'Noise gate'), ('tamp', 'Compresseur'), ('ember', 'Overdrive'), ('anvil', 'Distorsion'), ('burr', 'Fuzz'),
            ('howl', 'Wah'), ('delve', 'Octaver'), ('warp', 'Transposeur'), ('rime', 'Chorus'), ('whorl', 'Phaser'), ('wake', 'Flanger')]
    held, rig = 'burr', ('tn1', 'clamp', 'ember', 'whorl')
    g, over, hole = flight_case([r for _, r in ours], lambda n: 'open' if n == 'Tout' else 'on', '#2a2d31')
    ix, iy, iw, ih = IN
    for k, (n, role) in enumerate(ours):
        cx, cy = ix + 108 + (k % 6) * 184, iy + 91 + (k // 6) * 201
        g.append(lay(n, cx, cy, 92, out=n in rig or n == held) + strip(cx, cy + 90, role))
    g.append(over)
    g.append(pedal(held, hole[0] + 46, 154, 92) + pointer(hole[0] + 54, 172))
    return frame(''.join(g), DEFS)


def recherche():
    found = [('delve', 'Octaver'), ('warp', 'Transposeur'), (31, 'Octaver'), (34, 'Harmoniseur'), (22, 'Fuzz'), (27, 'Fuzz'), (91, 'Reverb')]
    hit = {role for _, role in found} | {'Tout'}
    g, over, _ = flight_case(NAMES, lambda n: 'on' if n in hit else 'off', '#2a2d31', 'octave')
    ix, iy, iw, ih = IN
    rnd = random.Random(5)
    for k, (what, role) in enumerate(found):
        cx, cy = ix + 154 + (k % 4) * 276, iy + 91 + (k // 4) * 201
        g.append(lay(what if isinstance(what, str) else stand_in(what, rnd), cx, cy, 92) + strip(cx, cy + 90, role))
    g.append(over)
    return frame(''.join(g), DEFS)


if __name__ == '__main__':
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, draw in (('categorie', categorie), ('recherche', recherche), ('debut', debut)):
        with open(os.path.join(out, f'caisse-{name}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(draw())
