"""Exports the plugin's image layers: python3 tools/art/export.py <out dir>.

Writes, in <out dir>:
  *.svg           one file per image or filmstrip (no <text>, no var(): text is
                  outlined and the design tokens are resolved); `cargo xtask art`
                  rasterises them with resvg at 1x and 2x
  manifest.json   where everything goes (see docs in the plan, task 1)
  fonts/*.ttf     the static Archivo instances egui loads

The output is deterministic: no timestamps, sorted JSON keys, fixed number format.

Moving parts (knob caps, lamps) are captured while an object is drawn: the
functions that draw them are swapped for versions that draw only the fixed part
(ticks, label) and record the moving part for the manifest.
"""
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gear
import gear2
from gear2 import DEFS
from textpath import static_font
from tokens import resolve

gear.OUTLINE = True
_LED = gear2.led  # the real lamp, kept for the lamp images while Capture has swapped gear2.led

FRAMES = 128
SCALES = [1, 2]


def svg_doc(w, h, body, view=None, defs=True):
    x, y, vw, vh = view or (0, 0, w, h)
    return resolve(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {vw} {vh}">'
                   f'{DEFS if defs else ""}{body}</svg>\n')


class Export:
    def __init__(self, out):
        self.out = out
        self.images = {}      # name -> {"w", "h"}
        self.filmstrips = {}  # name -> {"frames", "cell"}
        self.objects = {}
        os.makedirs(out, exist_ok=True)

    def write_svg(self, name, svg):
        assert '<text' not in svg and 'var(' not in svg, name
        with open(os.path.join(self.out, name + '.svg'), 'w', encoding='utf-8', newline='\n') as fh:
            fh.write(svg)

    def image(self, name, w, h, body, view=None):
        self.images[name] = {'w': w, 'h': h}
        self.write_svg(name, svg_doc(w, h, body, view))

    def knob_filmstrip(self, style, r):
        """128 frames stacked vertically; frame k is the knob at value k/127, centred in its cell."""
        name = f'knob_{style}_r{r:g}'.replace('.', '_')
        if name in self.filmstrips:
            return name
        cell = 2 * math.ceil(r + 7)  # 7 px: the reach of the cap's drop shadow
        frames = ''.join(f'<g transform="translate({cell // 2} {k * cell + cell // 2})">'
                         f'{gear.knob(0, 0, r, k / (FRAMES - 1), style, parts="moving")}</g>' for k in range(FRAMES))
        self.filmstrips[name] = {'frames': FRAMES, 'cell': [cell, cell]}
        self.write_svg(name, svg_doc(cell, cell * FRAMES, frames))
        return name

    def lamp_images(self, r):
        """led_on / led_off (default radius) in a cell that holds the glow."""
        base = 'led' if r == 3.2 else f'led_r{r:g}'.replace('.', '_')
        cell = 2 * math.ceil(r * 3.2 + 16)
        for state in (True, False):
            body = f'<g transform="translate({cell // 2} {cell // 2})">{_LED(0, 0, state, r)}</g>'
            self.image(f'{base}_{"on" if state else "off"}', cell, cell, body)
        return f'{base}_on', f'{base}_off', cell


class Capture:
    """Replaces the drawing functions of gear2 for the duration of one object."""

    def __init__(self, ex):
        self.ex, self.knobs, self.lamps, self.hits = ex, [], [], []
        self.saved = {}

    def __enter__(self):
        for name in ('knob', 'led', 'footswitch', 'jewel', 'chan_buttons', 'eq_sliders'):
            self.saved[name] = getattr(gear2, name)
        orig_foot = self.saved['footswitch']
        ex = self.ex

        def knob(cx, cy, r, v, style='black', **kw):
            cx, cy = round(cx), round(cy)  # whole pixels: one filmstrip serves every knob of that size
            strip = ex.knob_filmstrip(style, r)
            self.knobs.append({'label': kw.get('label'), 'filmstrip': strip, 'cx': cx, 'cy': cy})
            return self.saved['knob'](cx, cy, r, v, style, parts='fixed', **kw)

        def led(cx, cy, on=True, r=3.2):
            cx, cy = round(cx), round(cy)
            on_name, off_name, cell = ex.lamp_images(r)
            self.lamps.append({'name': 'led', 'on': on_name, 'off': off_name, 'cx': cx, 'cy': cy})
            return ''

        def footswitch(cx, cy, r=12):
            reach = math.ceil(r * 1.32) + 1  # the hex nut
            self.hits.append({'name': 'footswitch', 'rect': [round(cx) - reach, round(cy) - reach, 2 * reach, 2 * reach]})
            return orig_foot(cx, cy, r)

        def unsupported(name):
            def fn(*a, **k):
                raise NotImplementedError(f'{name}() has no capture yet; add it with the object that needs it')
            return fn

        gear2.knob, gear2.led, gear2.footswitch = knob, led, footswitch
        gear2.jewel = unsupported('jewel')
        gear2.chan_buttons = unsupported('chan_buttons')
        gear2.eq_sliders = unsupported('eq_sliders')
        return self

    def __exit__(self, *exc):
        for name, fn in self.saved.items():
            setattr(gear2, name, fn)
        return False


def pedal_ember(ex):
    """EMBER as placed in the window (tools/art/window3.py, floor(): x 206, y 102)."""
    X, Y, W, H = 206, 102, 104, 176
    with Capture(ex) as cap:
        body = gear2.stomp(0, 0, W, H, 'var(--ember-500)', 'EMBER', [('DRIVE', .12), ('LEVEL', .85), ('TONE', .6)],
                           'var(--gear-ink)', knob_style='cream')
    # The pedal's drop shadow is a layer of its own, so the body is exactly W x H.
    assert body.count('<g filter="url(#drop)">') == 1
    ex.image('ember_body', W, H, body.replace('<g filter="url(#drop)">', '<g>', 1))
    pad = 28
    shadow = f'<g filter="url(#drop)"><rect x="0" y="0" width="{W}" height="{H}" rx="10" fill="#000"/></g>'
    ex.image('ember_shadow', W + 2 * pad, H + 2 * pad, shadow, view=(-pad, -pad, W + 2 * pad, H + 2 * pad))
    ex.objects['ember'] = {'image': 'ember_body', 'x': X, 'y': Y, 'shadow': {'image': 'ember_shadow', 'dx': -pad, 'dy': -pad},
                           'knobs': cap.knobs, 'lamps': cap.lamps, 'hits': cap.hits}


def fonts(out):
    """Static instances for egui: Archivo Regular and Archivo Expanded Black."""
    d = os.path.join(out, 'fonts')
    os.makedirs(d, exist_ok=True)
    for fname, wght, wdth in (('Archivo-Regular.ttf', 400, 100), ('Archivo-ExpandedBlack.ttf', 900, 125)):
        static_font(wght, wdth).save(os.path.join(d, fname))


def main(out):
    ex = Export(out)
    pedal_ember(ex)
    fonts(out)
    manifest = {'scales': SCALES, 'images': ex.images, 'filmstrips': ex.filmstrips, 'objects': ex.objects}
    with open(os.path.join(out, 'manifest.json'), 'w', encoding='utf-8', newline='\n') as fh:
        json.dump(manifest, fh, indent=2, sort_keys=True, ensure_ascii=False)
        fh.write('\n')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit('usage: export.py <out dir>')
    main(sys.argv[1])
