"""The pedal kit (rule R39): every pedal of the board is drawn with these parts.

A pedal is drawn as a `Face` in its own units (a compact pedal is 440 x 778) and
placed on the board with `place()`. The parts are the same for every family:
the paint finish (fine orange-peel grain over a light mottle, one seed per pedal,
`SEEDS`), chamfered shells, the grained rubber, skirted knobs with a knurled
skirt, jewel LEDs, the chrome footswitch and the side jacks.

Every label goes through `Silk`, which outlines it (textpath) and remembers where
its glyphs sit: `Silk.check()` fails when two labels come closer than 4 units, so
no label of the kit ever touches another one (`check_text_gaps`).

Families (R39): compact with a hinged treadle (`compact_shell`, `rubber_pad`: TN-1,
CLAMP), large rectangular pad (`plate_box`: EMBER), expression pedal with a panel
(`warp`, not exported yet). The CLAMP and EMBER faces are in gear2.py, the TN-1 in
tn1.py.
"""
import math

from fontTools.pens.boundsPen import BoundsPen

from textpath import static_font, text_path, text_width
from tokens import value

INK = value('gear-ink')
RED = value('led-red')
GREEN = value('aurora-400')
AMBER = '#ffb21f'
CHROME_HI, CHROME_LO = value('gear-chrome-hi'), value('gear-chrome-lo')

# Compact enclosure (TN-1, CLAMP): its size and where the treadle starts.
W, H = 440, 778
TREAD_Y = 272
FACE_X = 15

# Paint colours of each finish: face gradient, cast edge, chamfer, the seat under the
# rubber, the shadow gap around the treadle, the silkscreen ink.
PAL = {
    'cream': dict(face=('#f7f3ea', '#ebe5d7', '#ddd6c6'), edge=('#d9d2c2', '#cfc8b7', '#bdb5a3', '#a79f8d'),
                  cham=('#fbf8f1', '#e2dccd', '#c9c1af', '#a9a18f'), seat='#7d7566', gap='#2a2620', silk='#c03a10'),
    'steel': dict(face=('#b4c5d6', '#9cb0c4', '#869bb0'), edge=('#93a5b8', '#8698ab', '#6f8195', '#5b6c7e'),
                  cham=('#d3e0ec', '#a7bacd', '#8a9eb2', '#677a8d'), seat='#3d4855', gap='#1a2028', silk=INK),
    'red': dict(face=('#e8392d', '#cf261d', '#ad1b14'), edge=('#d42a20', '#c4231b', '#9e1811', '#82130d'),
                cham=('#f2685c', '#d9342a', '#a91b13', '#7c110b'), seat='#3d0a06', gap='#2a0704', silk='#f4efe6'),
    'ember': dict(face=('#ff9443', '#f97a1c', '#e2660e'), edge=('#ee7016', '#e0650f', '#c05209', '#a04406'),
                  cham=('#ffb27a', '#f98a35', '#d9640f', '#a84a08'), seat='#6b2f07', gap='#3a1a05', silk=INK),
}



def _mix(a, b, k):
    """Colour `a` moved towards `b` by `k` (0..1)."""
    pa, pb = ([int(c[i:i + 2], 16) for i in (1, 3, 5)] for c in (a, b))
    return '#' + ''.join(f'{round(x + (y - x) * k):02x}' for x, y in zip(pa, pb))


def paint_family(base, silk):
    """The colours of a finish, all taken from its paint `base`."""
    up, down = (lambda k: _mix(base, '#ffffff', k)), (lambda k: _mix(base, '#000000', k))
    return dict(face=(up(.12), base, down(.14)), edge=(down(.08), down(.16), down(.3), down(.42)),
                cham=(up(.38), up(.08), down(.16), down(.38)), seat=down(.65), gap=down(.82), silk=silk)


CREAM_INK = '#f4efe6'
# The finishes of the pedals in board_pedals.py.
PAL.update({
    'sage': paint_family('#8fb39a', INK),
    'char': paint_family('#454a51', CREAM_INK),
    'mustard': paint_family('#d8a62b', INK),
    'plum': paint_family('#6a4675', CREAM_INK),
    'coal': paint_family('#24272b', CREAM_INK),
    'sea': paint_family('#2b938c', CREAM_INK),
    'indigo': paint_family('#4c55a8', CREAM_INK),
    'rose': paint_family('#c77f92', INK),
})

# Seeds of the paint and rubber grain, one pair per pedal: no two pedals share a pattern.
SEEDS = {'tn1': (11, 5), 'clamp': (23, 9), 'ember': (52, 40), 'warp': (81, 71),
         'press': (14, 63), 'howl': (27, 35), 'delve': (38, 17), 'anvil': (44, 58), 'burr': (59, 26),
         'tide': (66, 82), 'orbit': (73, 47), 'wake': (92, 88)}


