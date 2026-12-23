"""Draws the face of a pedal from its sheet, with the pedal kit (rule R39): the author picks an
enclosure, a paint and, on a stomp box, a drawing; the kit does the metal, the grain and the light.
"""
import hashlib
import re
import sys
from pathlib import Path

ART = Path(__file__).resolve().parent.parent / 'art'
sys.path.insert(0, str(ART))

import gear  # noqa: E402
import kit  # noqa: E402

from sheet import MARK_H, MARK_W  # noqa: E402

KIND = {
    'compressor': 'COMPRESSOR', 'equalizer': 'EQUALIZER', 'boost': 'BOOST', 'overdrive': 'OVERDRIVE',
    'distortion': 'DISTORTION', 'fuzz': 'FUZZ', 'wah': 'WAH', 'filter': 'FILTER', 'octaver': 'OCTAVER',
    'pitch': 'PITCH SHIFTER', 'harmonizer': 'HARMONIZER', 'gate': 'NOISE GATE', 'chorus': 'CHORUS',
    'phaser': 'PHASER', 'flanger': 'FLANGER', 'tremolo': 'TREMOLO', 'vibrato': 'VIBRATO', 'delay': 'DELAY',
    'reverb': 'REVERB',
}
MARGIN = 24                 # what is printed stays this far from the sides
MARK_X, MARK_Y = 40, 330    # where the drawing's box sits
MIN_LABEL = 10              # size under which a label cannot be read
CONTRAST = 4.5              # of the print on the paint, as for any text


class FaceError(ValueError):
    pass


