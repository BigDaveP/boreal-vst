"""The TN-1 tuner pedal ("True North", CHROMATIC TUNER, rule R34), drawn with the pedal kit.

`face(state, parts)` is the whole pedal in its own units (440 x 778). With
parts='fixed' every light is drawn unlit and recorded as a lamp whose sprite is the
lit light with its halo (`Face.lamps`, all `body_off`): the CHECK LED, the two
arrows, the 21 meter LEDs (`led_-10` ... `led_10`, left to right), the sharp dot and
the seven segments of the digit (`seg_a` ... `seg_g`). The plugin lights them.

MODES is the scale printed under the meter: each label sits under an LED (its
offset from the centre LED), the 14 tuning modes in the order they are printed.

Two outputs on the right flank, as on the real pedal (rule R42): OUTPUT (muted
while tuning) above BYPASS (always heard), at heights JACK_Y. Each has a click
zone (`jack_output`, `jack_bypass`) and a lamp (`plug_output`, `plug_bypass`)
whose lit sprite is the board's plug in that jack, drawn at the face's scale, with
its cable falling out of the window's bottom (WINDOW_BOTTOM); the
bare jack nuts are part of the body, out of the box (OUTSIDE_W units wide).
"""
import math

import gear2
import kit
from kit import AMBER, FLAT, GREEN, RED, Face

W, H = kit.W, kit.H
WHITE = '#f2f3f4'         # print inside the window
OFF = {'r': '#2a1310', 'a': '#2b2210', 'g': '#0e2a22'}
LIT = {'r': RED, 'a': AMBER, 'g': GREEN}
GLOW = {'r': 'url(#kit-glowR)', 'a': 'url(#kit-glowA)', 'g': 'url(#kit-glowG)'}
CX, CY = 220.0, 560.0     # centre of the meter arcs
R_LED, R_TICK, R_TXT = 461.0, 438.0, 421.0
STEP = 2.2                # degrees between LEDs
LED_W, LED_H = 6.4, 16

# (label, offset of the LED it sits under), left to right: bass flat 3 ... 0, guitar flat 6 ... 0,
# chromatic flat 2 ... 0
MODES = [('3', -10), ('2', -9), (FLAT, -8), ('BASS', -7),
         ('6', -4), ('5', -3), ('4', -2), ('3', -1), ('2', 0), (FLAT, 1), ('GUITAR', 2),
         ('2', 6), (FLAT, 7), ('CHROMATIC', 8)]

DIGIT = (201, 150, 68)    # 7 segments: top left x, y and height
SEGMENTS = 'abcdefg'
SEG = {'0': 'abcdef', '1': 'bc', '2': 'abdeg', '3': 'abcdg', '4': 'bcfg', '5': 'acdfg', '6': 'acdefg', '7': 'abc',
       '8': 'abcdefg', '9': 'abcdfg', ' ': '', 'A': 'abcefg', 'b': 'cdefg', 'C': 'adef', 'd': 'bcdeg', 'E': 'adefg',
       'F': 'aefg', 'G': 'acdef'}

CHECK = (198, 41, 5.5)    # the CHECK LED: centre and radius
SHARP = (258, 212, 3)     # the sharp dot
ARROWS = {'flat_arrow': [(128, 37), (148, 45.5), (128, 54)],    # too low: points right, towards 0
          'sharp_arrow': [(312, 37), (292, 45.5), (312, 54)]}   # too high: points left
BUTTONS = {'stream_cent': (112, 'STREAM / CENT'), 'mode': (328, 'MODE')}
BUTTON_Y, BUTTON_W, BUTTON_H = 190, 60, 22
PITCH_Y = 241             # the PITCH triangles' centre line
PITCH = {'pitch_down': 112, 'pitch_up': 328}
SCREWS = ((44, 42, 20), (396, 42, -35), (44, 240, 65), (396, 240, 5))
# The output jacks' centre heights (the input jack is level with OUTPUT), and how far the bare nuts stand out
# of the box. On the board the face is 100 units wide (window3.BOARD) and the plugs are window3's; here they are
# drawn PLUG_SCALE times larger, the same size against the face.
JACK_Y = {'output': 303, 'bypass': 425}
PLUG_SCALE = W / 100
OUTSIDE_W = 28
WINDOW_BOTTOM = H + (870 - H) // 2   # the bottom of the window, with the face centred in it


