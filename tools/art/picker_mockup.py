"""Mockups of three ways to pick a pedal, none of them a list by category: python3 tools/art/picker_mockup.py <out dir>.

caisse: the road case opens under the rig; a pedal on the board leaves its hole empty in the foam.
place:  the pedals turn in the empty place itself, already plugged in, so each is heard where it will be.
banc:   one pedal at a time, close up, tried before it goes on the board.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import board_mockup as bm
import kit
import window3
from gear2 import amp_forge, cable, corners, dc_jack, f, loop, plug, vfd, vu
from tokens import resolve

W, H = bm.WIN_W, bm.WIN_H
INK, SOFT = 'var(--ink-100)', 'var(--ink-200)'
ORDER = ['tn1', 'clamp', 'press', 'howl', 'warp', 'delve', 'ember', 'anvil', 'burr', 'tide', 'orbit', 'wake']
ROLE = bm.ROLES


def text(x, y, s, size=14, color=INK, weight=600, anchor='start', width=100):
    return bm.label(x, y, s, size, color, weight, anchor, width)


def pedal(name, cx, cy, w, extra=''):
    """The pedal centred at (cx, cy), `w` wide for the usual format; the wide one keeps the same scale."""
    face = bm.FACES[name]()
    w = w if face.w == kit.W else w * 1.3
    return f'<g filter="url(#drop)"{extra}>{kit.place(face, cx - w / 2, cy - w * face.h / face.w / 2, w)}</g>'


def box(name, w):
    face = bm.FACES[name]()
    w = w if face.w == kit.W else w * 1.3
    return w, w * face.h / face.w


def frame(body, extra_defs=''):
    g = [f'<rect width="{W}" height="{H}" style="fill:var(--bg-000)"/>', body, window3.topbar(W, step3=True),
         vfd(*window3.VFD[:4], '07 DROP C CHUG', window3.VFD[4]), vu(*window3.VU_IN, .45, 'IN'),
         vu(*window3.VU_OUT, .68, 'OUT')]
    defs = window3.DEFS.replace('</defs>', window3.FADE_DOWN + extra_defs + '</defs>')
    return resolve(f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{defs}{"".join(g)}</svg>\n')


def button(x, y, w, h, s, size=14):
    return (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="5" style="fill:var(--ember-500)"/>'
            + text(x + w / 2, y + h / 2 + size * .36, s, size, 'var(--gear-ink)', 700, 'middle'))


def pointer(x, y, k=1.25):
    return (f'<path transform="translate({x} {y}) scale({k})" d="M0 0 l0 26 l6 -6 l5 11 l5 -2 l-5 -11 l9 0 Z" fill="#fff" '
            'stroke="#000" stroke-width="1.4"/>')


def run(items, y, w, amp_w=0, gap=30, x0=None):
    """The rig on one line, wired. `items`: names, 'amp', or None for the open place. Returns (svg, open place)."""
    k = w / 100
    sizes = [(amp_w, amp_w * 180 / 548) if n == 'amp' else box(n or 'ember', w) for n in items]
    x = (W - sum(s[0] for s in sizes) - gap * (len(items) - 1)) / 2 if x0 is None else x0
    behind, body, front, hole = [], [], [], None
    last, start = None, x
    for n, (iw, ih) in zip(items, sizes):
        if n is None:
            hole = (x, y - ih / 2, iw, ih)
        elif n == 'amp':
            svg, _ = amp_forge(0, 0, 548, 180, 'A')
            body.append(f'<g transform="translate({f(x)} {f(y - ih / 2)}) scale({iw / 548:.4f})">{svg}</g>')
        else:
            body.append(pedal(n, x + iw / 2, y, w))
        if n is not None:
            here = (x, y)
            if last:
                d = 26 if here[0] - last[0] <= gap + 1 else 40
                behind.append(cable(f'M{f(last[0])} {y} C {f(last[0] + 12)} {y + d}, {f(x - 12)} {y + d}, {f(x)} {y}', w=6 * k ** .5))
            last = (x + iw, y)
        x += iw + gap
    behind.insert(0, cable(f'M-10 {y + 30} C {f(start * .5)} {y + 34}, {f(start - 24)} {y + 20}, {f(start)} {y}', w=6 * k ** .5))
    behind.append(cable(f'M{f(last[0])} {y} C {f(last[0] + 24)} {y + 20}, {f((last[0] + W) / 2)} {y + 34}, {W + 10} {y + 30}', w=6 * k ** .5))
    return ''.join(behind + body + front), hole


# ---------- 1. the road case ----------

CASE_DEFS = '''<pattern id="foam" width="7" height="7" patternUnits="userSpaceOnUse"><rect width="7" height="7" fill="#1c1f23"/>
<circle cx="1.6" cy="1.8" r=".9" fill="#121417"/><circle cx="5" cy="4.9" r="1.1" fill="#14161a"/><circle cx="4.6" cy="1.2" r=".5" fill="#2a2e33"/><circle cx="1.4" cy="5.4" r=".5" fill="#282c31"/></pattern>
<linearGradient id="hole" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#020303"/><stop offset=".12" stop-color="#090a0c"/><stop offset="1" stop-color="#101215"/></linearGradient>'''


def tape(cx, y, s, tilt):
    w = 22 + len(s) * 7.4
    return (f'<g transform="rotate({tilt} {cx} {y + 10})"><path d="M{f(cx - w / 2)} {y} h{f(w)} l-2 5 l2 5 l-2 5 l2 5 h{f(-w)} l2 -5 l-2 -5 l2 -5 Z" fill="#e6dfcf" filter="url(#dropsm)"/>'
            + text(cx, y + 14.6, s, 12.5, '#17181a', 700, 'middle') + '</g>')


def caisse():
    rig = ['tn1', 'clamp', None, 'ember', 'amp', 'orbit']
    line, hole = run(rig, 156, 86, amp_w=330, gap=34)
    top, held = 258, 'burr'
    g = [f'<rect y="56" width="{W}" height="{top - 56}" fill="url(#rails)"/>', line,
         f'<rect x="{f(hole[0])}" y="{f(hole[1])}" width="{f(hole[2])}" height="{f(hole[3])}" rx="6" style="fill:var(--ember-500);stroke:var(--ember-500)" fill-opacity=".18" stroke-width="2"/>']
    # the case: a covered rim with metal corners, and the foam
    g.append(f'<rect x="8" y="{top}" width="{W - 16}" height="{H - top + 40}" rx="12" fill="#0c0d0f" stroke="#33383f"/>'
             f'<rect x="14" y="{top + 6}" width="{W - 28}" height="{H - top + 40}" rx="8" fill="none" stroke="url(#chromeLin)" stroke-width="3"/>'
             + corners(8, top, W - 16, H - top + 60, 24)
             + f'<rect x="30" y="{top + 22}" width="{W - 60}" height="{H - top}" rx="5" fill="url(#foam)" stroke="#000" stroke-width="2"/>')
    pw, tilts = 122, (-1.2, .8, -.5, 1.4, .4, -1, .9, -.7, 1.1, -.4, -1.3, .6)
    for i, n in enumerate(ORDER):
        cx = 126 + (i % 6) * 189.6
        cy = top + 154 + (i // 6) * 284
        w, h = box(n, pw)
        out = n in rig or n == held
        g.append(f'<rect x="{f(cx - w / 2 - 6)}" y="{f(cy - h / 2 - 6)}" width="{f(w + 12)}" height="{f(h + 12)}" rx="9" fill="url(#hole)"/>'
                 f'<path d="M{f(cx - w / 2 + 2)} {f(cy + h / 2 + 6.5)} h{f(w - 4)}" stroke="#4a5058" stroke-opacity=".7"/>')
        if not out:
            g.append(pedal(n, cx, cy, pw))
        g.append(tape(cx, cy + 119, ROLE[n], tilts[i]))
    g.append(f'<g transform="rotate(-6 {f(hole[0] + 74)} 200)">{pedal(held, hole[0] + 52, 196, 116)}</g>' + pointer(hole[0] + 60, 210))
    return frame(''.join(g), CASE_DEFS)


# ---------- 2. in place ----------

REEL_DEFS = '''<linearGradient id="reelV" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#06080b" stop-opacity="0"/><stop offset=".16" stop-color="#06080b"/><stop offset=".84" stop-color="#06080b"/><stop offset="1" stop-color="#06080b" stop-opacity="0"/></linearGradient>'''


def place():
    front = ['tn1', 'clamp', 'burr', 'ember', 'anvil']
    cx, bottom = 600, 304
    mic = (bm.CAB_AT[0] + 214, bm.CAB_AT[1] + 71)
    amp, (jx, jy) = bm.stage()
    into = lambda x, y: f'M-20 {y + 52:.1f} C 20 {y + 60:.1f}, {x:.1f} {y + 60:.1f}, {x:.1f} {y:.1f}'
    to_amp = lambda x, y: (f'M{x:.1f} {y:.1f} C {x:.1f} {y + 130:.1f}, 1184 {y + 90:.1f}, 1184 {bm.STAGE[0] + 80} S 1180 {jy:.1f}, {jx:.1f} {jy:.1f}')
    from_mic = lambda x, y: (f'M{mic[0]} {mic[1]} C {mic[0] + 50} {mic[1] - 8}, {mic[0] + 40} {bm.AFTER[0] - 60}, {mic[0] - 20} {bm.AFTER[0] + 40} '
                             f'S {x:.1f} {y + 90:.1f}, {x:.1f} {y:.1f}')
    out = lambda x, y: f'M{x:.1f} {y:.1f} C {x:.1f} {y + 60:.1f}, 1150 {y + 60:.1f}, 1220 {y + 40:.1f}'
    g = [bm.floor_back(bm.FRONT), bm.floor_back(bm.AFTER), amp, bm.board(front, bm.FRONT, into, to_amp),
         window3.plug_front(jx, jy), bm.board(['tide', 'orbit'], bm.AFTER, from_mic, out, None, .98)]
    # everything the choice does not touch steps back
    g.append(f'<rect y="{bm.STAGE[0]}" width="{W}" height="{H - bm.STAGE[0]}" fill="#06080b" fill-opacity=".62"/>'
             f'<rect x="{cx - 200}" y="{bm.STAGE[0]}" width="500" height="{H - bm.STAGE[0]}" fill="url(#reelV)"/>')
    pw, y = 82, bottom + 62
    for i, n in enumerate(('press', 'howl', 'warp', 'delve')):
        w, h = box(n, pw)
        a = (1, .92, .8, .6)[i]
        g.append(f'<g opacity="{a}">{pedal(n, cx, y + h / 2, pw)}'
                 + text(cx + 72, y + h / 2 + 6, ROLE[n], 17, INK, 600) + '</g>')
        y += h + 14
    g.append(button(cx - 56, bottom + 14, 112, 32, 'Garder'))
    g.append(pointer(cx + 22, bottom + 250))
    return frame(''.join(g), REEL_DEFS)


# ---------- 3. the bench ----------

def banc():
    pw = 296
    ph = pw * kit.H / kit.W
    x, y, k = 176, 92, pw / 100
    jy = y + bm.jack_height('burr') * pw / kit.W
    plugs = []
    for side, jx in (('l', x), ('r', x + pw)):
        svg, _ = plug(0, 0, side)
        plugs.append(f'<g transform="translate({jx} {f(jy)}) scale({k * .8:.3f})">{svg}</g>')
    dx, dy = 13 * k * .8, 20 * k * .8
    g = [f'<rect y="56" width="{W}" height="{H - 56}" fill="url(#rails)"/>',
         cable(f'M-30 {jy + 190:.0f} C 60 {jy + 210:.0f}, {x - dx:.0f} {jy + 190:.0f}, {x - dx:.0f} {jy + dy:.0f}', w=17),
         cable(f'M{x + pw + dx:.0f} {jy + dy:.0f} C {x + pw + dx:.0f} {jy + 300:.0f}, {x + pw + 60} 660, {x + pw + 150} 900', w=17),
         f'<g filter="url(#drop)">{kit.place(bm.FACES["burr"](), x, y, pw)}</g>', *plugs]
    tx = 600
    g += [text(tx, 208, 'Fuzz', 44, INK, 700),
          text(tx, 248, 'Une saturation épaisse et rugueuse, au bord de la panne.', 17, SOFT, 500),
          text(tx, 272, 'Placée tôt, elle réagit au volume de la guitare.', 17, SOFT, 500)]
    # where it goes: the rig in small, the tried pedal in its place
    rig, sx = ['tn1', 'clamp', 'burr', 'ember', 'amp', 'orbit'], tx
    ry, sw = 376, 54
    prev = None
    wires, bodies = [], []
    for n in rig:
        if n == 'amp':
            iw, ih = 176, 176 * 180 / 548
            svg, _ = amp_forge(0, 0, 548, 180, 'A')
            bodies.append(f'<g transform="translate({sx} {f(ry - ih / 2)}) scale({iw / 548:.4f})">{svg}</g>')
        else:
            iw, ih = box(n, sw)
            bodies.append(pedal(n, sx + iw / 2, ry, sw))
            if n == 'burr':
                bodies.append(f'<rect x="{f(sx - 5)}" y="{f(ry - ih / 2 - 5)}" width="{f(iw + 10)}" height="{f(ih + 10)}" rx="7" fill="none" style="stroke:var(--ember-500)" stroke-width="2.5"/>')
        if prev:
            wires.append(cable(f'M{f(prev)} {ry} C {f(prev + 6)} {ry + 16}, {f(sx - 6)} {ry + 16}, {f(sx)} {ry}', w=3.5))
        prev = sx + iw
        sx += iw + 20
    g += wires + bodies
    # with / without, then keep
    by = 480
    g.append(f'<rect x="{tx}" y="{by}" width="196" height="44" rx="6" style="fill:var(--bg-100);stroke:var(--line-control)"/>'
             f'<rect x="{tx + 4}" y="{by + 4}" width="94" height="36" rx="4" style="fill:var(--bg-400)"/>'
             + text(tx + 51, by + 27.5, 'Avec', 15, INK, 700, 'middle') + text(tx + 147, by + 27.5, 'Sans', 15, SOFT, 600, 'middle'))
    g.append(button(tx + 212, by, 214, 44, 'Mettre à cette place', 15))
    # what is not on the board yet, standing in a row
    shelf = 690
    g.append(f'<rect y="{shelf - 14}" width="{W}" height="{H - shelf + 14}" fill="#07090c" fill-opacity=".93"/>')
    others = [n for n in ORDER if n not in rig]
    step = W / len(others)
    for i, n in enumerate(others):
        cx = step * (i + .5)
        w, h = box(n, 108)
        g.append(text(cx, shelf + 14, ROLE[n], 14, SOFT, 600, 'middle'))
        g.append(pedal(n, cx, shelf + 28 + h / 2, 108))
    return frame(''.join(g))


VIEWS = {'1-caisse': caisse, '2-place': place, '3-banc': banc}

if __name__ == '__main__':
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name, draw in VIEWS.items():
        with open(os.path.join(out, f'choix-{name}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(draw())
