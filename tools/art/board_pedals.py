"""The pedals that join TN-1, CLAMP and EMBER on the board, drawn with the pedal kit (rule R39).

Before the amp: TAMP (compressor), HOWL (wah), WARP (`kit.warp`), DELVE (octaver), ANVIL (metal
distortion), BURR (fuzz). After it: RIME (chorus), WHORL (phaser), WAKE (flanger). Every face is
440 x 778 units, WARP's 620 x 700. `export.py` exports those the engine plays: RIME, WHORL, WAKE.
"""
import math

import kit
from kit import CREAM_INK, INK, PAL
from textpath import text_path


def _label_knob(f, label, x, y, r, v, style, ink, size=17):
    """A knob under its label."""
    f.text(label, x, y - r - 22, size, 800, 112, fill=ink, spacing=.04)
    f.knob(label, x, y, r, v, style)


def _led(f, x, y, on, r=8):
    f.lamp('led', x, y, kit.led_reach(r), lambda lit: kit.led(x, y, r, lit), on)


def _compact(name, pal, title, role, code, knobs, on, parts, outside, size=58):
    """Compact enclosure: knobs above, the hinged rubber treadle is the switch. `knobs`: label, value."""
    f = kit.Face(kit.W, kit.H, parts)
    w, h, s = f.w, f.h, PAL[pal]['silk']
    f.add(kit.compact_shell(w, h, pal, name))
    if outside:
        f.add(kit.jacks(w, 290))
    n = len(knobs)
    r = {2: 50, 3: 42, 4: 34}[n]
    style = 'black' if s == INK else 'cream'
    for i, (label, v) in enumerate(knobs):
        _label_knob(f, label, w * (2 * i + 1) / (2 * n), 158, r, v, style, s, {2: 17, 3: 15, 4: 13}[n])
    _led(f, w / 2, 236, on, 7)
    f.text(title, 25, 390, size, 800, 125, anchor='start', fill=s, spacing=.01)
    f.text(role, 28, 420, 12, 700, 112, anchor='start', fill=s, spacing=.12)
    f.text(code, w - 26, 420, 22, 700, 100, anchor='end', fill=s)
    kit.rubber_pad(f, pal, name)
    f.hit('treadle', *kit.treadle_rect(w, h))
    if outside:
        f.add(kit.thumbscrew(w, h))
    return f.done()


def tamp(vals=(.55, .35, .6), on=True, parts='all', outside=False):
    """TAMP, the compressor."""
    return _compact('tamp', 'sage', 'TAMP', 'COMPRESSOR', 'TP-1',
                    list(zip(('SUSTAIN', 'ATTACK', 'LEVEL'), vals)), on, parts, outside)


def delve(vals=(.7, .6, .2), on=True, parts='all', outside=False):
    """DELVE, the octaver."""
    return _compact('delve', 'plum', 'DELVE', 'OCTAVER', 'DV-1',
                    list(zip(('DRY', '−1 OCT', '−2 OCT'), vals)), on, parts, outside)


def wake(vals=(.25, .6, .5, .5), on=True, parts='all', outside=False):
    """WAKE, the flanger."""
    return _compact('wake', 'rose', 'WAKE', 'FLANGER', 'WK-1',
                    list(zip(('RATE', 'DEPTH', 'REGEN', 'MIX'), vals)), on, parts, outside)


def _stomp(name, pal, on, parts, outside, jack_y=186):
    """Die-cast box with a chrome footswitch; returns the face, still open."""
    f = kit.Face(kit.W, kit.H, parts)
    f.add(kit.stomp_shell(f.w, f.h, pal, name))
    if outside:
        f.add(kit.jacks(f.w, jack_y))
    _led(f, f.w / 2, 566, on)
    f.add(kit.footswitch(f.w / 2, 672, 1.15))
    f.hit('footswitch', f.w / 2 - 80, 592, 160, 160)
    return f