def luminance(colour):
    parts = [int(colour[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    r, g, b = (c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4 for c in parts)
    return .2126 * r + .7152 * g + .0722 * b


def contrast(a, b):
    a, b = sorted((luminance(a), luminance(b)))
    return (b + .05) / (a + .05)


def _paint(sheet):
    """The colours of the pedal, under its own name: dark or light print, whichever reads best."""
    paint = sheet['face']['paint']
    if not paint.startswith('#'):
        return kit.PAL[paint]
    ink = max((kit.INK, kit.CREAM_INK), key=lambda i: contrast(i, paint))
    if contrast(ink, paint) < CONTRAST:
        raise FaceError(f'A1  on {paint}, neither the dark nor the light print can be read: go lighter or darker')
    return kit.paint_family(paint, ink)


def _seeds(pedal_id):
    """The grain of the paint and of the rubber: always the same for a pedal, different for each."""
    h = hashlib.sha256(pedal_id.encode()).digest()
    return 100 + int.from_bytes(h[:2], 'big') % 9000, 100 + int.from_bytes(h[2:4], 'big') % 9000


def _fit(text, size, room, width, spacing=0.0):
    """The largest size, `size` at most, at which `text` fits in `room`."""
    wide = kit.text_width(text, size, 800, width) + spacing * size * (len(text) - 1)
    return min(size, size * room / wide)


def _knobs(f, knobs, spots, style, ink, room):
    """Each knob under its label, which stays within `room`."""
    size = min(_fit(k['label'], 17, room, 112, .04) for k in knobs)
    if size < MIN_LABEL:
        longest = max((k['label'] for k in knobs), key=lambda t: kit.text_width(t, 17, 800, 112))
        raise FaceError(f'A3  "{longest}" is too long to be read under one of {len(knobs)} knobs: shorten it')
    for (x, y, r), k in zip(spots, knobs):
        f.text(k['label'], x, y - r - 22, size, 800, 112, fill=ink, spacing=.04)
        f.knob(k['id'], x, y, r, k['default'] / 10, style)


def _mark_extent(path):
    nums = [float(n) for n in re.findall(r'-?\d+(?:\.\d+)?', path)]
    if not all(-1 <= n <= MARK_W + 1 for n in nums):
        raise FaceError(f'A2  the drawing leaves its box of {MARK_W} x {MARK_H}')


def _compact(f, sheet, ink, style, name):
    w, h = f.w, f.h
    f.add(kit.compact_shell(w, h, name, name))
    knobs = sheet['knobs']
    n = len(knobs)
    r = {1: 54, 2: 50, 3: 42, 4: 34}[n]
    _knobs(f, knobs, [(w * (2 * i + 1) / (2 * n), 158, r) for i in range(n)], style, ink,
           w / n - 36)
    _led(f, w / 2, 236, 7)
    f.text(sheet['name'], MARGIN + 1, 390, _fit(sheet['name'], 58, w - 2 * MARGIN - 6, 125, .01), 800, 125,
           anchor='start', fill=ink, spacing=.01)
    f.text(KIND[sheet['category']], MARGIN + 4, 420, 12, 700, 112, anchor='start', fill=ink, spacing=.12)
    # On the rubber, who made it: Boréal's own name stays on Boréal's own pedals.
    author, dot, _ = sheet['id'].partition('.')
    kit.rubber_pad(f, name, name, brand=author.upper() if dot else 'BORÉAL')
    f.hit('treadle', *kit.treadle_rect(w, h))


def _stomp(f, sheet, ink, style, name):
    w = f.w
    f.add(kit.stomp_shell(w, f.h, name, name))
    spots = {1: [(220, 176, 72)], 2: [(122, 170, 58), (318, 170, 58)],
             3: [(118, 142, 50), (322, 142, 50), (220, 250, 38)],
             4: [(118, 126, 42), (322, 126, 42), (118, 268, 42), (322, 268, 42)]}[len(sheet['knobs'])]
    _knobs(f, sheet['knobs'], spots, style, ink, 140)
    mark = sheet['face'].get('mark')
    if mark:
        _mark_extent(mark['path'])
        f.add(f'<svg x="{MARK_X}" y="{MARK_Y}" width="{MARK_W}" height="{MARK_H}" viewBox="0 0 {MARK_W} {MARK_H}">'
              f'<path d="{mark["path"]}" fill="none" stroke="{ink}" stroke-width="{mark["stroke"]}" '
              f'stroke-linecap="round" stroke-linejoin="round"/></svg>')
    f.text(sheet['name'], w / 2, 482, _fit(sheet['name'], 80, w - 2 * MARGIN - 20, 125, .02), 800, 125, fill=ink, spacing=.02)
    f.text(KIND[sheet['category']], w / 2, 518, 15, 700, 112, fill=ink, spacing=.2)
    _led(f, w / 2, 566, 8)
    f.add(kit.footswitch(w / 2, 672, 1.15))
    f.hit('footswitch', w / 2 - 80, 592, 160, 160)


def _led(f, x, y, r):
    f.lamp('led', x, y, kit.led_reach(r), lambda lit: kit.led(x, y, r, lit), True)


def _by_hand(name):
    """One of Boréal's own faces."""
    import board_pedals
    import gear2
    draw = getattr(board_pedals, name, None) or getattr(gear2, f'{name}_pedal', None)
    if draw is None:
        raise FaceError(f'A1  tools/art has no drawing called {name}')
    f = draw(on=True)
    if isinstance(f, str):
        raise FaceError(f'A1  {name} is not drawn with the kit')
    f.defs = ''
    return f


def draw(sheet, parts='all'):
    """The `kit.Face` of a sheet that `sheet.check_sheet` accepts."""
    if 'drawing' in sheet['face']:
        return _by_hand(sheet['face']['drawing'])
    name = 'pedal'      # of its colours in the kit, for the time of the drawing
    colours = _paint(sheet)
    ink = colours['silk']
    style = 'black' if luminance(ink) < .2 else 'cream'
    f = kit.Face(kit.W, kit.H, parts)
    paint_seed, rubber_seed = _seeds(sheet['id'])
    kit.PAL[name] = colours
    try:
        {'compact': _compact, 'stomp': _stomp}[sheet['face']['enclosure']](f, sheet, ink, style, name)
        f.defs = (kit._grads(name) + kit.finish(f'kit-paint-{name}', paint_seed, .85, .28, .7, .09)
                  + kit.finish(f'kit-rubber-{name}', rubber_seed, 1.4, 1.1, 1.2, .10))
        f.done()
    except FaceError:
        raise
    except ValueError as e:
        raise FaceError(f'A3  two texts of the face touch: {e}') from e
    finally:
        del kit.PAL[name]
    for text, boxes in f.silk.items:
        xs = [x for box in boxes for x, _ in box]
        if xs and (min(xs) < 14 or max(xs) > f.w - 14):
            raise FaceError(f'A3  "{text}" runs off the face')
    return f


def svg(sheet, scale=1.0):
    """The face alone, as a file: text outlined, nothing outside the drawing."""
    was, gear.OUTLINE = gear.OUTLINE, True
    try:
        f = draw(sheet)
    finally:
        gear.OUTLINE = was
    pad = 12
    w, h = f.w + 2 * pad, f.h + 2 * pad
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w * scale:g}" height="{h * scale:g}" '
            f'viewBox="{-pad} {-pad} {w} {h}"><defs>{kit.DEFS}{f.defs}</defs>{f.svg}</svg>')
