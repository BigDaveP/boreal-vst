"""The "Atelier" settings panel (rule R43): a brushed steel plate with four screws, the well of the live input
ladder, an engraved rule, and the sprites the interface lays on it: latching buttons, arrow buttons, the
ladder's lit segments and the calibration mark. No text here: the interface paints it, in its language.

Units are logical pixels at 100 %, from the panel's top left corner. Every id starts with `atelier-`: a page
also carries the definitions of the whole kit, and a shared id draws one of the two white.
"""
from gear import f

W, H = 520, 504
# under the cog, against the window's right edge
X, Y = 664, 64

EMBER, INK2, INK3 = '#ff7a1a', '#a7b0bc', '#6f7a88'
GREEN, AMBER, RED = '#3fe0b0', '#ffb21f', '#ff4a3a'

# The ladder: 32 segments of 1.5 dB, 8 px wide and 2 px apart, from -48 to 0 dBFS.
LADDER = (28, 130, 318, 12)      # x, y, w, h
LADDER_DB = (-48, 0)
SEGMENTS, SEG_W, SEG_GAP = 32, 8, 2
SEG_GLOW = 6                     # room around a lit segment for its glow
TICKS = (-48, -36, -24, -12, -6, 0)

RULE_Y = 214
PAD = 2                          # room around a button for its edge
STEP = 28                        # side of an arrow button
LATCH = (40, 26)                 # the sprite's button; the interface stretches its middle
LABEL_X, CONTROL_X = 28, 200     # columns of the labels and of the controls
ROWS = {'input': 236, 'a4': 284, 'vu': 328, 'scale': 384, 'lang': 432}

# The displays: x, y, w, h, dot size.
VFDS = {'cal': (368, 122, 124, 28, 1.9),
        'a4': (CONTROL_X + 31, ROWS['a4'] - 1, 96, 30, 1.5),
        'vu': (CONTROL_X + 31, ROWS['vu'] - 1, 96, 30, 1.5)}


def _steel():
    """The plate's colour, from top to bottom: #23262b to #15171a, with the faint warm and cool bands that
    brushed steel takes from the light of a room."""
    top, bottom = (0x23, 0x26, 0x2b), (0x15, 0x17, 0x1a)
    warm, cool, plain = (2, -1, 1), (-2, 1, -1), (0, 0, 0)
    bands = ((0, plain), (55, warm), (90, warm), (125, cool), (165, cool), (200, warm), (270, warm), (305, cool),
             (340, cool), (375, warm), (415, warm), (445, cool), (475, cool), (H, warm))
    stops = []
    for y, tint in bands:
        rgb = (round(a + (b - a) * y / H + t) for a, b, t in zip(top, bottom, tint))
        stops.append(f'<stop offset="{y / H:.4f}" stop-color="#{"".join(f"{c:02x}" for c in rgb)}"/>')
    return f'<linearGradient id="atelier-steel" x1="0" y1="0" x2="0" y2="1">{"".join(stops)}</linearGradient>'


DEFS = f'''<defs>
{_steel()}
<filter id="atelier-shadow" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="14"/></filter>
<filter id="atelier-brush" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="0.003 0.9" numOctaves="2" seed="4"/><feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 .13 -.02"/><feComposite in2="SourceGraphic" operator="in"/></filter>
<filter id="atelier-glow" x="-100%" y="-100%" width="300%" height="300%"><feGaussianBlur stdDeviation="1.6"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>
<linearGradient id="atelier-raised" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2c323b"/><stop offset="1" stop-color="#1d2128"/></linearGradient>
<linearGradient id="atelier-sunk" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity=".45"/><stop offset=".3" stop-color="#000" stop-opacity="0"/></linearGradient>
<linearGradient id="atelier-chrome" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f4f6f8"/><stop offset=".45" stop-color="#9aa0a8"/><stop offset=".55" stop-color="#6c727a"/><stop offset="1" stop-color="#c9cdd2"/></linearGradient>
</defs>'''


def screw(x, y, rot, r=3.6):
    return (f'<g transform="translate({x} {y}) rotate({rot})"><circle r="{r}" fill="url(#atelier-chrome)" stroke="#000" '
            f'stroke-opacity=".7" stroke-width=".6"/>'
            f'<rect x="{f(-r * .65)}" y="-.6" width="{f(r * 1.3)}" height="1.2" fill="#202327"/></g>')


def ladder_x(db):
    """Where `db` (dBFS) is on the ladder."""
    x, _, w, _ = LADDER
    lo, hi = LADDER_DB
    return x + w * (db - lo) / (hi - lo)


def segment_color(i):
    db = LADDER_DB[0] + (LADDER_DB[1] - LADDER_DB[0]) * (i + .5) / SEGMENTS
    return GREEN if db < -12 else AMBER if db < -3 else RED


def segment(x, y, fill, extra=''):
    return f'<rect x="{x}" y="{y}" width="{SEG_W}" height="{LADDER[3]}" rx=".8" fill="{fill}"{extra}/>'