def polar(r, deg):
    a = math.radians(deg)
    return CX + r * math.sin(a), CY - r * math.cos(a)


def arc_path(r, a0, a1):
    x0, y0 = polar(r, a0)
    x1, y1 = polar(r, a1)
    return f'M {x0:.2f} {y0:.2f} A {r} {r} 0 0 1 {x1:.2f} {y1:.2f}'


def led_colour(i):
    """Green in the centre, amber within 3 LEDs of it, red beyond."""
    d = abs(i)
    return 'g' if d == 0 else ('a' if d <= 3 else 'r')


LEDS = [(i, *polar(R_LED, i * STEP)) for i in range(-10, 11)]


def meter_led(i, on):
    c = led_colour(i)
    x, y = polar(R_LED, i * STEP)
    glow = f' filter="{GLOW[c]}"' if on else ''
    return (f'<rect x="{-LED_W / 2}" y="{-LED_H / 2}" width="{LED_W}" height="{LED_H}" rx="1.6" fill="{LIT[c] if on else OFF[c]}" '
            f'transform="translate({x:.2f} {y:.2f}) rotate({i * STEP:.2f})"{glow}/>')


def segment_points(s):
    """Slanted hexagonal segment s ('a' ... 'g') of the digit."""
    x, y, h = DIGIT
    w, t, g = h * .52, h * .12, h * .018
    k = math.tan(math.radians(7))

    def hseg(yy):
        return [(t / 2 + g, yy), (t + g, yy - t / 2), (w - t - g, yy - t / 2), (w - t / 2 - g, yy), (w - t - g, yy + t / 2), (t + g, yy + t / 2)]

    def vseg(xx, y0, y1):
        return [(xx, y0 + g), (xx + t / 2, y0 + t / 2 + g), (xx + t / 2, y1 - t / 2 - g), (xx, y1 - g), (xx - t / 2, y1 - t / 2 - g), (xx - t / 2, y0 + t / 2 + g)]

    pts = {'a': hseg(t / 2), 'g': hseg(h / 2), 'd': hseg(h - t / 2),
           'f': vseg(t / 2, t / 2, h / 2), 'e': vseg(t / 2, h / 2, h - t / 2),
           'b': vseg(w - t / 2, t / 2, h / 2), 'c': vseg(w - t / 2, h / 2, h - t / 2)}[s]
    return [(x + px + (h - py) * k, y + py) for px, py in pts]


def segment(s, on):
    p = ' '.join(f'{px:.2f},{py:.2f}' for px, py in segment_points(s))
    return f'<polygon points="{p}" fill="{RED if on else OFF["r"]}"{" filter=" + chr(34) + GLOW["r"] + chr(34) if on else ""}/>'


def check_led(on):
    x, y, r = CHECK
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{RED if on else OFF["r"]}"{" filter=" + chr(34) + GLOW["r"] + chr(34) if on else ""}/>'


def sharp_dot(on):
    x, y, r = SHARP
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{RED if on else OFF["r"]}"{" filter=" + chr(34) + GLOW["r"] + chr(34) if on else ""}/>'


def arrow(name, on):
    p = ' '.join(f'{x:g},{y:g}' for x, y in ARROWS[name])
    return f'<polygon points="{p}" fill="{AMBER if on else OFF["a"]}"{" filter=" + chr(34) + GLOW["a"] + chr(34) if on else ""}/>'


def _centre(points):
    xs, ys = [x for x, _ in points], [y for _, y in points]
    cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    return cx, cy, max(math.hypot(x - cx, y - cy) for x, y in points)


def screw(x, y, rot):
    return (f'<g transform="translate({x} {y}) rotate({rot})"><circle r="9.5" fill="url(#kit-screw)" stroke="#000" stroke-width=".8"/>'
            f'<rect x="-6" y="-1.1" width="12" height="2.2" fill="#15171a"/><rect x="-1.1" y="-6" width="2.2" height="12" fill="#15171a"/></g>')


def mode_scale(f):
    """The modes printed under the meter, each word starting under its LED."""
    for label, k in MODES:
        size = 9.5 if len(label) > 1 else 10.5
        wd = 92 if len(label) > 1 else 112
        deg = k * STEP
        if len(label) > 1:   # a word starts under its LED
            half = math.degrees(kit.text_width(label, size, 800, wd) / 2 / R_TXT)
            deg = k * STEP - math.degrees(2.2 / R_TXT) + half
        svg, _ = f.silk.arc(label, polar, R_TXT, deg, size, WHITE, width=wd)
        f.add(svg)


