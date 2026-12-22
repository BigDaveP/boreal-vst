"""Mockups of the pedal case once it holds a hundred pedals: python3 tools/art/case_mockup.py <out dir>.

famille:   one compartment open, a row per kind of pedal, from the softest to the hardest.
recherche: a word typed, the matching pedals of every compartment.

The pedals with a number for a name do not exist: they stand for those to come. So do the counts.
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import board_mockup as bm
import board_pedals as bp
import kit
from gear2 import corners, f
from picker_mockup import (CASE_DEFS, H, INK, SOFT, W, box, frame, pedal, pointer, run, tape, text)

TOP = 252
FAMILIES = [('Habituelles', '#3a3d42', 9), ('Accord et dynamique', '#24435a', 14), ('Filtre et hauteur', '#4a2f5e', 19),
            ('Saturation', '#6b2d1c', 28), ('Modulation', '#1d5149', 21), ('Espace', '#2c3566', 18)]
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


def felt(x, y, w, h, color, rx=5):
    return ''.join(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{c}"/>' for c in (color, 'url(#felt)', 'url(#well)'))


def search(x, y, w, typed=''):
    g = [f'<rect x="{x}" y="{y}" width="{w}" height="34" rx="5" fill="#0a0c0f" style="stroke:{"var(--ember-500)" if typed else "var(--ink-300)"}" stroke-width="{2 if typed else 1.2}"/>',
         f'<circle cx="{x + 18}" cy="{y + 16}" r="5.5" fill="none" style="stroke:{SOFT}" stroke-width="1.8"/><path d="M{x + 22} {y + 20} l5 5" style="stroke:{SOFT}" stroke-width="1.8"/>',
         text(x + 34, y + 22, typed or 'Chercher un nom ou un son', 14.5, INK if typed else SOFT, 600 if typed else 500)]
    if typed:
        g.append(f'<path d="M{x + 37 + 8.1 * len(typed)} {y + 8} v18" style="stroke:{INK}" stroke-width="1.5"/>')
    return ''.join(g)


def case(active, counts):
    """The rig, the case, and the lids of its compartments; `active`: the open one."""
    rig = ['tn1', 'clamp', None, 'ember', 'amp', 'orbit']
    line, hole = run(rig, 156, 86, amp_w=330, gap=34)
    g = [f'<rect y="56" width="{W}" height="{TOP - 56}" fill="url(#rails)"/>', line,
         f'<rect x="{f(hole[0])}" y="{f(hole[1])}" width="{f(hole[2])}" height="{f(hole[3])}" rx="6" style="fill:var(--ember-500);stroke:var(--ember-500)" fill-opacity=".14" stroke-width="2"/>',
         f'<rect x="8" y="{TOP}" width="{W - 16}" height="{H - TOP - 6}" rx="12" fill="#0c0d0f" stroke="#33383f"/>'
         f'<rect x="14" y="{TOP + 6}" width="{W - 28}" height="{H - TOP - 18}" rx="8" fill="none" stroke="url(#chromeLin)" stroke-width="3"/>',
         corners(8, TOP, W - 16, H - TOP - 6, 24)]
    y0, step = TOP + 18, 97
    for i, ((name, color, _), count) in enumerate(zip(FAMILIES, counts)):
        y, on = y0 + i * step, i == active
        g.append(felt(28, y, 206 if on else 192, 88, color))
        dim = 1 if count and (on or active is None) else .78 if count else .4
        two = name.split(' et ')
        g.append(f'<g opacity="{dim}">' + (text(46, y + 34, name, 16, INK, 700) if len(two) == 1 else
                 text(46, y + 28, two[0], 16, INK, 700) + text(46, y + 47, 'et ' + two[1], 16, INK, 700))
                 + text(46, y + (56 if len(two) == 1 else 69), str(count), 14, INK, 500)
                 + (star(200, y + 29, 9) if i == 0 else '') + '</g>')
    return g, y0, 6 * step - 9


def famille():
    active = 3
    g, y0, h = case(active, [n for *_, n in FAMILIES])
    x = 226
    g.append(felt(x, y0, 946, h, FAMILIES[active][1]))
    g.append(search(x + 652, y0 + 12, 270))
    first, step, w = x + 158, 86, 58
    g.append(text(first - w / 2, y0 + 34, 'Doux', 14.5, INK, 600) + text(first + 5.05 * step, y0 + 34, 'Féroce', 14.5, INK, 600, 'end')
             + f'<path d="M{first + 20} {y0 + 29} H{first + 5.05 * step - 62} m-7 -4 l7 4 l-7 4" fill="none" style="stroke:{INK}" stroke-opacity=".7" stroke-width="1.4"/>')
    rows = [('Boost', 5, {}), ('Overdrive', 9, {3: 'ember'}), ('Distorsion', 8, {6: 'anvil'}), ('Fuzz', 6, {3: 'burr'})]
    rnd, number = random.Random(8), 1
    for r, (kind, count, ours) in enumerate(rows):
        cy = y0 + 114 + r * 126
        g.append(text(x + 22, cy + 5, kind, 16, INK, 700))
        for k in range(count):
            cx = first + k * step
            g.append(well(cx, cy, w, w * kit.H / kit.W))
            if k in ours:
                if ours[k] == 'anvil':
                    g.append(face_at(bm.FACES['anvil'](), cx, cy, w))
            else:
                g.append(face_at(stand_in(number, rnd), cx, cy, w))
                number += 1
    # the pedal under the pointer comes forward, with what it does
    cx, cy = first + 3 * step, y0 + 114 + 3 * 126 - 32
    g.append(f'<rect x="{cx + 34}" y="{cy - 62}" width="322" height="146" rx="6" fill="#0a0c0f" stroke="#000" filter="url(#drop)"/>'
             + text(cx + 78, cy - 28, 'BURR', 20, INK, 800, width=115) + star(cx + 330, cy - 35, 10, False)
             + text(cx + 78, cy + 2, 'Épais et rugueux, au bord', 15, SOFT, 500) + text(cx + 78, cy + 22, 'de la panne.', 15, SOFT, 500)
             + text(cx + 78, cy + 58, 'Écouter', 15, 'var(--ember-300)', 700)
             + f'<path d="M{cx + 141} {cy + 47} l10 6 l-10 6 Z" style="fill:var(--ember-300)"/>')
    g.append(pedal('burr', cx, cy, 108) + pointer(cx + 12, cy + 26))
    return frame(''.join(g), CASE_DEFS)


def recherche():
    g, y0, h = case(None, [1, 0, 4, 2, 0, 1])
    x = 226
    g.append(f'<rect x="{x}" y="{y0}" width="946" height="{h}" rx="5" fill="#15171b"/><rect x="{x}" y="{y0}" width="946" height="{h}" rx="5" fill="url(#felt)"/>')
    g.append(search(x + 652, y0 + 12, 270, 'octave') + text(x + 30, y0 + 36, '7 pédales', 18, INK, 700))
    rnd = random.Random(5)
    found = [('delve', 'Octaver', 2), ('warp', 'Whammy', 2), (31, 'Octaver', 2), (34, 'Harmoniseur', 2), (22, 'Fuzz octave', 3), (27, 'Fuzz octave', 3), (91, 'Reverb octave', 5)]
    w = 98
    for i, (what, role, family) in enumerate(found):
        cx, cy = x + 128 + (i % 4) * 230, y0 + 166 + (i // 4) * 252
        bw, bh = box(what, w) if isinstance(what, str) else (w, w * kit.H / kit.W)
        g.append(felt(f(cx - 98), cy - 100, 196, 238, FAMILIES[family][1]))
        g.append(pedal(what, cx, cy, w) if isinstance(what, str) else face_at(stand_in(what, rnd), cx, cy, w))
        g.append(tape(cx, cy + 103, role, (-1, .8, -.6, 1.1, .5, -.9, .7)[i]))
    return frame(''.join(g), CASE_DEFS)


if __name__ == '__main__':
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, draw in (('famille', famille), ('recherche', recherche)):
        with open(os.path.join(out, f'caisse-100-{name}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(draw())
