"""The tuner's front (design/project/components/Tuner/preview.html, 640 x 330), split into layers for the plugin.

Step 3 (rule R34) shows the note, its octave, the flat and sharp lamps, the needle over +-50 cents and the
printed offset. The tuning name and the string dots of the preview come with step 4, so they are not drawn.

What moves is left out of the face and described by the constants below, in face coordinates:
the note and octave (live text), the needle (live line), the offset (live text on the strip), the lamps
(images on/off). The glare of the glass and the cream strip that hides the needle's foot are overlays,
drawn over the live parts.
"""
from gear import f, pt
from textpath import text_path, text_width

W, H = 640, 330

# The needle turns about a pivot below the meter: -50 cents at -32 degrees, +50 at +32 (0 = up).
NEEDLE = {'cx': 320, 'cy': 350, 'length': 153, 'from_deg': -32, 'to_deg': 32, 'cents': [-50, 50],
          'width': 1.8, 'color': '#b3261e', 'clip': [142, 186, 356, 92]}
DEG_PER_CENT = 32 / 50
# The note behind the glass, in Archivo Expanded Black (plan, task 8): centred on cx at `baseline`, the octave
# right after it (`octave_gap` past the note's advance), smaller and grey. At 96 px the widest name, "G#",
# with octave 8 still leaves 8 px of glass on the right; the baseline centres a capital in the glass.
GLASS = (200, 48, 240, 120)
NOTE = {'rect': list(GLASS), 'font': 'Archivo-ExpandedBlack', 'cx': 320, 'baseline': 142, 'size': 96,
        'color': 'var(--ember-300)', 'glow': 'var(--ember-500)', 'glow_blur': 5, 'glow_opacity': 0.8,
        'octave_font': 'Archivo-ExpandedBlack', 'octave_gap': 5, 'octave_baseline': 140, 'octave_size': 24,
        'octave_color': 'var(--ink-200)'}
# The offset printed under the needle, on the strip. The preview sets it in Archivo Bold; the plugin ships only
# the Regular and Expanded Black instances, and Regular reads well at 11 px on the cream.
OFFSET = {'font': 'Archivo-Regular', 'cx': 320, 'baseline': 268, 'size': 11, 'color': '#2a241a'}
STRIP = (150, 254, 340, 18)
GLARE = (202, 50, 236, 40)
LAMPS = {'flat': (160, 108), 'sharp': (480, 108)}


def _triangle(cx, cy, side):
    """The lamp: a triangle pointing at the note (flat points right, sharp points left)."""
    d = 10 if side == 'flat' else -10
    return f'M{cx-d} {cy-12} L{cx+d} {cy} L{cx-d} {cy+12}Z'


def lamp(side, on):
    cx, cy = LAMPS[side]
    p = _triangle(cx, cy, side)
    if on:
        return (f'<path d="{p}" style="fill:var(--ember-500)" filter="url(#glow)"/>'
                f'<path d="{p}" style="fill:var(--ember-500)" stroke="#000"/>')
    return f'<path d="{p}" style="fill:#2a1a12" stroke="#000"/>'


def _flat_sign(cx, base):
    """A flat sign about 14 px high (Archivo has no U+266D)."""
    x = cx - 2.4
    return (f'<path d="M{f(x)} {f(base-11.5)} V{f(base+0.6)} C{f(x+2.4)} {f(base-0.8)}, {f(x+5.6)} {f(base-2.6)}, {f(x+5.4)} {f(base-4.6)} '
            f'C{f(x+5.2)} {f(base-6.6)}, {f(x+2.4)} {f(base-6.6)}, {f(x)} {f(base-4.4)}" fill="none" style="stroke:var(--ink-200)" '
            f'stroke-width="1" stroke-linejoin="round"/>')


def _sharp_sign(cx, base):
    """A sharp sign about 14 px high (Archivo has no U+266F)."""
    return (f'<path d="M{f(cx-1.6)} {f(base-10.6)} V{f(base+1.6)} M{f(cx+1.6)} {f(base-11.6)} V{f(base+0.6)}" '
            f'style="stroke:var(--ink-200)" stroke-width=".9"/>'
            f'<path d="M{f(cx-4)} {f(base-5.2)} L{f(cx+4)} {f(base-7)} M{f(cx-4)} {f(base-1.4)} L{f(cx+4)} {f(base-3.2)}" '
            f'style="stroke:var(--ink-200)" stroke-width="1.4"/>')