def panel():
    """The plate, the ladder dark in its well with its ticks, the engraved rule and the screws."""
    g = [f'<rect width="{W}" height="{H}" rx="6" fill="url(#atelier-steel)"/>',
         f'<rect width="{W}" height="{H}" rx="6" fill="#fff" filter="url(#atelier-brush)"/>',
         f'<rect x=".5" y=".5" width="{W - 1}" height="{H - 1}" rx="6" fill="none" stroke="#fff" stroke-opacity=".10"/>']
    for x, y, rot in ((12, 12, 20), (W - 12, 12, -35), (12, H - 12, 65), (W - 12, H - 12, 5)):
        g.append(screw(x, y, rot))
    x, y, w, h = LADDER
    assert SEGMENTS * (SEG_W + SEG_GAP) - SEG_GAP == w
    g.append(f'<rect x="{x - 6}" y="{y - 6}" width="{w + 12}" height="{h + 12}" rx="3" fill="#06080a" stroke="#000"/>')
    g += [segment(x + i * (SEG_W + SEG_GAP), y, segment_color(i), ' opacity=".12"') for i in range(SEGMENTS)]
    g += [f'<rect x="{f(ladder_x(db) - .4)}" y="{y + h + 3}" width=".8" height="3" fill="{INK3}"/>' for db in TICKS]
    g.append(f'<rect x="28" y="{RULE_Y}" width="{W - 56}" height="1" fill="#000" opacity=".75"/>'
             f'<rect x="28" y="{RULE_Y + 1}" width="{W - 56}" height="1" fill="#fff" opacity=".07"/>')
    return ''.join(g)


SHADOW_PAD = 54   # three deviations of the blur and its 10 px drop


def shadow():
    return f'<rect y="10" width="{W}" height="{H}" rx="6" fill="#000" opacity=".7" filter="url(#atelier-shadow)"/>'


def raised(w, h):
    """A button at rest, its top left corner at the origin."""
    return (f'<rect width="{w}" height="{h}" rx="3" fill="url(#atelier-raised)" stroke="#000" stroke-opacity=".9"/>'
            f'<rect x="1" y="1" width="{w - 2}" height="1" fill="#fff" opacity=".14"/>')


def pushed(w, h):
    """A latching button pushed in: dark, its edge and tint green, in the shade of the plate."""
    return (f'<rect width="{w}" height="{h}" rx="3" fill="#0b0f0e" stroke="#000"/>'
            f'<rect x="1" y="1" width="{w - 2}" height="{h - 2}" rx="2.5" fill="{GREEN}" fill-opacity=".10"/>'
            f'<rect x="1" y="1" width="{w - 2}" height="{h - 2}" rx="2.5" fill="url(#atelier-sunk)"/>'
            f'<rect x="1" y="1" width="{w - 2}" height="{h - 2}" rx="2.5" fill="none" stroke="{GREEN}" stroke-opacity=".75"/>')


def step(d):
    """An arrow button, pointing left (-1) or right (1)."""
    c = STEP / 2
    return raised(STEP, STEP) + (f'<path d="M{f(c - 3 * d)} {f(c - 5)} L{f(c + 3 * d)} {f(c)} L{f(c - 3 * d)} {f(c + 5)}" stroke="{INK2}" '
                                 f'stroke-width="1.8" fill="none" stroke-linecap="round" stroke-linejoin="round"/>')


def lit(color):
    return segment(0, 0, color, ' filter="url(#atelier-glow)"')


def mark():
    """The calibration mark, its tip at the bottom."""
    return f'<path d="M0 0 L10 0 L5 6Z" fill="{EMBER}" filter="url(#atelier-glow)"/>'


def _padded(w, h, pad, body):
    return w + 2 * pad, h + 2 * pad, f'<g transform="translate({pad} {pad})">{body}</g>'


# name -> width, height, drawing
SPRITES = {
    'latch_up': _padded(*LATCH, PAD, raised(*LATCH)),
    'latch_down': _padded(*LATCH, PAD, pushed(*LATCH)),
    'step_left': _padded(STEP, STEP, PAD, step(-1)),
    'step_right': _padded(STEP, STEP, PAD, step(1)),
    'ladder_green': _padded(SEG_W, LADDER[3], SEG_GLOW, lit(GREEN)),
    'ladder_amber': _padded(SEG_W, LADDER[3], SEG_GLOW, lit(AMBER)),
    'ladder_red': _padded(SEG_W, LADDER[3], SEG_GLOW, lit(RED)),
    'cal_marker': _padded(10, 6, SEG_GLOW, mark()),
}


def hits():
    """The controls' zones, and the ladder's place."""
    zones = [('ladder', LADDER), ('measure', (22, 166, 132, 30)), ('cancel', (162, 166, 100, 30))]
    for row, w, names in (('input', 68, ('left', 'right', 'sum')), ('scale', 50, (75, 100, 125, 150)),
                          ('lang', 104, ('fr', 'en'))):
        zones += [(f'{row}_{name}', (CONTROL_X + i * (w + 4), ROWS[row], w, 26)) for i, name in enumerate(names)]
    for row in ('a4', 'vu'):
        zones += [(f'{row}_down', (CONTROL_X, ROWS[row], STEP, STEP)),
                  (f'{row}_up', (CONTROL_X + 96 + 34, ROWS[row], STEP, STEP))]
    return [{'name': name, 'rect': list(rect)} for name, rect in zones]