def finish(fid, seed, fine_freq, fine_k, surface, mottle):
    """Fine orange-peel relief plus a broad, uneven mottle, clipped to the shape it is applied to
    (draw the shape in black with this filter over the paint)."""
    flat = math.sin(math.radians(52))
    m = mottle
    return (f'<filter id="{fid}" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB">'
            f'<feTurbulence type="fractalNoise" baseFrequency="{fine_freq}" numOctaves="2" seed="{seed}" result="n"/>'
            f'<feDiffuseLighting in="n" surfaceScale="{surface}" lighting-color="#fff" result="l"><feDistantLight azimuth="225" elevation="52"/></feDiffuseLighting>'
            f'<feColorMatrix in="l" result="hi" values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  {fine_k} 0 0 0 {-fine_k * flat:.3f}"/>'
            f'<feColorMatrix in="l" result="lo" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  {-fine_k} 0 0 0 {fine_k * flat:.3f}"/>'
            f'<feTurbulence type="fractalNoise" baseFrequency=".011 .016" numOctaves="3" seed="{seed * 7 + 1}" result="b"/>'
            f'<feColorMatrix in="b" result="bh" values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  {m} 0 0 0 {-m * .5:.3f}"/>'
            f'<feColorMatrix in="b" result="bl" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  {-m} 0 0 0 {m * .5:.3f}"/>'
            f'<feMerge result="mm"><feMergeNode in="bl"/><feMergeNode in="bh"/><feMergeNode in="lo"/><feMergeNode in="hi"/></feMerge>'
            f'<feComposite in="mm" in2="SourceAlpha" operator="in"/></filter>\n')


def paint(pedal):
    return f'url(#kit-paint-{pedal})'


def rubber(pedal):
    return f'url(#kit-rubber-{pedal})'


def _grads(p):
    c = PAL[p]
    f, e, h = c['face'], c['edge'], c['cham']
    return (f'<linearGradient id="kit-face-{p}" x1="0" y1="0" x2=".35" y2="1"><stop offset="0" stop-color="{f[0]}"/><stop offset=".55" stop-color="{f[1]}"/><stop offset="1" stop-color="{f[2]}"/></linearGradient>'
            f'<linearGradient id="kit-edge-{p}" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{e[0]}"/><stop offset=".03" stop-color="{e[1]}"/><stop offset=".97" stop-color="{e[2]}"/><stop offset="1" stop-color="{e[3]}"/></linearGradient>'
            f'<linearGradient id="kit-cham-{p}" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{h[0]}"/><stop offset=".025" stop-color="{h[1]}"/><stop offset=".975" stop-color="{h[2]}"/><stop offset="1" stop-color="{h[3]}"/></linearGradient>\n')


def _glow(fid, color, sd, opacity):
    return (f'<filter id="{fid}" x="-150%" y="-150%" width="400%" height="400%"><feGaussianBlur stdDeviation="{sd}" result="b"/>'
            f'<feFlood flood-color="{color}" flood-opacity="{opacity}"/><feComposite in2="b" operator="in" result="c"/>'
            f'<feMerge><feMergeNode in="c"/><feMergeNode in="SourceGraphic"/></feMerge></filter>\n')


# The halo of a lit LED reaches 3 standard deviations around it.
GLOW_SD = 2.6

DEFS = (f'''<linearGradient id="kit-chamferV" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset=".012" stop-color="#fff" stop-opacity="0"/><stop offset=".975" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".22"/></linearGradient>
<linearGradient id="kit-sheen" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset=".32" stop-color="#fff" stop-opacity=".22"/><stop offset=".42" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".06"/></linearGradient>
<linearGradient id="kit-padLip" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4b4f55"/><stop offset=".04" stop-color="#33363b"/><stop offset=".96" stop-color="#1d1f22"/><stop offset="1" stop-color="#111214"/></linearGradient>
<linearGradient id="kit-padType" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#42464c"/><stop offset="1" stop-color="#2c2f34"/></linearGradient>
<linearGradient id="kit-pad" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a3d42"/><stop offset=".12" stop-color="#2c2f33"/><stop offset="1" stop-color="#202326"/></linearGradient>
<linearGradient id="kit-glare" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".07"/><stop offset=".45" stop-color="#fff" stop-opacity=".035"/><stop offset=".46" stop-color="#fff" stop-opacity="0"/></linearGradient>
<linearGradient id="kit-glass" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#121417"/><stop offset=".5" stop-color="#08090b"/><stop offset="1" stop-color="#0c0d10"/></linearGradient>
<linearGradient id="kit-band" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3b3e44"/><stop offset=".5" stop-color="#1c1e22"/><stop offset="1" stop-color="#2a2d32"/></linearGradient>
<radialGradient id="kit-screw" cx=".35" cy=".3" r=".8"><stop offset="0" stop-color="#d9dde1"/><stop offset=".55" stop-color="#7c8189"/><stop offset="1" stop-color="#33363b"/></radialGradient>
<linearGradient id="kit-rubberBtn" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4a4e55"/><stop offset=".25" stop-color="#2a2d31"/><stop offset="1" stop-color="#16181b"/></linearGradient>
<linearGradient id="kit-jack" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5b6168"/><stop offset=".4" stop-color="#2a2d31"/><stop offset="1" stop-color="#111316"/></linearGradient>
<linearGradient id="kit-thumb" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a2d31"/><stop offset="1" stop-color="#0b0c0e"/></linearGradient>
<radialGradient id="kit-capBlack" cx=".4" cy=".32" r=".75"><stop offset="0" stop-color="#4a4e55"/><stop offset=".6" stop-color="#1f2226"/><stop offset="1" stop-color="#0c0d0f"/></radialGradient>
<linearGradient id="kit-skirtBlack" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2e3135"/><stop offset="1" stop-color="#0a0b0c"/></linearGradient>
<radialGradient id="kit-capCream" cx=".4" cy=".3" r=".8"><stop offset="0" stop-color="#fffaf0"/><stop offset=".6" stop-color="#ece3cf"/><stop offset="1" stop-color="#c9bea6"/></radialGradient>
<linearGradient id="kit-skirtCream" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#efe6d2"/><stop offset="1" stop-color="#a99d85"/></linearGradient>
<radialGradient id="kit-chromeDome" cx=".38" cy=".3" r=".85"><stop offset="0" stop-color="#ffffff"/><stop offset=".35" stop-color="#c9ced4"/><stop offset=".7" stop-color="#6d737b"/><stop offset="1" stop-color="#2b2e33"/></radialGradient>
<linearGradient id="kit-chromeNut" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{CHROME_HI}"/><stop offset=".45" stop-color="#9aa0a8"/><stop offset=".55" stop-color="{CHROME_LO}"/><stop offset="1" stop-color="#c9ced4"/></linearGradient>
<radialGradient id="kit-jewelRed" cx=".4" cy=".35" r=".7"><stop offset="0" stop-color="#ffd2c8"/><stop offset=".35" stop-color="{RED}"/><stop offset="1" stop-color="#7a0d06"/></radialGradient>
<filter id="kit-knobDrop" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur in="SourceAlpha" stdDeviation="4"/><feOffset dy="5"/><feComponentTransfer><feFuncA type="linear" slope=".55"/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>
'''
        + _glow('kit-glowR', RED, GLOW_SD, .8) + _glow('kit-glowA', AMBER, GLOW_SD, .8) + _glow('kit-glowG', GREEN, 3, .85)
        + ''.join(_grads(p) for p in PAL)
        + ''.join(finish(f'kit-paint-{name}', paint_seed, .85, .28, .7, .09)
                  + finish(f'kit-rubber-{name}', rubber_seed, 1.4, 1.1, 1.2, .10)
                  for name, (paint_seed, rubber_seed) in SEEDS.items()))