def cable_end(name):
    """Where the cable from output jack `name` ends, out of the window: the board's units, from the jack."""
    return 42, (WINDOW_BOTTOM + 60 - JACK_Y[name]) / PLUG_SCALE


def output_jack(name, on, cable=False):
    """The bare nut of output jack `name` ('output' or 'bypass'), with the plug in it when `on`. `cable`: and
    the board's cable from it, which hangs straight down from the plug, then drifts right."""
    plug = ''
    if on:
        plug, (x, y) = gear2.plug(0, 0, 'r')
        if cable:
            ex, ey = cable_end(name)
            fall = ey - y
            plug = gear2.cable(f'M{x} {y} C {x} {y + fall * .5:.2f}, {x + 5} {y + fall * .72:.2f}, {ex} {ey:.2f}') + plug
    return f'<g transform="translate({W} {JACK_Y[name]}) scale({PLUG_SCALE:g})">{gear2.jack_nut(3, 0)}{plug}</g>'


def face(state=None, parts='all', outside=False):
    """state (parts='all'): dict(lit=set of LED offsets, digit=str, sharp, flat_arrow, sharp_arrow, check,
    output='output' or 'bypass').
    `outside`: the jacks and the thumbscrew, which stand out of the box (previews)."""
    st = state or {}
    f = Face(W, H, parts)
    pal = 'cream'
    silk = kit.PAL[pal]['silk']
    f.add(kit.compact_shell(W, H, pal, 'tn1'))
    # window
    f.add('<rect x="18" y="16" width="404" height="250" rx="13" fill="#b9b19f"/>',
          '<path d="M 30 16.6 H 410" stroke="#fff" stroke-opacity=".6"/>',
          '<rect x="20" y="18" width="400" height="246" rx="11" fill="#d2cbbb"/>',
          '<rect x="22" y="20" width="396" height="242" rx="10" fill="url(#kit-glass)"/>')
    for x, y, r in SCREWS:
        f.add(screw(x, y, r))
    x, y, r = CHECK
    f.lamp('check', x, y, r + 3 * kit.GLOW_SD, check_led, st.get('check', False), body_off=True)
    f.text('CHECK', 210, 45.5, 12.5, anchor='start', fill=WHITE)
    for name in ARROWS:
        cx, cy, reach = _centre(ARROWS[name])
        f.lamp(name, cx, cy, reach + 3 * kit.GLOW_SD, lambda on, n=name: arrow(n, on), st.get(name, False), body_off=True)
    f.text('0', 220, 74, 10.5, fill=WHITE)
    f.text('−50', 58, 104, 11, fill=WHITE)
    f.text('+50', 382, 104, 11, fill=WHITE)
    # meter glass band
    a = 10 * STEP + 2.2
    ro, ri = R_LED + 13, R_LED - 13
    x0, y0 = polar(ro, -a)
    x1, y1 = polar(ro, a)
    x2, y2 = polar(ri, a)
    x3, y3 = polar(ri, -a)
    f.add(f'<path d="M {x0:.2f} {y0:.2f} A {ro} {ro} 0 0 1 {x1:.2f} {y1:.2f} L {x2:.2f} {y2:.2f} A {ri} {ri} 0 0 0 {x3:.2f} {y3:.2f} Z" fill="url(#kit-band)" stroke="#5a5e66" stroke-width="1"/>',
          f'<path d="{arc_path(ro - 2, -a + .4, a - .4)}" stroke="#fff" stroke-opacity=".22" stroke-width="1.2" fill="none"/>')
    lit = st.get('lit', set())
    led_reach = math.hypot(LED_W, LED_H) / 2 + 3 * 3
    for i, lx, ly in LEDS:
        f.lamp(f'led_{i}', lx, ly, led_reach, lambda on, i=i: meter_led(i, on), i in lit, body_off=True)
        tx, ty = polar(R_TICK, i * STEP)
        hgt = 9 if i % 5 == 0 else 6
        f.add(f'<rect x="-2.6" y="{-hgt / 2}" width="5.2" height="{hgt}" fill="{WHITE}" transform="translate({tx:.2f} {ty:.2f}) rotate({i * STEP:.2f})"/>')
    mode_scale(f)
    # digit and sharp dot
    on_segs = SEG[st.get('digit', ' ')]
    for s in SEGMENTS:
        cx, cy, reach = _centre(segment_points(s))
        f.lamp(f'seg_{s}', cx, cy, reach + 3 * kit.GLOW_SD, lambda on, s=s: segment(s, on), s in on_segs, body_off=True)
    x, y, r = SHARP
    f.lamp('sharp', x, y, r + 3 * kit.GLOW_SD, sharp_dot, st.get('sharp', False), body_off=True)
    f.text('#', 268, 216.5, 13, anchor='start', fill=WHITE)
    # buttons
    for name, (bx, label) in BUTTONS.items():
        f.text(label, bx, 181, 10.5, fill=WHITE)
        f.add(f'<rect x="{bx - BUTTON_W / 2:g}" y="{BUTTON_Y}" width="{BUTTON_W}" height="{BUTTON_H}" rx="4" fill="#050607"/>',
              f'<rect x="{bx - 28}" y="{BUTTON_Y + 1}" width="56" height="19" rx="3.5" fill="url(#kit-rubberBtn)"/>')
        f.hit(name, bx - BUTTON_W / 2, BUTTON_Y, BUTTON_W, BUTTON_H)
    # pitch legend: the two triangles are its buttons
    f.add(f'<polygon points="106,{PITCH_Y - 4} 118,{PITCH_Y - 4} 112,{PITCH_Y + 4}" fill="{WHITE}"/>',
          f'<polygon points="322,{PITCH_Y + 4} 334,{PITCH_Y + 4} 328,{PITCH_Y - 4}" fill="{WHITE}"/>')
    for name, px in PITCH.items():
        f.hit(name, px - 14, PITCH_Y - 12, 28, 24)
    pw = kit.text_width('PITCH', 11, 800, 112)
    f.add(f'<rect x="126" y="240" width="{220 - pw / 2 - 8 - 126:.2f}" height="1.6" fill="{WHITE}"/>',
          f'<rect x="{220 + pw / 2 + 8:.2f}" y="240" width="{314 - 220 - pw / 2 - 8:.2f}" height="1.6" fill="{WHITE}"/>')
    f.text('PITCH', 220, 245, 11, fill=WHITE)
    f.add('<path d="M 32 20 H 236 L 92 262 H 32 Q 22 262 22 252 V 30 Q 22 20 32 20 Z" fill="url(#kit-glare)"/>')
    if outside:
        f.add(kit.jacks(W, JACK_Y['output'] - 13, sides='l'))
    # the two outputs: the bare nuts (body) and the plug in the chosen one (lamps; the sprite holds the plug's
    # drop shadow and its cable, down to the window's bottom). On the board, window3 draws the cable.
    chosen = st.get('output', 'output')
    for name, y in JACK_Y.items():
        top, bottom = y - 70, WINDOW_BOTTOM + 6
        f.lamp(f'plug_{name}', W + 80, (top + bottom) / 2, (134, (bottom - top) / 2),
               lambda on, n=name: output_jack(n, on, cable=outside or parts == 'fixed'), chosen == name, body_off=True)
        f.hit(f'jack_{name}', W, y - 50, 100, 110)
    # silkscreen
    f.text('→ INPUT', 26, 316, 19, 800, 112, anchor='start', fill=silk)
    f.text('OUTPUT →', W - 26, JACK_Y['output'] + 13, 19, 800, 112, anchor='end', fill=silk)
    f.text('BYPASS →', W - 26, JACK_Y['bypass'] + 13, 19, 800, 112, anchor='end', fill=silk)
    f.text('True North', 25, 390, 50, 700, 125, anchor='start', fill=silk, spacing=-0.01)
    f.text('CHROMATIC TUNER', 28, 420, 12, 700, 112, anchor='start', fill=silk, spacing=0.12)
    f.text('TN-1', 200, 420, 22, 700, 100, anchor='start', fill=silk)
    kit.rubber_pad(f, pal, 'tn1')
    f.hit('pedal', *kit.treadle_rect(W, H))
    if outside:
        f.add(kit.thumbscrew(W, H))
    return f.done()