def face():
    """Everything that stays still: the case, the glass, the lamp captions and the meter with its scale."""
    g = [f'<rect width="{W}" height="{H}" rx="14" fill="#101113"/>',
         f'<rect x="1" y="1" width="{W-2}" height="{H-2}" rx="13" fill="url(#steelPanel)" filter="url(#grain)"/>']
    x, y, w, h = GLASS
    g.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="#060504" stroke="#000" stroke-width="2"/>')
    g.append(_flat_sign(LAMPS['flat'][0], 136) + _sharp_sign(LAMPS['sharp'][0], 136))
    g.append('<rect x="140" y="184" width="360" height="96" rx="6" style="fill:var(--gear-cream)"/>'
             '<rect x="140" y="184" width="360" height="96" rx="6" fill="none" stroke="#000" stroke-width="2"/>')
    cx, cy, cw, ch = NEEDLE['clip']
    g.append(f'<clipPath id="meterClip"><rect x="{cx}" y="{cy}" width="{cw}" height="{ch}" rx="5"/></clipPath><g clip-path="url(#meterClip)">')
    px, py = NEEDLE['cx'], NEEDLE['cy']
    for i in range(21):  # a tick every 5 cents, longer every 25, the centre in aurora green
        a = (-50 + 5*i) * DEG_PER_CENT
        x0, y0 = pt(px, py, 129 if i % 5 == 0 else 135, a)
        x1, y1 = pt(px, py, 150, a)
        col, sw = ('#1f8f6e', 2.4) if i == 10 else ('#2a241a', 1.2)
        g.append(f'<line x1="{f(x0)}" y1="{f(y0)}" x2="{f(x1)}" y2="{f(y1)}" stroke="{col}" stroke-width="{sw}"/>')
    g.append('</g>')
    return ''.join(g)


def needle(cents):
    """The needle at `cents` (for previews; the plugin draws it live)."""
    x, y = pt(NEEDLE['cx'], NEEDLE['cy'], NEEDLE['length'], max(-50, min(50, cents)) * DEG_PER_CENT)
    cx, cy, cw, ch = NEEDLE['clip']
    return (f'<clipPath id="needleClip"><rect x="{cx}" y="{cy}" width="{cw}" height="{ch}" rx="5"/></clipPath>'
            f'<line x1="{NEEDLE["cx"]}" y1="{NEEDLE["cy"]}" x2="{f(x)}" y2="{f(y)}" stroke="{NEEDLE["color"]}" '
            f'stroke-width="{NEEDLE["width"]}" clip-path="url(#needleClip)"/>')


def glare():
    x, y, w, h = GLARE
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="#fff" opacity=".04"/>'


def strip():
    x, y, w, h = STRIP
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" style="fill:var(--gear-cream)"/>'


def offset_text(cents):
    """The printed offset, e.g. '-14 ¢' with a typographic minus (for previews)."""
    n = round(cents)
    s = ('\u2212' if n < 0 else '+' if n > 0 else '') + f'{abs(n)} \u00a2'
    return text_path(s, OFFSET['cx'], OFFSET['baseline'], OFFSET['size'], 400, 100, style=f'fill:{OFFSET["color"]}')


def note_text(name, octave):
    """The note and its octave as NOTE lays them out (for previews; the plugin draws them live)."""
    n = NOTE
    adv = text_width(name, n['size'], 900, 125)
    glyphs = text_path(name, n['cx'], n['baseline'], n['size'], 900, 125, style=f'fill:{n["glow"]}')
    return (glyphs.replace('<path', f'<path filter="url(#glow)" opacity="{n["glow_opacity"]}"', 1)
            + glyphs.replace(f'fill:{n["glow"]}', f'fill:{n["color"]}')
            + text_path(str(octave), n['cx'] + adv / 2 + n['octave_gap'], n['octave_baseline'], n['octave_size'], 900, 125,
                        anchor='start', style=f'fill:{n["octave_color"]}'))


def check_preview_geometry():
    """The scale above must land on the preview's ticks (outer end of the -50 cent tick: 240.5, 222.8)."""
    x, y = pt(NEEDLE['cx'], NEEDLE['cy'], 150, -50 * DEG_PER_CENT)
    assert (f(x), f(y)) == ('240.5', '222.8'), (x, y)