# ---------- faces ----------

class Face:
    """A pedal drawn in its own units: `svg`, its size, the moving parts it leaves to the plugin
    and its click zones. `parts='fixed'` leaves the knobs and lamps out of `svg`; `parts='all'`
    draws them (previews, the mockup)."""

    def __init__(self, w, h, parts='all'):
        assert parts in ('all', 'fixed'), parts
        self.w, self.h, self.parts = w, h, parts
        self.svg = []
        self.knobs = []   # dict(label, cx, cy, r, v, style)
        self.lamps = []   # dict(name, cx, cy, reach, draw): draw(on) -> svg in face units
        self.hits = []    # dict(name, rect=[x, y, w, h])
        self.silk = Silk()

    def add(self, *svg):
        self.svg.extend(svg)

    def knob(self, label, cx, cy, r, v, style):
        self.knobs.append(dict(label=label, cx=cx, cy=cy, r=r, v=v, style=style))
        if self.parts == 'all':
            self.add(knob(cx, cy, r, v, style))

    def lamp(self, name, cx, cy, reach, draw, on, body_off=False):
        """A lamp the plugin lights. `body_off`: the unlit lamp is part of the body (only the lit
        sprite is exported); otherwise the whole lamp is a sprite, lit and unlit. `reach`: how far the
        sprite goes from its centre, or (across, down)."""
        self.lamps.append(dict(name=name, cx=cx, cy=cy, reach=reach, draw=draw, body_off=body_off))
        if self.parts == 'all':
            self.add(draw(on))
        elif body_off:
            self.add(draw(False))

    def hit(self, name, x, y, w, h):
        self.hits.append(dict(name=name, rect=[x, y, w, h]))

    def text(self, *args, **kw):
        self.add(self.silk.text(*args, **kw))

    def done(self):
        """Checks the labels and joins the drawing."""
        self.silk.check()
        self.svg = ''.join(self.svg)
        return self


def place(face, x, y, w):
    """The face at (x, y), scaled to `w` wide."""
    return f'<g transform="translate({x} {y}) scale({w / face.w:.6f})">{face.svg}</g>'


# ---------- text ----------

def _glyph_boxes(text, size, weight, width, spacing):
    """Ink boxes of each glyph of a run starting at x = 0 on the baseline y = 0 (y down), and the
    run's advance."""
    font = static_font(weight, width)
    gs, cmap, upm = font.getGlyphSet(), font.getBestCmap(), font['head'].unitsPerEm
    sc = size / upm
    x, boxes = 0.0, []
    for ch in text:
        g = gs[cmap[ord(ch)]]
        pen = BoundsPen(gs)
        g.draw(pen)
        if pen.bounds:
            x0, y0, x1, y1 = pen.bounds
            boxes.append((x + x0 * sc, -y1 * sc, x + x1 * sc, -y0 * sc))
        x += g.width * sc + spacing * size
    return boxes, x


def _rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def _moved(poly, x, y, deg=0.0):
    """poly rotated by deg (clockwise, y down) about the origin, then moved to (x, y)."""
    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
    return [(x + px * c - py * s, y + px * s + py * c) for px, py in poly]