def anvil(vals=(.55, .8, .6, .45), on=True, parts='all', outside=False):
    """ANVIL, the metal distortion: LEVEL, GAIN, LOW, HIGH."""
    f = _stomp('anvil', 'char', on, parts, outside)
    w = f.w
    for i, (label, v) in enumerate(zip(('LEVEL', 'GAIN', 'LOW', 'HIGH'), vals)):
        _label_knob(f, label, (118, w - 118)[i % 2], 132 + 158 * (i // 2), 46, v, 'cream', CREAM_INK)
    # riveted steel plate behind the name
    f.add(f'<rect x="34" y="368" width="{w - 68}" height="122" rx="8" fill="#0c0d0f" opacity=".55"/>',
          f'<rect x="36" y="370" width="{w - 72}" height="116" rx="7" fill="url(#kit-chromeNut)"/>',
          f'<rect x="36" y="370" width="{w - 72}" height="116" rx="7" fill="#1a1d20" opacity=".18"/>')
    for x in (54, w - 54):
        for y in (388, 468):
            f.add(f'<circle cx="{x}" cy="{y}" r="6" fill="url(#kit-screw)" stroke="#2b2e33"/>')
    f.text('ANVIL', w / 2, 440, 62, 900, 125, fill=INK, spacing=.02)
    f.text('METAL DISTORTION', w / 2, 468, 13, 800, 112, fill=INK, spacing=.12)
    return f.done()


def burr(vals=(.8, .55, .5), on=True, parts='all', outside=False):
    """BURR, the fuzz: FUZZ, LEVEL, TONE."""
    f = _stomp('burr', 'mustard', on, parts, outside)
    w = f.w
    fuzz, level, tone = vals
    _label_knob(f, 'FUZZ', 122, 146, 58, fuzz, 'black', INK, 18)
    _label_knob(f, 'LEVEL', w - 122, 146, 58, level, 'black', INK, 18)
    _label_knob(f, 'TONE', w / 2, 278, 36, tone, 'black', INK, 15)
    f.text('BURR', w / 2, 418, 84, 900, 125, fill=INK, spacing=.02)
    f.text('FUZZ', w / 2, 516, 15, 800, 112, fill=INK, spacing=.3)
    # a square, torn wave under the name
    pts = [(46, 474)]
    for i in range(12):
        x, y = 46 + i * 29, (450, 484)[i % 2]
        pts += [(x + 4, y), (x + 14, y + (3 if i % 3 else -4)), (x + 25, y)]
    f.add('<path d="M' + ' L'.join(f'{x} {y}' for x, y in pts) + f'" fill="none" stroke="{INK}" stroke-width="5" stroke-linejoin="round"/>')
    return f.done()


def _frost(x0, x1, y):
    """A bare twig, and the rime the wind built on it: needles that lean one way, longest at the middle."""
    def twig(x):
        return y + 7 * math.sin(math.pi * (x - x0) / (x1 - x0) * 1.6)
    n = 31
    needles, barbs = [], []
    for i in range(n):
        x = x0 + 12 + (x1 - x0 - 24) * i / (n - 1)
        up = i % 2 == 0
        long = (13 + 25 * math.sin(math.pi * i / (n - 1))) * (1, .62, .84, .7)[i % 4]
        a = math.radians(-62 if up else 62)
        tip = x + long * math.cos(a), twig(x) + long * math.sin(a)
        needles.append(f'M{x:.1f} {twig(x):.1f} L{tip[0]:.1f} {tip[1]:.1f}')
        if long > 21:
            for side in (-1, 1):
                mx, my = x + .55 * long * math.cos(a), twig(x) + .55 * long * math.sin(a)
                b = a + side * math.radians(48)
                barbs.append(f'M{mx:.1f} {my:.1f} l{.3 * long * math.cos(b):.1f} {.3 * long * math.sin(b):.1f}')
    line = 'M' + ' L'.join(f'{x0 + (x1 - x0) * i / 48:.1f} {twig(x0 + (x1 - x0) * i / 48):.1f}' for i in range(49))
    return [f'<path d="{d}" fill="none" stroke="{CREAM_INK}" stroke-opacity="{o}" stroke-width="{sw}" stroke-linecap="round"/>'
            for d, o, sw in ((' '.join(barbs), .7, 2.2), (' '.join(needles), .85, 3), (line, .95, 4.5))]


def _whorl(cx, cy, r0, r1, turns, start):
    """A spiral that opens from the knob, thinner and fainter as it goes."""
    n = 6 * round(12 * turns)
    def at(i):
        a = start + 2 * math.pi * turns * i / n
        r = r0 + (r1 - r0) * i / n
        return f'{cx + r * math.cos(a):.1f} {cy + r * math.sin(a):.1f}'
    out = []
    for k in range(0, n, 6):
        t = k / n
        out.append('<path d="M' + ' L'.join(at(i) for i in range(k, min(k + 6, n) + 1)) + f'" fill="none" stroke="{CREAM_INK}" '
                   f'stroke-opacity="{.95 - .6 * t:.2f}" stroke-width="{5.2 - 3 * t:.1f}"/>')
    return out


def rime(vals=(.35, .55, .5), on=True, parts='all', outside=False):
    """RIME, the chorus: RATE, DEPTH, MIX."""
    f = _stomp('rime', 'sea', on, parts, outside)
    w = f.w
    rate, depth, mix = vals
    _label_knob(f, 'RATE', 112, 140, 50, rate, 'cream', CREAM_INK)
    _label_knob(f, 'DEPTH', w - 112, 140, 50, depth, 'cream', CREAM_INK)
    _label_knob(f, 'MIX', w / 2, 236, 38, mix, 'cream', CREAM_INK, 15)
    f.add(*_frost(42, w - 42, 338))
    f.text('RIME', w / 2, 466, 84, 800, 125, fill=CREAM_INK, spacing=.04)
    f.text('CHORUS', w / 2, 508, 15, 700, 112, fill=CREAM_INK, spacing=.24)
    return f.done()


def whorl(vals=(.4, .6, .35), on=True, parts='all', outside=False):
    """WHORL, the phaser: a large RATE, DEPTH and FEEDBACK."""
    f = _stomp('whorl', 'indigo', on, parts, outside)
    w = f.w
    rate, depth, feedback = vals
    cx, cy = w / 2, 172
    f.add(*_whorl(cx, cy, 84, 126, 2.25, math.radians(-150)))
    f.knob('RATE', cx, cy, 72, rate, 'cream')
    f.text('RATE', 54, 58, 17, 800, 112, fill=CREAM_INK, spacing=.04)
    _label_knob(f, 'DEPTH', 84, 372, 38, depth, 'cream', CREAM_INK, 15)
    _label_knob(f, 'FEEDBACK', w - 84, 372, 38, feedback, 'cream', CREAM_INK, 15)
    f.text('WHORL', w / 2, 484, 65, 800, 125, fill=CREAM_INK, spacing=.03)
    f.text('PHASER', w / 2, 518, 15, 700, 112, fill=CREAM_INK, spacing=.24)
    return f.done()


def howl(vals=(.5,), on=True, parts='all', outside=False):
    """HOWL, the wah: the rocking treadle is its control."""
    f = kit.Face(kit.W, kit.H, parts)
    w, h = f.w, f.h
    f.add(kit.stomp_shell(w, h, 'coal', 'howl'))
    if outside:
        f.add(kit.jacks(w, 186))
    x, y, tw, th = 44, 30, w - 88, 590
    f.add(f'<rect x="{x - 5}" y="{y - 3}" width="{tw + 10}" height="{th + 12}" rx="20" fill="#000" opacity=".75"/>',
          f'<rect x="{x}" y="{y}" width="{tw}" height="{th}" rx="17" fill="url(#kit-chromeNut)"/>',
          f'<rect x="{x + 9}" y="{y + 9}" width="{tw - 18}" height="{th - 18}" rx="11" fill="url(#kit-pad)"/>',
          f'<rect x="{x + 9}" y="{y + 9}" width="{tw - 18}" height="{th - 18}" rx="11" fill="#000" filter="{kit.rubber("howl")}"/>')
    yy = y + 30
    while yy < y + th - 26:
        if not 262 < yy < 392:
            f.add(f'<rect x="{x + 30}" y="{yy}" width="{tw - 60}" height="8" rx="4" fill="#000" opacity=".6"/>',
                  f'<rect x="{x + 30}" y="{yy - 2}" width="{tw - 60}" height="1.8" rx=".9" fill="#fff" opacity=".16"/>')
        yy += 20
    f.add(text_path('HOWL', w / 2, 352, 64, 900, 125, spacing=.05, style='fill:#000;fill-opacity:.8'))
    f.text('HOWL', w / 2, 349, 64, 900, 125, fill='url(#kit-chromeNut)', spacing=.05)
    for sx in (x - 2, x + tw + 2):
        f.add(f'<circle cx="{sx}" cy="{y + th / 2}" r="13" fill="url(#kit-chromeDome)" stroke="#2b2e33"/>')
    _led(f, w / 2, 660, on)
    f.text('WAH', 40, 736, 24, 800, 112, anchor='start', fill=CREAM_INK, spacing=.14)
    f.text('HW-1', w - 40, 736, 22, 700, 100, anchor='end', fill=CREAM_INK)
    f.hit('treadle', x, y, tw, th)
    return f.done()
