"""Mockups of the pedal case, made for a hundred pedals: python3 tools/art/case_mockup.py <out dir>.

A road case open under the rig: the families are sewn in its lid, the pedals lie in its compartments.
famille:   one family open, a compartment per kind of pedal, from the softest to the hardest.
recherche: a word typed, the matching pedals of every family.
debut:     the first twelve pedals, all in sight.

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


LID, BODY, FRONT = 238, 326, 832           # y of the lid's edge, of the hinges, of the front wall
IN = (30, 340, 1140, 482)                  # the inside of the box: x, y, w, h


def patch(x, y, w, h, color, name, count, on, dim):
    """A felt label sewn in the lid: a family."""
    lines = [name] if ' et ' not in name else [name.split(' et ')[0], 'et ' + name.split(' et ')[1]]
    g = [felt(x, y, w, h, color, 6)]
    if on:
        g.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="#fff" fill-opacity=".13"/>')
    g.append(f'<rect x="{x + 4}" y="{y + 4}" width="{w - 8}" height="{h - 8}" rx="4" fill="none" stroke="{'#f4e9d4' if on else '#fff'}" '
             f'stroke-opacity="{.95 if on else .28}" stroke-width="{1.8 if on else 1.2}" stroke-dasharray="6 4"/>')
    top = y + h / 2 + (5 if len(lines) == 1 else -4)
    g += [text(x + 14, top + 18 * k, line, 14.5, INK, 700) for k, line in enumerate(lines)]
    g.append(text(x + w - 13, top, str(count), 14.5, INK, 600, 'end'))
    return f'<g opacity="{dim}">{"".join(g)}</g>'


def latch(cx, y):
    """A butterfly latch, half on the front wall."""
    return (f'<g filter="url(#dropsm)"><rect x="{cx - 34}" y="{y}" width="68" height="34" rx="4" fill="url(#chromeV)" stroke="#23272c"/>'
            f'<rect x="{cx - 27}" y="{y + 6}" width="54" height="22" rx="3" fill="#15171a"/>'
            f'<ellipse cx="{cx}" cy="{y + 17}" rx="19" ry="7" fill="url(#chromeLin)" stroke="#23272c"/><circle cx="{cx}" cy="{y + 17}" r="3.4" fill="#2b2f35"/></g>')


def hinge(cx):
    knuckles = ''.join(f'<rect x="{cx - 38 + k * 19}" y="{BODY - 6}" width="18" height="12" rx="3" fill="url(#chromeV)" stroke="#23272c" stroke-width=".8"/>' for k in range(4))
    return f'<g filter="url(#dropsm)">{knuckles}</g>'


def flight_case(active, counts, typed=''):
    """The rig, and the road case open under it: the families are sewn in the lid."""
    rig = ['tn1', 'clamp', None, 'ember', 'amp', 'orbit']
    line, hole = run(rig, 146, 80, amp_w=310, gap=34)
    hx, hy, hw, hh = hole
    g = [f'<rect y="56" width="{W}" height="{H - 56}" fill="url(#rails)"/>', line,
         f'<rect x="{f(hx)}" y="{f(hy)}" width="{f(hw)}" height="{f(hh)}" rx="6" style="fill:var(--ember-500);stroke:var(--ember-500)" fill-opacity=".14" stroke-width="2"/>']
    # the lid leans back: narrower at its far edge
    g.append(f'<path d="M34 {LID} H{W - 34} L{W - 10} {BODY} H10 Z" fill="#101215" stroke="url(#chromeLin)" stroke-width="5" stroke-linejoin="round"/>'
             f'<path d="M44 {LID + 7} H{W - 44} L{W - 25} {BODY - 4} H25 Z" fill="#1b1e22"/><path d="M44 {LID + 7} H{W - 44} L{W - 25} {BODY - 4} H25 Z" fill="url(#felt)"/>')
    pw, x = 135, 48
    for i, ((name, color, _), count) in enumerate(zip(FAMILIES, counts)):
        dim = 1 if count else .4
        g.append(patch(x, LID + 15, pw, 56, color, name, count, i == active, dim))
        x += pw + 7
    g.append(search(W - 298, LID + 26, 250, typed))
    # the box: metal rim, deep walls, front wall with its latches and handle
    ix, iy, iw, ih = IN
    g.append(f'<rect x="8" y="{BODY}" width="{W - 16}" height="{H - BODY - 4}" rx="10" fill="#0b0c0e" stroke="#33383f"/>'
             f'<rect x="13" y="{BODY + 4}" width="{W - 26}" height="{FRONT - BODY + 2}" rx="6" fill="none" stroke="url(#chromeLin)" stroke-width="4"/>'
             f'<rect x="{ix - 12}" y="{iy - 7}" width="{iw + 24}" height="{ih + 14}" rx="5" fill="#050607"/>')
    g += [hinge(170), hinge(W - 170)]
    wall = (corners(8, BODY, W - 16, H - BODY - 4, 24) + latch(230, FRONT - 6) + latch(W - 230, FRONT - 6)
            + f'<g filter="url(#dropsm)"><rect x="512" y="{FRONT + 7}" width="176" height="18" rx="9" fill="#17191c" stroke="#3a3f46"/>'
              f'<rect x="498" y="{FRONT + 5}" width="26" height="22" rx="4" fill="url(#chromeV)"/><rect x="676" y="{FRONT + 5}" width="26" height="22" rx="4" fill="url(#chromeV)"/></g>')
    return g, wall, hole


def tray(x, y, w, h, color):
    """A compartment: its lining, sunk between the partitions."""
    return (felt(x, y, w, h, color, 4)
            + f'<path d="M{x + 3} {y + h - .8} h{w - 6}" stroke="#fff" stroke-opacity=".2" stroke-width="1.4"/>'
              f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="4" fill="none" stroke="#000" stroke-opacity=".7" stroke-width="2"/>')


def harder(x0, x1, y):
    """Along a compartment: the pedals go from the softest to the hardest."""
    return f'<path d="M{f(x0)} {y + 3} L{f(x1)} {y - 3} V{y + 5} L{f(x0)} {y + 4} Z" fill="#f4e9d4" fill-opacity=".5"/>'


def famille():
    active = 3
    g, wall, _ = flight_case(active, [n for *_, n in FAMILIES])
    ix, iy, iw, ih = IN
    color, w, step = FAMILIES[active][1], 70, 80
    rnd, number, spots = random.Random(8), 1, {}
    rh = (ih - 16) / 3
    rows = [[('Overdrive', 9, {3: 'ember'})], [('Distorsion', 8, {6: 'anvil'})], [('Boost', 5, {}), ('Fuzz', 6, {3: 'burr'})]]
    for r, row in enumerate(rows):
        y, x = iy + r * (rh + 8), ix
        for c, (kind, count, ours) in enumerate(row):
            tw = iw if len(row) == 1 else (514, iw - 522)[c]
            left = 104 if len(row) == 1 else 88
            g.append(tray(x, round(y), tw, round(rh), color))
            g.append(tape(x + left / 2 + 6, y + rh / 2 - 12, kind, (-3, 2, -2, 3)[r + c]))
            cy, first = y + rh / 2 - 5, x + left + 48
            for k in range(count):
                cx = first + k * step
                g.append(well(cx, cy, w, w * kit.H / kit.W))
                if ours.get(k) == 'burr':
                    spots['burr'] = (cx, cy)
                elif k in ours:
                    g.append(face_at(bm.FACES['anvil'](), cx, cy, w) if ours[k] == 'anvil' else '')
                else:
                    g.append(face_at(stand_in(number, rnd), cx, cy, w))
                    number += 1
            g.append(harder(first - w / 2, first + (count - 1) * step + w / 2, y + rh - 10))
            if r == 0:
                g.append(text(first + (count - 1) * step + w / 2 + 12, y + rh - 7, 'Du plus doux au plus féroce', 13.5, '#f4e9d4', 600))
            x += tw + 8
    g.append(wall)
    # the pedal under the pointer comes out of the foam, its paper tag tied to it
    cx, cy = spots['burr'][0], spots['burr'][1] - 30
    tx, ty, ink = cx - 346, cy - 66, '#17181a'
    g.append(f'<g transform="rotate(-1.5 {tx + 262} {ty})"><path d="M{tx + 242} {ty} H{tx} V{ty + 134} H{tx + 242} L{tx + 262} {ty + 112} V{ty + 22} Z" fill="#e9e1cf" filter="url(#drop)"/>'
             f'<circle cx="{tx + 247}" cy="{ty + 67}" r="5" fill="#0c0d0f"/>'
             + text(tx + 20, ty + 34, 'BURR', 20, ink, 800, width=115) + star(tx + 216, ty + 27, 10, False).replace('stroke:' + INK, 'stroke:' + ink)
             + text(tx + 20, ty + 60, 'Épais et rugueux, au bord', 14.5, '#3a3a38', 500) + text(tx + 20, ty + 79, 'de la panne.', 14.5, '#3a3a38', 500)
             + f'<path d="M{tx + 21} {ty + 100} l11 6.5 l-11 6.5 Z" fill="{ink}"/>' + text(tx + 39, ty + 112, 'Écouter', 15, ink, 700) + '</g>')
    g.append(f'<path d="M{cx - 50} {cy + 6} Q {cx - 74} {cy + 26} {tx + 247} {ty + 68}" fill="none" stroke="#cbbf9f" stroke-width="2"/>')
    g.append(pedal('burr', cx, cy, 116) + pointer(cx + 10, cy + 30))
    return frame(''.join(g), CASE_DEFS)


def debut():
    """The same box with the first twelve pedals: every compartment fits, so none is hidden."""
    held = 'burr'
    counts = [3, 3, 3, 3, 3, 0]
    g, wall, hole = flight_case(None, counts)
    rig = ['tn1', 'clamp', 'ember', 'orbit', held]
    ix, iy, iw, ih = IN
    tw, th, w = (iw - 8) // 2, (ih - 8) // 2, 98
    trays = [(1, ['tn1', 'clamp', 'press']), (2, ['howl', 'warp', 'delve']), (3, ['ember', 'anvil', 'burr']), (4, ['tide', 'orbit', 'wake'])]
    for t, (family, names) in enumerate(trays):
        x, y = ix + (t % 2) * (tw + 8), iy + (t // 2) * (th + 8)
        g.append(tray(x, y, tw, th, FAMILIES[family][1]))
        for k, n in enumerate(names):
            cx, cy = x + 104 + k * 179, y + 102
            bw, bh = box(n, w)
            g.append(well(cx, cy, bw, bh))
            if n not in rig:
                g.append(pedal(n, cx, cy, w))
            g.append(tape(cx, y + 201, bm.ROLES[n], (-1.2, .8, -.5, 1.4, .4, -1, .9, -.7, 1.1, -.4, -1.3, .6)[t * 3 + k]))
    g.append(wall)
    g.append(f'<g transform="rotate(-6 {f(hole[0] + 70)} 190)">{pedal(held, hole[0] + 50, 164, 96)}</g>' + pointer(hole[0] + 58, 178))
    return frame(''.join(g), CASE_DEFS)


def recherche():
    g, wall, _ = flight_case(None, [1, 0, 4, 2, 0, 1], 'octave')
    ix, iy, iw, ih = IN
    rnd = random.Random(5)
    found = [('delve', 'Octaver', 2), ('warp', 'Whammy', 2), (31, 'Octaver', 2), (34, 'Harmoniseur', 2), (22, 'Fuzz octave', 3), (27, 'Fuzz octave', 3), (91, 'Reverb octave', 5)]
    w, tw, th = 98, (iw - 24) // 4, (ih - 8) // 2
    for i in range(8):
        x, y = ix + (i % 4) * (tw + 8), iy + (i // 4) * (th + 8)
        if i >= len(found):
            g.append(tray(x, y, tw, th, '#15171b'))
            continue
        what, role, family = found[i]
        cx, cy = x + tw // 2, y + 102
        bw, bh = box(what, w) if isinstance(what, str) else (w, w * kit.H / kit.W)
        g.append(tray(x, y, tw, th, FAMILIES[family][1]) + well(cx, cy, bw, bh))
        g.append(pedal(what, cx, cy, w) if isinstance(what, str) else face_at(stand_in(what, rnd), cx, cy, w))
        g.append(tape(cx, y + 201, role, (-1, .8, -.6, 1.1, .5, -.9, .7)[i]))
    g.append(wall)
    return frame(''.join(g), CASE_DEFS)


if __name__ == '__main__':
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, draw in (('famille', famille), ('recherche', recherche), ('debut', debut)):
        with open(os.path.join(out, f'caisse-{name}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(draw())