FLAT = '♭'


def flat_glyph(x, y, s, fill):
    """A flat sign, baseline at y, centred on x, cap height about s (Archivo has none)."""
    w = s * .42
    return (f'<path transform="translate({x - w / 2:.2f} {y:.2f}) scale({s / 10:.3f})" fill="{fill}" '
            f'd="M0 -10.4 H1.3 V-4.6 C2.4 -5.6 3.6 -6 4.4 -5.6 C5.6 -5 5.3 -3 3.6 -1.6 L0 1.2 Z M1.3 -0.4 L3 -1.9 C4.2 -3 4.3 -4.2 3.6 -4.4 C3 -4.6 2 -4 1.3 -3.2 Z"/>')


def _flat_box(s):
    w = s * .42
    return (-w / 2, -1.04 * s, -w / 2 + .56 * s, .12 * s)


class Silk:
    """Silkscreen: outlined labels, and where their glyphs sit (`items`, for check_text_gaps)."""

    def __init__(self):
        self.items = []   # (label, [polygon, ...])

    def text(self, text, x, y, size, weight=800, width=112, anchor='middle', fill=INK, spacing=0.0, style=None):
        boxes, adv = _glyph_boxes(text, size, weight, width, spacing)
        x0 = {'start': x, 'middle': x - adv / 2, 'end': x - adv}[anchor]
        self.items.append((text, [_rect(b[0] + x0, b[1] + y, b[2] + x0, b[3] + y) for b in boxes]))
        return text_path(text, x, y, size, weight, width, anchor=anchor, spacing=spacing,
                         style=style or f'fill:{fill}')

    def arc(self, text, polar, r, deg, size, fill, weight=800, width=112):
        """Glyphs centred at angle `deg` of the circle polar(r, deg), baseline on it, upright along it.
        Returns (svg, advance)."""
        def adv(ch):
            return size * .5 if ch == FLAT else text_width(ch, size, weight, width)
        out, polys, total = [], [], sum(adv(ch) for ch in text)
        s = r * math.radians(deg) - total / 2
        for ch in text:
            a = adv(ch)
            th = math.degrees((s + a / 2) / r)
            x, y = polar(r, th)
            if ch == FLAT:
                g, box = flat_glyph(0, 0, size, fill), _flat_box(size)
            else:
                g = text_path(ch, 0, 0, size, weight, width, style=f'fill:{fill}')
                (box,), w = _glyph_boxes(ch, size, weight, width, 0)
                box = (box[0] - w / 2, box[1], box[2] - w / 2, box[3])
            polys.append(_moved(_rect(*box), x, y, th))
            out.append(f'<g transform="translate({x:.2f} {y:.2f}) rotate({th:.3f})">{g}</g>')
            s += a
        self.items.append((text, polys))
        return ''.join(out), total

    def check(self, min_gap=4):
        check_text_gaps(self.items, min_gap)


def _seg_dist(p, q, a, b):
    """Distance between segments pq and ab."""
    def cross(o, u, v):
        return (u[0] - o[0]) * (v[1] - o[1]) - (u[1] - o[1]) * (v[0] - o[0])
    d1, d2, d3, d4 = cross(a, b, p), cross(a, b, q), cross(p, q, a), cross(p, q, b)
    if d1 * d2 < 0 and d3 * d4 < 0:
        return 0.0

    def pt_seg(c, u, v):
        dx, dy = v[0] - u[0], v[1] - u[1]
        t = 0.0 if dx == dy == 0 else max(0.0, min(1.0, ((c[0] - u[0]) * dx + (c[1] - u[1]) * dy) / (dx * dx + dy * dy)))
        return math.hypot(c[0] - u[0] - t * dx, c[1] - u[1] - t * dy)
    return min(pt_seg(p, a, b), pt_seg(q, a, b), pt_seg(a, p, q), pt_seg(b, p, q))


def _inside(c, poly):
    """c inside the convex polygon poly."""
    signs = set()
    for i in range(len(poly)):
        (x0, y0), (x1, y1) = poly[i], poly[(i + 1) % len(poly)]
        v = (x1 - x0) * (c[1] - y0) - (y1 - y0) * (c[0] - x0)
        if v:
            signs.add(v > 0)
    return len(signs) < 2


def poly_dist(a, b):
    """Distance between two convex polygons; 0 when they overlap."""
    if _inside(a[0], b) or _inside(b[0], a):
        return 0.0
    return min(_seg_dist(a[i], a[(i + 1) % len(a)], b[j], b[(j + 1) % len(b)])
               for i in range(len(a)) for j in range(len(b)))


def check_text_gaps(items, min_gap=4):
    """items: (label, [glyph polygon, ...]) of the labels placed on one face. Raises ValueError when
    two labels are less than `min_gap` units apart."""
    for i, (la, pa) in enumerate(items):
        for lb, pb in items[i + 1:]:
            gap = min((poly_dist(a, b) for a in pa for b in pb), default=math.inf)
            if gap < min_gap:
                raise ValueError(f'labels too close: {la!r} and {lb!r}, {gap:.1f} apart (at least {min_gap})')


# ---------- parts ----------

