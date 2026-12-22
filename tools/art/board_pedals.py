"""The pedals that join TN-1, CLAMP and EMBER on the board, drawn with the pedal kit (rule R39).

Before the amp: PRESS (compressor), HOWL (wah), WARP (`kit.warp`), DELVE (octaver), ANVIL (metal
distortion), BURR (fuzz). After it: TIDE (chorus), ORBIT (phaser), WAKE (flanger). Every face is
440 x 778 units, WARP's 620 x 700. `export.py` exports those the engine plays: TIDE, ORBIT, WAKE.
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


def press(vals=(.55, .35, .6), on=True, parts='all', outside=False):
    """PRESS, the compressor."""
    return _compact('press', 'sage', 'PRESS', 'COMPRESSOR', 'PR-1',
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


def _wave(x0, x1, y, amp, periods, phase=0.0):
    n = 96
    return 'M' + ' L'.join(f'{x0 + (x1 - x0) * i / n:.1f} {y - amp * math.sin(2 * math.pi * (periods * i / n + phase)):.1f}'
                           for i in range(n + 1))


def tide(vals=(.35, .55, .5), on=True, parts='all', outside=False):
    """TIDE, the chorus: RATE, DEPTH, MIX."""
    f = _stomp('tide', 'sea', on, parts, outside)
    w = f.w
    rate, depth, mix = vals
    _label_knob(f, 'RATE', 112, 140, 50, rate, 'cream', CREAM_INK)
    _label_knob(f, 'DEPTH', w - 112, 140, 50, depth, 'cream', CREAM_INK)
    _label_knob(f, 'MIX', w / 2, 236, 38, mix, 'cream', CREAM_INK, 15)
    for k in range(4):
        f.add(f'<path d="{_wave(42, w - 42, 318 + 15 * k, 9, 2, .09 * k)}" fill="none" stroke="{CREAM_INK}" '
              f'stroke-opacity="{.95 - .2 * k:.2f}" stroke-width="4" stroke-linecap="round"/>')
    f.text('TIDE', w / 2, 466, 84, 800, 125, fill=CREAM_INK, spacing=.04)
    f.text('CHORUS', w / 2, 508, 15, 700, 112, fill=CREAM_INK, spacing=.24)
    return f.done()


def orbit(vals=(.4, .6, .35), on=True, parts='all', outside=False):
    """ORBIT, the phaser: a large RATE, DEPTH and FEEDBACK."""
    f = _stomp('orbit', 'indigo', on, parts, outside)
    w = f.w
    rate, depth, feedback = vals
    cx, cy = w / 2, 172
    for i, r in enumerate((92, 108, 124)):
        a = math.radians(-60 + 95 * i)
        f.add(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="none" stroke="{CREAM_INK}" stroke-opacity="{.75 - .2 * i:.2f}" stroke-width="2.4"/>',
              f'<circle cx="{cx + r * math.cos(a):.1f}" cy="{cy + r * math.sin(a):.1f}" r="{8 - i}" fill="{CREAM_INK}"/>')
    f.knob('RATE', cx, cy, 72, rate, 'cream')
    f.text('RATE', 54, 58, 17, 800, 112, fill=CREAM_INK, spacing=.04)
    _label_knob(f, 'DEPTH', 84, 372, 38, depth, 'cream', CREAM_INK, 15)
    _label_knob(f, 'FEEDBACK', w - 84, 372, 38, feedback, 'cream', CREAM_INK, 15)
    f.text('ORBIT', w / 2, 486, 70, 800, 125, fill=CREAM_INK, spacing=.03)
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
