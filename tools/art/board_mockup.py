"""Mockups of the board in two parts, before and after the amp: python3 tools/art/board_mockup.py <out dir>.

The signal snakes down the window: the first part runs left to right into the amp, on the right; the amp
feeds the cabinet, on its left; the cabinet's microphone feeds the second part, left to right again, out to
the volume. Writes one SVG per state of the board: playing, full, and with the pedal drawer open.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gear

gear.OUTLINE = True
import board_pedals  # noqa: E402
import kit  # noqa: E402
import tn1  # noqa: E402
import window3  # noqa: E402
from gear2 import (amp_forge, cab, cable, clamp_pedal, dc_jack, ember_pedal, f, loop, plug, silk,  # noqa: E402
                   vfd, vu)
from textpath import text_path  # noqa: E402
from tokens import resolve  # noqa: E402

WIN_W, WIN_H = 1200, 870
FRONT, STAGE, AFTER = (56, 322), (322, 604), (604, 870)   # y0, y1 of each zone
PEDAL_W, PEDAL_GAP = 100, 46                              # board units
SCALE_MAX = 1.12
STATE_LIT = dict(lit={-3}, digit='E', flat_arrow=True, check=True)

FACES = {
    'tn1': lambda: tn1.face(STATE_LIT), 'clamp': clamp_pedal, 'press': board_pedals.press, 'howl': board_pedals.howl,
    'warp': kit.warp, 'delve': board_pedals.delve, 'ember': ember_pedal, 'anvil': board_pedals.anvil,
    'burr': board_pedals.burr, 'tide': board_pedals.tide, 'orbit': board_pedals.orbit, 'wake': board_pedals.wake,
}
ROLES = {'press': 'Compresseur', 'howl': 'Wah', 'warp': 'Whammy', 'delve': 'Octaver', 'ember': 'Overdrive',
         'anvil': 'Distorsion métal', 'burr': 'Fuzz', 'tide': 'Chorus', 'orbit': 'Phaser', 'wake': 'Flanger',
         'clamp': 'Noise gate', 'tn1': 'Accordeur'}
JACK = {'warp': 163}                        # centre height of the side jacks, in face units
COMPACT = ('tn1', 'clamp', 'press', 'delve', 'wake')


def jack_height(name):
    return JACK.get(name, 303 if name in COMPACT else 199)


def label(x, y, text, size=12, color='var(--ink-100)', weight=700, anchor='start', width=100, spacing=0.0):
    return text_path(text, x, y, size, weight, width, anchor=anchor, spacing=spacing, style=f'fill:{color}')


def zone_title(y0, number, title, hint, strip=True):
    return (f'<rect x="0" y="{y0}" width="{WIN_W}" height="34" fill="#0b0e13" fill-opacity="{.96 if strip else 0}"/>'
            f'<circle cx="30" cy="{y0 + 19}" r="10" fill="none" style="stroke:var(--ember-500)" stroke-width="1.5"/>'
            + label(30, y0 + 23.2, str(number), 11.5, 'var(--ember-300)', 800, 'middle')
            + silk(48, y0 + 23.4, title, 12, 'var(--ink-100)', weight=800, anchor='start')
            + (label(1176, y0 + 23.4, hint, 11.5, 'var(--ink-300)', 500, 'end') if strip   # the amp's cable runs on the right
               else label(206, y0 + 23.4, hint, 11.5, 'var(--ink-300)', 500)))


def ghost(x, y, w, h, text, hot=False):
    """An empty place where a pedal can be dropped; `hot` while one is held over it."""
    c = 'var(--ember-500)' if hot else 'var(--ink-300)'
    return (f'<rect x="{f(x)}" y="{f(y)}" width="{f(w)}" height="{f(h)}" rx="8" style="fill:{c};stroke:{c}" fill-opacity="{.16 if hot else .04}" '
            f'stroke-opacity="{1 if hot else .5}" stroke-width="{2 if hot else 1.4}" stroke-dasharray="7 6"/>'
            + label(x + w / 2, y + h / 2 + 4, '+', 30, c, 400, 'middle')
            + label(x + w / 2, y + h / 2 + 26, text, 10.5, c, 600, 'middle'))


def board(names, zone, enter, leave, slot=None, scale_max=SCALE_MAX):
    """One part of the pedalboard. `enter(x, y)` and `leave(x, y)` give the path that brings the signal to the
    first plug and takes it from the last. `slot`: (text, hot), an empty place after the last pedal.
    Returns the drawing."""
    y0, y1 = zone
    faces = [FACES[n]() for n in names]
    widths = [PEDAL_W if fc.w == kit.W else 141 for fc in faces]
    total = sum(widths) + PEDAL_GAP * (len(widths) - 1)
    room = total + (PEDAL_GAP + PEDAL_W if slot else 0)
    scale = min(scale_max, (WIN_W - 132) / room)
    height = 177 * scale
    left, top = (WIN_W - room * scale) / 2, y0 + 36 + (y1 - y0 - 46 - height) / 2
    at = lambda x, y: (left + x * scale, top + y * scale)
    behind, pedals, front, ends, x = [], [], [], [], 0
    for name, face, w in zip(names, faces, widths):
        k = w / face.w
        jy = round(jack_height(name) * k)
        behind.append(dc_jack(x + w / 2, 0))
        pedals.append(kit.place(face, x, 0, w))
        pair = []
        for side, jx in (('l', x), ('r', x + w)):
            svg, end = plug(jx, jy, side)
            front.append(svg)
            pair.append(end)
        ends.append(pair)
        x += w + PEDAL_GAP
    for (_, a), (b, _) in zip(ends, ends[1:]):
        behind.append(loop(a, b, depth=44))
    g = [cable(enter(*at(*ends[0][0])), w=7 * scale), cable(leave(*at(*ends[-1][1])), w=7 * scale)]
    g.append(f'<g transform="translate({left:.2f} {top:.2f}) scale({scale:.4f})">' + ''.join(behind)
             + '<g filter="url(#drop)">' + ''.join(pedals) + '</g>' + ''.join(front) + '</g>')
    if slot:
        g.append(ghost(*at(total + PEDAL_GAP, 0), PEDAL_W * scale, height, *slot))
    return ''.join(g)


def floor_back(zone):
    y0, y1 = zone
    return (f'<rect x="0" y="{y0}" width="{WIN_W}" height="{y1 - y0}" fill="url(#rails)"/>')


HEAD_AT, HEAD_SCALE = (560, 372), 1.09
CAB_AT, CAB_SIZE = (64, 366), (440, 218)


def stage():
    x, y = HEAD_AT
    head, (jx, jy) = amp_forge(0, 0, 548, 180, 'A')
    cx, cy = CAB_AT
    cw, ch = CAB_SIZE
    speaker = cable(f'M{x + 24} {y + 120} C {x - 20} {y + 120}, {x - 10} {y + 150}, {cx + cw - 20} {y + 150}', w=8)
    return (speaker + cab(cx, cy, cw, ch, 'forge', (.42, .5))
            + f'<g transform="translate({x} {y}) scale({HEAD_SCALE})">{head}</g>'), (x + jx * HEAD_SCALE, y + jy * HEAD_SCALE)


def drawer(held):
    """The pedal drawer, over the amp: both parts of the board stay in sight."""
    y0, y1 = STAGE
    g = [f'<rect x="0" y="{y0}" width="{WIN_W}" height="{y1 - y0}" fill="#0a0d12" fill-opacity=".97"/>',
         f'<line x1="0" y1="{y0 + .5}" x2="{WIN_W}" y2="{y0 + .5}" style="stroke:var(--ember-500)"/>',
         silk(24, y0 + 27, 'PÉDALES', 13, 'var(--ink-100)', weight=800, anchor='start'),
         label(1176, y0 + 27, 'Glisse une pédale où tu veux. Double-clic : elle va à sa place habituelle.', 11.5, 'var(--ink-300)', 500, 'end')]
    groups = [('AVANT L’AMPLI', ['tn1', 'clamp', 'press', 'howl', 'warp', 'delve', 'ember', 'anvil', 'burr']),
              ('APRÈS L’AMPLI', ['tide', 'orbit', 'wake'])]
    pw, step, x = 70, 91, 30
    for title, names in groups:
        x0 = x
        for n in names:
            face = FACES[n]()
            w = pw if face.w == kit.W else 80
            y = y0 + 76 + (124 - w * face.h / face.w) / 2
            if n == held:
                g.append(f'<rect x="{x}" y="{y0 + 76}" width="{pw}" height="124" rx="7" fill="none" style="stroke:var(--ink-300)" stroke-dasharray="5 5" stroke-opacity=".6"/>')
            else:
                g.append(f'<g filter="url(#dropsm)">{kit.place(face, x - (w - pw) / 2, y, w)}</g>')
            g.append(label(x + pw / 2, y0 + 222, 'TN-1' if n == 'tn1' else n.upper(), 11, 'var(--ink-100)', 700, 'middle'))
            g.append(label(x + pw / 2, y0 + 238, ROLES[n], 10, 'var(--ink-300)', 500, 'middle'))
            x += step
        g.append(silk(x0, y0 + 57, title, 10, 'var(--ember-300)', weight=800, anchor='start'))
        g.append(f'<line x1="{x0}" y1="{y0 + 64}" x2="{x - step + pw}" y2="{y0 + 64}" style="stroke:var(--line-control)"/>')
        x += 30
    return ''.join(g)


def button(x, y, w, text, active=False):
    return (f'<rect x="{x}" y="{y}" width="{w}" height="26" rx="5" style="fill:{"var(--ember-500)" if active else "var(--bg-200)"};stroke:var(--line-control)"/>'
            + label(x + w / 2, y + 17, text, 11.5, 'var(--gear-ink)' if active else 'var(--ink-100)', 700, 'middle'))


def window(front, after, front_slot=None, after_slot=None, held=None):
    mic = (CAB_AT[0] + 214, CAB_AT[1] + 71)     # tail of the microphone in front of the cabinet
    amp, (jx, jy) = stage()
    into_front = lambda x, y: f'M-20 {y + 52:.1f} C 20 {y + 60:.1f}, {x:.1f} {y + 60:.1f}, {x:.1f} {y:.1f}'
    def to_amp(x, y):
        low = FRONT[1] - 8                       # under the pedals, clear of the empty place
        run = '' if x > 1000 else f'C {x:.1f} {low}, {x + 30:.1f} {low}, {x + 90:.1f} {low} L 1090 {low} '
        start = f'{x:.1f} {y + 60:.1f}' if not run else f'1150 {low}'
        return f'M{x:.1f} {y:.1f} {run}C {start}, 1184 {STAGE[0] + 10}, 1184 {STAGE[0] + 80} S 1180 {jy:.1f}, {jx:.1f} {jy:.1f}'

    from_mic = lambda x, y: (f'M{mic[0]} {mic[1]} C {mic[0] + 50} {mic[1] - 8}, {mic[0] + 40} {AFTER[0] - 60}, {mic[0] - 20} {AFTER[0] + 40} '
                             f'S {x:.1f} {y + 90:.1f}, {x:.1f} {y:.1f}')
    to_out = lambda x, y: f'M{x:.1f} {y:.1f} C {x:.1f} {y + 60:.1f}, 1150 {y + 60:.1f}, 1220 {y + 40:.1f}'
    g = [f'<rect x="0" y="0" width="{WIN_W}" height="{WIN_H}" style="fill:var(--bg-000)"/>',
         floor_back(FRONT), floor_back(AFTER),
         amp,
         board(front, FRONT, into_front, to_amp, front_slot),
         window3.plug_front(jx, jy)]
    g.append(board(after, AFTER, from_mic, to_out, after_slot, .98))
    if held:
        g.append(drawer(held))
    g += [zone_title(FRONT[0], 1, 'AVANT L’AMPLI', 'Guitare → pédales → entrée de l’ampli')]
    if not held:
        g.append(zone_title(STAGE[0], 2, 'AMPLI ET BAFFLE', 'Ampli → baffle → micro', strip=False))
    g += [zone_title(AFTER[0], 3, 'APRÈS L’AMPLI', 'Micro → pédales → sortie, en stéréo'),
          window3.topbar(WIN_W, step3=True), vfd(*window3.VFD[:4], '07 DROP C CHUG', window3.VFD[4]),
          vu(*window3.VU_IN, .45, 'IN'), vu(*window3.VU_OUT, .68, 'OUT'),
          button(806, 15, 92, 'Pédales', active=held is not None)]
    if held:   # the pedal under the pointer
        g.append(f'<g transform="translate(690 548) rotate(-5)"><g filter="url(#drop)">{kit.place(FACES[held](), 0, 0, 104)}</g></g>'
                 '<path d="M752 640 l0 26 l6 -6 l5 11 l5 -2 l-5 -11 l9 0 Z" fill="#fff" stroke="#000" stroke-width="1.4"/>')
    defs = window3.DEFS.replace('</defs>', window3.FADE_DOWN + '</defs>')
    return resolve(f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIN_W}" height="{WIN_H}" viewBox="0 0 {WIN_W} {WIN_H}">{defs}{"".join(g)}</svg>\n')


STATES = {
    'jeu': dict(front=['tn1', 'clamp', 'howl', 'ember', 'anvil'], after=['tide', 'orbit'],
                front_slot=('Ajouter', False), after_slot=('Ajouter', False)),
    'plein': dict(front=['tn1', 'clamp', 'press', 'howl', 'warp', 'delve', 'ember', 'anvil', 'burr'],
                  after=['tide', 'orbit', 'wake']),
    'tiroir': dict(front=['tn1', 'clamp', 'ember'], after=['orbit'], front_slot=('Avant l’ampli', False),
                   after_slot=('Déposer ici', True), held='tide'),
}

if __name__ == '__main__':
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for state, kw in STATES.items():
        with open(os.path.join(out, f'pedalier-{state}.svg'), 'w', encoding='utf-8') as fh:
            fh.write(window(**kw))