def knob(cx, cy, r, v, style='black'):
    """Skirted knob: knurled skirt, domed cap, indicator line. v in 0..1 over 300 degrees."""
    a = math.radians(-150 + 300 * v)
    cap, skirt = ('capBlack', 'skirtBlack') if style == 'black' else ('capCream', 'skirtCream')
    line = '#f2f3f4' if style == 'black' else INK
    o = [f'<g filter="url(#kit-knobDrop)"><circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#kit-{skirt})"/>']
    for k in range(60):
        t = 2 * math.pi * k / 60
        x0, y0 = cx + (r - .6) * math.sin(t), cy - (r - .6) * math.cos(t)
        x1, y1 = cx + (r * .86) * math.sin(t), cy - (r * .86) * math.cos(t)
        sh = .5 + .5 * math.cos(t + .8)
        o.append(f'<path d="M{x0:.2f} {y0:.2f} L{x1:.2f} {y1:.2f}" stroke="{"#fff" if sh > .5 else "#000"}" '
                 f'stroke-opacity="{.10 + .25 * abs(sh - .5):.2f}" stroke-width="1.4"/>')
    o.append(f'<circle cx="{cx}" cy="{cy}" r="{r * .80:.2f}" fill="#000" opacity=".35"/>')
    o.append(f'<circle cx="{cx}" cy="{cy - .6:.2f}" r="{r * .76:.2f}" fill="url(#kit-{cap})"/></g>')
    x0, y0 = cx + r * .18 * math.sin(a), cy - r * .18 * math.cos(a)
    x1, y1 = cx + r * .95 * math.sin(a), cy - r * .95 * math.cos(a)
    o.append(f'<path d="M{x0:.2f} {y0:.2f} L{x1:.2f} {y1:.2f}" stroke="{line}" stroke-width="{max(3, r * .11):.2f}" stroke-linecap="round"/>')
    return ''.join(o)


def knob_reach(r):
    """How far a knob's drawing reaches from its centre: its drop shadow, offset 5 and blurred by 4,
    up to 2.3 standard deviations (what lies beyond does not show)."""
    return r + 2.3 * 4 + 5


def led(cx, cy, r, on):
    """Red jewel LED in a chrome bezel."""
    o = [f'<circle cx="{cx}" cy="{cy}" r="{r + 2.5}" fill="#0b0c0e" opacity=".55"/><circle cx="{cx}" cy="{cy}" r="{r + 1.2}" fill="url(#kit-chromeNut)"/>']
    if on:
        o.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#kit-jewelRed)" filter="url(#kit-glowR)"/>')
    else:
        o.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="#3a0d0a"/>')
    o.append(f'<circle cx="{cx - r * .35:.2f}" cy="{cy - r * .4:.2f}" r="{r * .28:.2f}" fill="#fff" opacity=".55"/>')
    return ''.join(o)


def led_reach(r):
    return r + 2.5 + 3 * GLOW_SD


def jacks(w, y, sides='lr'):
    """The side jacks, outside the box (previews only: on the board the plugs cover them). `sides`: 'l', 'r'
    or both."""
    xs = [jx for side, jx in (('l', -16), ('r', w + 2)) if side in sides]
    return ''.join(f'<rect x="{jx}" y="{y}" width="14" height="26" rx="2" fill="url(#kit-jack)"/>' for jx in xs)


def thumbscrew(w, h):
    """The battery door's thumbscrew under a compact pedal (previews only)."""
    return f'<rect x="{w / 2 - 20:g}" y="{h - 2}" width="40" height="18" rx="3" fill="url(#kit-thumb)"/>'


def compact_shell(w, h, pal, pedal, tread_y=TREAD_Y, face_x=FACE_X):
    """Compact enclosure: sloped cast edge, flat top face, and the hinged treadle with chamfered
    sides below `tread_y`."""
    c = PAL[pal]
    o = [f'<rect x="0" y="0" width="{w}" height="{h}" rx="16" fill="url(#kit-edge-{pal})"/>',
         f'<rect x="6" y="5" width="{w - 12}" height="{tread_y}" rx="11" fill="url(#kit-face-{pal})"/>',
         f'<rect x="6" y="5" width="{w - 12}" height="{tread_y}" rx="11" fill="#000" filter="{paint(pedal)}"/>',
         f'<path d="M 17 5.6 H {w - 17}" stroke="#fff" stroke-opacity=".7" stroke-width="1.2"/>',
         f'<rect x=".5" y=".5" width="{w - 1}" height="{h - 1}" rx="15.5" fill="none" stroke="#000" stroke-opacity=".35"/>']
    ty, tb = tread_y, h - 6
    o += [f'<rect x="3" y="{ty - 3}" width="{w - 6}" height="{tb - ty + 4}" rx="13" fill="{c["gap"]}" opacity=".6"/>',
          f'<rect x="4" y="{ty}" width="{w - 8}" height="{tb - ty}" rx="12" fill="url(#kit-cham-{pal})"/>',
          f'<rect x="4" y="{ty}" width="{w - 8}" height="{tb - ty}" rx="12" fill="url(#kit-chamferV)"/>',
          f'<rect x="{face_x}" y="{ty + 6}" width="{w - 2 * face_x}" height="{tb - ty - 14}" rx="8" fill="url(#kit-face-{pal})"/>',
          f'<rect x="{face_x}" y="{ty + 6}" width="{w - 2 * face_x}" height="{tb - ty - 14}" rx="8" fill="#000" filter="{paint(pedal)}"/>',
          f'<rect x="{face_x}" y="{ty + 6}" width="{w - 2 * face_x}" height="{tb - ty - 14}" rx="8" fill="url(#kit-sheen)"/>',
          f'<path d="M {face_x + 8} {ty + 6.6} H {w - face_x - 8}" stroke="#fff" stroke-opacity=".8" stroke-width="1.2"/>',
          f'<path d="M {face_x + 8} {tb - 8.6} H {w - face_x - 8}" stroke="#000" stroke-opacity=".18" stroke-width="1.2"/>']
    return ''.join(o)


def treadle_rect(w, h, tread_y=TREAD_Y):
    """The hinged treadle of compact_shell(w, h): x, y, w, h."""
    return [4, tread_y, w - 8, h - 6 - tread_y]


def rubber_pad(face, pal, pedal, px=36, py=453, ph=290, brand='BORÉAL'):
    """The treadle's rubber: recessed seat, raised lip, stippled face, raised lettering."""
    w = face.w
    pw = w - 2 * px
    c = PAL[pal]
    face.add(f'<rect x="{px - 4}" y="{py - 4}" width="{pw + 8}" height="{ph + 8}" rx="18" fill="{c["seat"]}" opacity=".55"/>',
             f'<rect x="{px - 2}" y="{py - 2}" width="{pw + 4}" height="{ph + 4}" rx="16" fill="#0c0d0f"/>',
             f'<rect x="{px}" y="{py}" width="{pw}" height="{ph}" rx="14" fill="url(#kit-padLip)"/>',
             f'<rect x="{px + 7}" y="{py + 7}" width="{pw - 14}" height="{ph - 14}" rx="9" fill="url(#kit-pad)"/>',
             f'<rect x="{px + 7}" y="{py + 7}" width="{pw - 14}" height="{ph - 14}" rx="9" fill="#000" filter="{rubber(pedal)}"/>',
             f'<rect x="{px + 7}" y="{py + 7}" width="{pw - 14}" height="{ph - 14}" rx="9" fill="none" stroke="#000" stroke-opacity=".55" stroke-width="1.4"/>',
             f'<path d="M {px + 16} {py + 8.2} H {px + pw - 16}" stroke="#000" stroke-opacity=".5" stroke-width="2"/>',
             f'<path d="M {px + 14} {py + 1.2} H {px + pw - 14}" stroke="#fff" stroke-opacity=".16" stroke-width="1.2"/>')
    by = py + ph * .556
    kw = dict(size=42, weight=900, width=125, spacing=0.06)
    room = pw - 60
    if (wide := text_width(brand, 42, 900, 125) + 42 * .06 * (len(brand) - 1)) > room:
        kw['size'] = 42 * room / wide
    # raised lettering: shadow, highlight, then the letters (one label for the gap check)
    face.add(text_path(brand, w / 2, by + 2, style='fill:#0b0c0e;fill-opacity:.85', **kw),
             text_path(brand, w / 2, by - 1.2, style='fill:#fff;fill-opacity:.14', **kw))
    face.add(face.silk.text(brand, w / 2, by, style='fill:url(#kit-padType)', **kw))


def stomp_shell(w, h, pal, pedal, inset=13):
    """Rounded die-cast box: chamfered rim around a flat painted face."""
    fx, fy, fw, fh = inset, inset - 2, w - 2 * inset, h - 2 * inset
    return ''.join([
        f'<rect x="0" y="0" width="{w}" height="{h}" rx="24" fill="url(#kit-cham-{pal})"/>',
        f'<rect x="0" y="0" width="{w}" height="{h}" rx="24" fill="url(#kit-chamferV)"/>',
        f'<rect x="0" y="0" width="{w}" height="{h}" rx="24" fill="#000" filter="{paint(pedal)}"/>',
        f'<rect x=".5" y=".5" width="{w - 1}" height="{h - 1}" rx="23.5" fill="none" stroke="#000" stroke-opacity=".4"/>',
        f'<rect x="{fx}" y="{fy}" width="{fw}" height="{fh}" rx="14" fill="url(#kit-face-{pal})"/>',
        f'<rect x="{fx}" y="{fy}" width="{fw}" height="{fh}" rx="14" fill="#000" filter="{paint(pedal)}"/>',
        f'<rect x="{fx}" y="{fy}" width="{fw}" height="{fh}" rx="14" fill="url(#kit-sheen)"/>',
        f'<path d="M {fx + 14} {fy + .7} H {fx + fw - 14}" stroke="#fff" stroke-opacity=".55" stroke-width="1.4"/>',
        f'<path d="M {fx + 14} {fy + fh - .7} H {fx + fw - 14}" stroke="#000" stroke-opacity=".22" stroke-width="1.4"/>'])


def plate_box(face, pal, pedal, plate=(40, 436, None, 316)):
    """Die-cast box whose lower part is a large hinged switch plate: dark seat, raised frame in
    the body colour, textured rubber insert. Returns the plate's rect (the switch)."""
    w = face.w
    face.add(stomp_shell(w, face.h, pal, pedal))
    px, py, pw, ph = plate
    pw = w - 2 * px if pw is None else pw
    face.add(f'<rect x="{px - 4}" y="{py - 4}" width="{pw + 8}" height="{ph + 8}" rx="14" fill="{PAL[pal]["seat"]}" opacity=".6"/>',
             f'<rect x="{px - 1.5}" y="{py - 1.5}" width="{pw + 3}" height="{ph + 3}" rx="12" fill="#1a0b02"/>',
             f'<rect x="{px}" y="{py}" width="{pw}" height="{ph}" rx="11" fill="url(#kit-cham-{pal})"/>',
             f'<rect x="{px}" y="{py}" width="{pw}" height="{ph}" rx="11" fill="url(#kit-chamferV)"/>',
             f'<rect x="{px + 12}" y="{py + 10}" width="{pw - 24}" height="{ph - 22}" rx="7" fill="url(#kit-face-{pal})"/>',
             f'<rect x="{px + 12}" y="{py + 10}" width="{pw - 24}" height="{ph - 22}" rx="7" fill="#000" filter="{paint(pedal)}"/>',
             f'<rect x="{px + 12}" y="{py + 10}" width="{pw - 24}" height="{ph - 22}" rx="7" fill="url(#kit-sheen)"/>')
    ix, iy, iw, ih = px + 34, py + 30, pw - 68, ph - 62
    face.add(f'<rect x="{ix - 3}" y="{iy - 3}" width="{iw + 6}" height="{ih + 6}" rx="9" fill="#0c0d0f"/>',
             f'<rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" rx="7" fill="url(#kit-pad)"/>',
             f'<rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" rx="7" fill="#000" filter="{rubber(pedal)}"/>',
             f'<path d="M {ix + 8} {iy + 1.5} H {ix + iw - 8}" stroke="#000" stroke-opacity=".6" stroke-width="2.4"/>',
             f'<path d="M {px + 20} {py + 10.8} H {px + pw - 20}" stroke="#fff" stroke-opacity=".6" stroke-width="1.2"/>')
    return [px, py, pw, ph]


def footswitch(cx, cy, k=1.0):
    """Chrome stomp switch: hex nut, washer, knurled plunger cap."""
    if k != 1.0:
        return f'<g transform="translate({cx} {cy}) scale({k}) translate({-cx} {-cy})">{footswitch(cx, cy)}</g>'
    o = [f'<ellipse cx="{cx}" cy="{cy + 10}" rx="54" ry="20" fill="#000" opacity=".35" filter="url(#kit-knobDrop)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="50" fill="url(#kit-chromeNut)" stroke="#2b2e33" stroke-width="1.2"/>']
    hexa = [(cx + 42 * math.cos(math.radians(30 + 60 * i)), cy + 42 * math.sin(math.radians(30 + 60 * i))) for i in range(6)]
    o.append(f'<polygon points="{" ".join(f"{x:.2f},{y:.2f}" for x, y in hexa)}" fill="url(#kit-chromeNut)" stroke="#3a3e44" stroke-width="1.4"/>')
    for i in range(6):
        (x0, y0), (x1, y1) = hexa[i], hexa[(i + 1) % 6]
        lit = i in (3, 4)
        o.append(f'<path d="M{cx:.2f} {cy:.2f} L{x0:.2f} {y0:.2f} L{x1:.2f} {y1:.2f} Z" fill="{"#fff" if lit else "#000"}" opacity="{.18 if lit else .12}"/>')
    o.append(f'<circle cx="{cx}" cy="{cy}" r="27" fill="#25282c"/>')
    for i in range(40):
        t = 2 * math.pi * i / 40
        o.append(f'<path d="M{cx + 26 * math.sin(t):.2f} {cy - 26 * math.cos(t):.2f} L{cx + 21 * math.sin(t):.2f} {cy - 21 * math.cos(t):.2f}" stroke="#d9dde1" stroke-opacity=".55" stroke-width="1.3"/>')
    o.append(f'<circle cx="{cx}" cy="{cy}" r="20" fill="url(#kit-chromeDome)"/>')
    return ''.join(o)


# ---------- families not on the board yet (step 7) ----------

HARMONY = ['OCT +/−', '+5TH', '+4TH', 'MAJ 3RD', 'MIN 3RD', '+2ND', '−4TH', '−5TH', '−OCT', 'DETUNE']
SHIFT = ['+2 OCT', '+OCT', '+5TH', '+4TH', '−2ND', '−4TH', '−5TH', '−OCT', '−2 OCT', 'DIVE']


def warp(sel=('shift', 1), mix=.7, interval=.15, on=True, parts='all', outside=False):
    """Pitch pedal: expression treadle on the left, interval panel on the right (620 x 700)."""
    f = Face(620, 700, parts)
    w, h = f.w, f.h
    sk = PAL['red']['silk']
    f.add(stomp_shell(w, h, 'red', 'warp'))
    if outside:
        f.add(jacks(w, 150))
    tx, ty, tw, th = 26, 24, 314, h - 48
    f.add(f'<rect x="{tx - 4}" y="{ty - 3}" width="{tw + 8}" height="{th + 8}" rx="16" fill="#1c0503" opacity=".7"/>',
          f'<rect x="{tx}" y="{ty}" width="{tw}" height="{th}" rx="14" fill="url(#kit-cham-red)"/>',
          f'<rect x="{tx}" y="{ty}" width="{tw}" height="{th}" rx="14" fill="url(#kit-chamferV)"/>',
          f'<rect x="{tx + 10}" y="{ty + 8}" width="{tw - 20}" height="{th - 18}" rx="10" fill="url(#kit-face-red)"/>',
          f'<rect x="{tx + 10}" y="{ty + 8}" width="{tw - 20}" height="{th - 18}" rx="10" fill="#000" filter="{paint("warp")}"/>',
          f'<rect x="{tx + 10}" y="{ty + 8}" width="{tw - 20}" height="{th - 18}" rx="10" fill="url(#kit-sheen)"/>')
    rx, ry, rw, rh = tx + 30, ty + 30, tw - 60, th - 64
    f.add(f'<rect x="{rx - 3}" y="{ry - 3}" width="{rw + 6}" height="{rh + 6}" rx="10" fill="#0b0c0e"/>',
          f'<rect x="{rx}" y="{ry}" width="{rw}" height="{rh}" rx="8" fill="url(#kit-pad)"/>',
          f'<rect x="{rx}" y="{ry}" width="{rw}" height="{rh}" rx="8" fill="#000" filter="{rubber("warp")}"/>')
    y = ry + 16
    while y < ry + rh - 12:
        f.add(f'<rect x="{rx + 14}" y="{y:.1f}" width="{rw - 28}" height="5" rx="2.5" fill="#000" opacity=".55"/>',
              f'<rect x="{rx + 14}" y="{y - 1.6:.1f}" width="{rw - 28}" height="1.4" rx=".7" fill="#fff" opacity=".10"/>')
        y += 15
    cx, cy = rx + rw / 2, ry + rh / 2
    f.add(f'<rect x="{cx - 38}" y="{ry + 40}" width="76" height="{rh - 80}" rx="8" fill="#1d1f22"/>',
          f'<rect x="{cx - 38}" y="{ry + 40}" width="76" height="{rh - 80}" rx="8" fill="#000" filter="{rubber("warp")}"/>')
    kw = dict(size=60, weight=900, width=125, spacing=0.1)
    # raised lettering, read sideways (alone on the treadle: kept out of the gap check)
    for dy, st in ((2.2, 'fill:#000;fill-opacity:.8'), (-1.4, 'fill:#fff;fill-opacity:.12'), (0, 'fill:url(#kit-padType)')):
        f.add(f'<g transform="rotate(-90 {cx} {cy})">' + text_path('WARP', cx, cy + 21 + dy, style=st, **kw) + '</g>')
    for sx in (tx - 1, tx + tw + 1):
        f.add(f'<circle cx="{sx}" cy="{ty + th * .5}" r="9" fill="url(#kit-chromeDome)" stroke="#2b2e33" stroke-width="1"/>')
    px0, px1 = 362, 598
    mid = (px0 + px1) / 2
    f.text('WARP', mid, 78, 46, 800, 125, fill=sk, spacing=.04)
    f.text('PITCH SHIFTER', mid, 100, 10.5, 700, 112, fill=sk, spacing=.16)
    f.add(f'<rect x="{px0 + 4}" y="114" width="{px1 - px0 - 8}" height="2" fill="{sk}"/>')
    f.text('HARMONY', mid - 50, 136, 11, 800, 112, fill=sk, spacing=.06)
    f.text('SHIFT', mid + 50, 136, 11, 800, 112, fill=sk, spacing=.06)
    for i, (left, right) in enumerate(zip(HARMONY, SHIFT)):
        yy = 162 + i * 24
        f.text(left, mid - 14, yy + 3.8, 10.5, 700, 100, anchor='end', fill=sk)
        f.text(right, mid + 14, yy + 3.8, 10.5, 700, 100, anchor='start', fill=sk)
        for col, dx in (('harmony', -6), ('shift', 6)):
            lit = sel == (col, i)
            f.add(f'<circle cx="{mid + dx}" cy="{yy}" r="3.4" fill="{RED if lit else "#4a0b07"}"{" filter=\"url(#kit-glowR)\"" if lit else ""}/>')
    f.add(f'<rect x="{px0 + 4}" y="404" width="{px1 - px0 - 8}" height="2" fill="{sk}"/>')
    f.knob('INTERVAL', mid - 52, 462, 34, interval, 'black')
    f.knob('MIX', mid + 58, 466, 26, mix, 'black')
    f.text('INTERVAL', mid - 52, 520, 10.5, 800, 112, fill=sk, spacing=.06)
    f.text('MIX', mid + 58, 520, 10.5, 800, 112, fill=sk, spacing=.06)
    f.lamp('led', mid, 562, led_reach(7), lambda lit: led(mid, 562, 7, lit), on)
    f.add(footswitch(mid, 630, .78))
    for left, right in zip(HARMONY, SHIFT):  # the interval names stay on the panel
        assert mid - 14 - text_width(left, 10.5, 700, 100) > px0 + 2, left
        assert mid + 14 + text_width(right, 10.5, 700, 100) < px1 - 2, right
    return f.done()
