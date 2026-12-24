"""Exports the plugin's image layers: python3 tools/art/export.py <out dir>.

Writes, in <out dir>:
  *.svg           one file per image or filmstrip (no <text>, no var(): text is
                  outlined and the design tokens are resolved); `cargo xtask art`
                  rasterises them with resvg at 1x and 2x
  manifest.json   where everything goes (format: tools/art/README.md)
  fonts/*.ttf     the static Archivo instances egui loads

The output is deterministic: no timestamps, sorted JSON keys, fixed number format.

The window's geometry is tools/art/window3.py's: its zones, and the scale the pedals and the amp are drawn at.
Every image is rasterised at the size it has in the window.
Moving parts (knob caps, lamps, toggles, slider caps) are captured while an
object is drawn: the functions that draw them are swapped for versions that
draw only the fixed part (ticks, label, slider track) and record the moving
part for the manifest. Each moving part is exported once, as a filmstrip or as
a pair of images.

The pedals of the board are kit faces (kit.Face): drawn
with parts='fixed', they list their knobs, lamps and click zones themselves.
"""
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import board_pedals
import cabinet
import gear
import gear2
import kit
import installer_art
import rampart
import regent
import sovereign
import settings_art
import tn1
import window3
from textpath import static_font
from tokens import resolve

gear.OUTLINE = True
DEFS = gear2.DEFS.replace('</defs>', cabinet.DEFS + '</defs>')
# The real drawings, kept for the lamp and toggle images while Capture has swapped them.
_LED, _JEWEL, _TOGGLE, _TUBE_GLOW = gear2.led, gear2.jewel, gear2.toggle, gear2.tube_glow

FRAMES = 128
SCALES = [1, 2]
WIN_W, WIN_H = 1200, 870
GEQ_LABELS = ['80', '240', '750', '2.2K', '6.6K']


def svg_doc(w, h, body, view=None, defs=True):
    x, y, vw, vh = view or (0, 0, w, h)
    return resolve(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {vw} {vh}">'
                   f'{DEFS if defs else ""}{body}</svg>\n')


def num(v, digits=2):
    """A coordinate for the manifest: an int when whole, else rounded to 0.01."""
    v = round(v, digits)
    return int(v) if v == int(v) else v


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
        assert name not in self.images and name not in self.filmstrips, name
        self.images[name] = {'w': w, 'h': h}
        self.write_svg(name, svg_doc(w, h, body, view))

    def region(self, name, x, y, w, h, body):
        """An image of the window area (x, y, w, h); `body` is drawn in window coordinates."""
        self.image(name, w, h, body, view=(x, y, w, h))

    def centred(self, name, w, h, body, scale=1):
        """An image of w x h whose centre is the origin of `body`, drawn at `scale` (lamps, toggles, caps).
        Made once."""
        if name not in self.images:
            assert w % 2 == 0 and h % 2 == 0, name  # whole-pixel centre at both scales
            self.image(name, w, h, f'<g transform="translate({w // 2} {h // 2}) scale({scale})">{body}</g>')
        return name

    def knob_filmstrip(self, style, r, scale=1):
        """128 frames stacked vertically; frame k is the knob at value k/127, centred in its cell. The knob, of
        radius r, is drawn at `scale`: `knob_<style>_r<px>`."""
        name = f'knob_{style}_r{num(r * scale):g}'.replace('.', '_')
        if name in self.filmstrips:
            return name
        # 5.8: the reach of the cap's drop shadow, offset 2 and blurred by 1.6, up to 2.4 standard deviations
        cell = 2 * math.ceil((r + 5.8) * scale)
        frames = ''.join(f'<g transform="translate({cell // 2} {k * cell + cell // 2}) scale({scale})">'
                         f'{gear.knob(0, 0, r, k / (FRAMES - 1), style, parts="moving")}</g>' for k in range(FRAMES))
        self.filmstrips[name] = {'frames': FRAMES, 'cell': [cell, cell]}
        self.write_svg(name, svg_doc(cell, cell * FRAMES, frames))
        return name

    def kit_knob_filmstrip(self, style, r, scale):
        """A kit knob (kit.knob) of radius r face units, drawn at `scale`: `knob_skirt_<style>_r<px>`."""
        px = num(r * scale)
        name = f'knob_skirt_{style}_r{px:g}'.replace('.', '_')
        if name in self.filmstrips:
            return name
        cell = 2 * math.ceil(kit.knob_reach(r) * scale)
        frames = ''.join(f'<g transform="translate({cell // 2} {k * cell + cell // 2}) scale({scale:.6f})">'
                         f'{kit.knob(0, 0, r, k / (FRAMES - 1), style)}</g>' for k in range(FRAMES))
        self.filmstrips[name] = {'frames': FRAMES, 'cell': [cell, cell]}
        self.write_svg(name, svg_doc(cell, cell * FRAMES, frames))
        return name

    def sprite(self, name, cx, cy, reach, scale, svg):
        """`svg` (face units) around (cx, cy), drawn at `scale` in an image centred on the whole pixel
        nearest to (cx, cy) · scale; the fraction is kept inside the image, so the sprite lands exactly
        where the face has it. `reach`: from the centre, or (across, down). Returns (name, pixel centre
        x, y)."""
        px, py = cx * scale, cy * scale
        rx, ry = round(px), round(py)
        w, h = (2 * math.ceil(r * scale + 1) for r in (reach if isinstance(reach, tuple) else (reach, reach)))
        self.centred(name, w, h, f'<g transform="translate({px - rx:.3f} {py - ry:.3f}) scale({scale:.6f}) '
                                    f'translate({-cx:.3f} {-cy:.3f})">{svg}</g>')
        return name, rx, ry

    def on_off(self, base, reach, scale, draw):
        """`<base>_on` and `<base>_off`, from draw(on) centred on the origin, `reach` around it."""
        cell = 2 * math.ceil(reach * scale)
        for state in (True, False):
            self.centred(f'{base}_{"on" if state else "off"}', cell, cell, draw(state), scale)
        return f'{base}_on', f'{base}_off'

    def lamp_images(self, r, scale):
        """led_on / led_off (default radius) in a cell that holds the glow."""
        base = 'led' if r == 3.2 else f'led_r{r:g}'.replace('.', '_')
        return self.on_off(base, r * 3.2 + 16, scale, lambda on: _LED(0, 0, on, r))

    def jewel_images(self, r, scale):
        # glow: a disc of 2.2 r blurred by 5
        return self.on_off(f'jewel_r{num(r * scale):g}'.replace('.', '_'), r * 2.2 + 16, scale,
                           lambda on: _JEWEL(0, 0, r, on))

    def chan_lamp_images(self, i, scale):
        cell = 2 * math.ceil(22 * scale)
        # lit: the channel's own colour with its glow (r 5 blurred by 5)
        on = self.centred(f'chan_lamp_{i + 1}_on', cell, cell, gear2.chan_lamp(0, 0, i, True), scale)
        # unlit: the same dark lens (#2a2420) for the three channels, so one image serves them all
        off = self.centred('chan_lamp_off', cell, cell, gear2.chan_lamp(0, 0, 0, False), scale)
        return on, off

    def toggle_images(self, scale, base='toggle'):
        # the lever reaches 11.4 from the pivot, plus the small drop shadow
        w, h = 2 * math.ceil(12 * scale), 2 * math.ceil(19 * scale)
        return (self.centred(f'{base}_up', w, h, _TOGGLE(0, 0, True), scale),
                self.centred(f'{base}_down', w, h, _TOGGLE(0, 0, False), scale))


class Capture:
    """Replaces the drawing functions of gear2 (and of the modules that imported them) for the duration of one
    object, drawn in its own units and placed at `at` in the window at `scale` (window3.placed). What it
    records is in window pixels relative to `origin`, the object's top-left corner in the window."""

    NAMES = ('row', 'knob', 'led', 'footswitch', 'jewel', 'chan_buttons', 'eq_sliders', 'minitoggle', 'tube_glow')

    def __init__(self, ex, origin=(0, 0), at=(0, 0), scale=1):
        self.ex, self.origin, self.at, self.scale = ex, origin, at, scale
        self.knobs, self.lamps, self.hits, self.toggles, self.sliders, self.glows = [], [], [], [], [], []
        self.saved = []

    def rel(self, x, y):
        """The point (x, y) of the drawing, in the manifest."""
        wx, wy = window3.in_window(x, y, self.at, self.scale)
        return num(wx - self.origin[0]), num(wy - self.origin[1])

    def snap(self, x, y):
        """The point of the drawing nearest to (x, y) that falls on a whole pixel of the window."""
        return tuple(num((round(w) - o) / self.scale, 3)
                     for w, o in zip(window3.in_window(x, y, self.at, self.scale), self.at))

    def row(self, x, step, n):
        """gear2.row on whole pixels of the window: one whole-pixel step, and the row's middle where the drawing
        has it, within half a pixel."""
        (first, _), (last, _) = (window3.in_window(v, 0, self.at, self.scale) for v in (x, x + (n - 1) * step))
        px = round(step * self.scale)
        start = round((first + last - (n - 1) * px) / 2)
        return [num((start + i * px - self.at[0]) / self.scale, 3) for i in range(n)]

    def zone(self, name, x, y, w, h, **extra):
        rx, ry = self.rel(x, y)
        self.hits.append({'name': name, 'rect': [rx, ry, num(w * self.scale), num(h * self.scale)], **extra})

    def manifest(self, image, x, y, **extra):
        obj = {'image': image, 'x': x, 'y': y}
        for key in ('knobs', 'lamps', 'hits', 'toggles', 'sliders'):
            if getattr(self, key):
                obj[key] = getattr(self, key)
        obj.update(extra)
        return obj

    def __enter__(self):
        orig = {name: getattr(gear2, name) for name in self.NAMES}
        ex, scale = self.ex, self.scale

        def lamp(name, images, x, y):
            rx, ry = self.rel(x, y)
            self.lamps.append({'name': name, 'on': images[0], 'off': images[1], 'cx': rx, 'cy': ry})

        def knob(cx, cy, r, v, style='black', **kw):
            cx, cy = self.snap(cx, cy)  # whole pixels: one filmstrip serves every knob of that size
            strip = ex.knob_filmstrip(style, r, scale)
            rx, ry = self.rel(cx, cy)
            self.knobs.append({'label': kw.get('key') or kw.get('label'), 'filmstrip': strip, 'cx': rx, 'cy': ry})
            return orig['knob'](cx, cy, r, v, style, parts='fixed', **kw)

        def led(cx, cy, on=True, r=3.2):
            lamp('led', ex.lamp_images(r, scale), *self.snap(cx, cy))
            return ''

        def footswitch(cx, cy, r=12):
            reach = math.ceil(r * 1.32) + 1  # the hex nut
            x, y = self.snap(cx, cy)
            self.zone('footswitch', x - reach, y - reach, 2 * reach, 2 * reach)
            return orig['footswitch'](cx, cy, r)

        def jewel(cx, cy, r=5, on=True):
            lamp('jewel', ex.jewel_images(r, scale), *self.snap(cx, cy))
            return ''

        def chan_buttons(x, y, active=2, ink='var(--ink-100)'):
            for i, (bx, label) in enumerate(zip(self.row(x, 22, 3), ['I', 'II', 'III'])):
                name = f'chan_{i + 1}'
                lamp(name, ex.chan_lamp_images(i, scale), *self.snap(bx, y - 16))
                self.zone(name, bx - 9, y - 8, 18, 16, label=label)  # the button and 2 around it
            return orig['chan_buttons'](x, y, active, ink, parts='fixed')

        def eq_sliders(x, y, vals, h=40, ink='var(--ink-100)'):
            assert len(vals) == len(GEQ_LABELS)
            # the cap reaches 5.2 on each side; above and below it, room to grab it
            cap = ex.centred('slider_cap', 2 * math.ceil(5.2 * scale), 2 * math.ceil(5 * scale),
                             gear2.slider_cap(0, 0), scale)
            for sx, label in zip(self.row(x, 13, len(vals)), GEQ_LABELS):
                (cx, top), (_, bottom) = self.rel(sx, y), self.rel(sx, y + h)
                self.sliders.append({'label': label, 'cap': cap, 'cx': cx, 'top': top, 'bottom': bottom})
            return orig['eq_sliders'](x, y, vals, h, ink, parts='fixed')

        def minitoggle(cx, cy, up=True, label=None):
            assert label, 'a captured toggle needs its label'
            up_name, down_name = ex.toggle_images(scale)
            cx, cy = self.snap(cx, cy)
            rx, ry = self.rel(cx, cy)
            name = label.lower()
            self.toggles.append({'name': name, 'label': label, 'up': up_name, 'down': down_name, 'cx': rx, 'cy': ry})
            # gear.toggle(): body r 5.5, lever tip 9 above (up) or below (down) with a r 2.4 ball, so it spans
            # 11 across and +-11.4 up and down over both states; the zone adds 2 of margin
            self.zone(name, cx - 8, cy - 13, 16, 26)
            return ''

        # RAMPART's own parts
        ice, channel_lamp = rampart.ice_jewel, rampart.channel_lamp

        def ice_jewel(cx, cy, r, on):
            images = ex.on_off(f'jewel_ice_r{num(r * scale):g}'.replace('.', '_'), r * 2.2 + 16, scale,
                               lambda lit: ice_drawn(r, lit))
            lamp('jewel', images, *self.snap(cx, cy))
            return ''

        def ice_drawn(r, lit):
            with_jewel, rampart.jewel = rampart.jewel, _JEWEL
            try:
                return f'<defs>{rampart.DEFS}</defs>{ice(0, 0, r, lit)}'
            finally:
                rampart.jewel = with_jewel

        def rampart_lamp(cx, cy, name, on):
            cell = 2 * math.ceil(22 * scale)
            images = [ex.centred(f'rampart_{which}', cell, cell, channel_lamp(0, 0, name, lit), scale)
                      for which, lit in ((f'{name.lower()}_on', True), ('lamp_off', False))]
            lamp(name.lower(), images, *self.snap(cx, cy))
            return ''

        def small_toggle(cx, cy, up, label):
            k = scale * rampart.SMALL
            up_name, down_name = ex.toggle_images(k, 'toggle_small')
            cx, cy = self.snap(cx, cy)
            rx, ry = self.rel(cx, cy)
            name = label.lower()
            self.toggles.append({'name': name, 'label': label, 'up': up_name, 'down': down_name, 'cx': rx, 'cy': ry})
            self.zone(name, cx - 7, cy - 7.5, 14, 15)  # they stand 16 apart
            return ''

        # REGENT's knobs that pull: the word and the shaft are a lamp, behind the knob; the word is the switch
        pull_drawn = regent.pull

        def pull(cx, cy, word, out):
            name = word.lower()
            cx, cy = self.snap(cx, cy)
            lamp(name, ex.on_off(f'regent_{name}', 30, scale, lambda lit: pull_drawn(0, 0, word, lit)), cx, cy)
            self.zone(name, cx - 17, cy + 16.2, 34, 11)
            return ''

        def tube_glow(x, y, w, h, on=True):
            self.glows.append((x, y, w, h))
            return ''

        for name, fn in (('row', self.row), ('knob', knob), ('led', led), ('footswitch', footswitch), ('jewel', jewel),
                         ('chan_buttons', chan_buttons), ('eq_sliders', eq_sliders), ('minitoggle', minitoggle),
                         ('tube_glow', tube_glow), ('ice_jewel', ice_jewel), ('channel_lamp', rampart_lamp),
                         ('small_toggle', small_toggle), ('pull', pull)):
            for mod in (gear2, window3, rampart, regent, sovereign):
                if not hasattr(mod, name):
                    continue
                self.saved.append((mod, name, getattr(mod, name)))
                setattr(mod, name, fn)
        return self

    def __exit__(self, *exc):
        for mod, name, fn in reversed(self.saved):
            setattr(mod, name, fn)
        return False


def body_without_drop(body):
    """The object's own drop shadow (its first `drop` filter) is left out: it is drawn apart, under it."""
    assert body.count('<g filter="url(#drop)">') >= 1
    return body.replace('<g filter="url(#drop)">', '<g>', 1)


def silhouette(x, y, w, h, rx, fill='#000', scale=1):
    """A box with its drop shadow: the shadow of an object drawn in another layer. The shadow's own size
    follows `scale`, the object's."""
    box = f'<rect width="{num(w / scale, 3)}" height="{num(h / scale, 3)}" rx="{num(rx / scale, 3)}" fill="{fill}"/>'
    return window3.placed(f'<g filter="url(#drop)">{box}</g>', (x, y), scale)


def shadow_image(ex, name, w, h, rx, scale=1):
    """The drop shadow of a w x h box as its own layer, padded so the blur fits. Returns the manifest entry."""
    pad = math.ceil(28 * scale)
    ex.image(name, w + 2 * pad, h + 2 * pad, silhouette(0, 0, w, h, rx, scale=scale),
             view=(-pad, -pad, w + 2 * pad, h + 2 * pad))
    return {'image': name, 'dx': -pad, 'dy': -pad}


# ---------- top bar ----------

def vfd_entry(x, y, w, h, dot):
    """The manifest's `vfd`: where the display gear2.vfd(x, y, w, h, text, dot) puts its dots."""
    vfd = {k: (num(v) if isinstance(v, float) else [num(c) for c in v] if isinstance(v, list) else v)
           for k, v in gear2.vfd_layout(x, y, w, h, dot).items()}
    vfd['color'] = resolve(vfd['color'])
    vfd['glow_blur'] = 1.6
    return vfd


def vfd_object(ex, name, x, y, w, h, dot, image):
    """A display of its own at (x, y) in the window: its dark window `image` (made once, with 1 px around it for
    its edge), its dots' layout and the glare over them. Returns its manifest entry."""
    glare = f'{image}_glare'
    if image not in ex.images:
        ex.image(image, w + 2, h + 2, gear2.vfd(1, 1, w, h, '', dot, parts='frame'))
        ex.region(glare, 4, 4, w - 6, math.ceil((h - 6) * 0.4), gear2.vfd(1, 1, w, h, '', dot, parts='glare'))
    ex.objects[name] = {'image': image, 'x': x - 1, 'y': y - 1, 'vfd': vfd_entry(1, 1, w, h, dot),
                        'overlays': [{'image': glare, 'x': 4, 'y': 4}]}
    return ex.objects[name]


def topbar(ex):
    with Capture(ex) as cap:
        body = window3.topbar(WIN_W, step3=True)
    ex.region('topbar', 0, 0, WIN_W, 56, body)
    assert len(cap.knobs) == 1
    cap.knobs[0]['label'] = 'VOLUME'
    x, y, w, h, dot = window3.VFD
    vfd = vfd_entry(x, y, w, h, dot)
    ex.region('vfd_glare', x + 3, y + 3, w - 6, math.ceil((h - 6) * 0.4), gear2.vfd(x, y, w, h, '', dot, parts='glare'))
    # 28 px squares around the icons. window3.icon_fork(x, y) is drawn from y-9 to y+11 (its centre is y+1,
    # hence -13); window3.icon_cog(x, y) is round about (x, y), radius 9 plus its stroke (hence -14).
    hits = [{'name': 'fork', 'rect': [window3.FORK[0] - 14, window3.FORK[1] + 1 - 14, 28, 28]},
            {'name': 'cog', 'rect': [window3.COG[0] - 14, window3.COG[1] - 14, 28, 28]},
            {'name': 'previous', 'rect': [window3.PREVIOUS - 14, 14, 28, 28]},
            {'name': 'next', 'rect': [window3.NEXT - 14, 14, 28, 28]}]
    ex.objects['topbar'] = {'image': 'topbar', 'x': 0, 'y': 0, 'knobs': cap.knobs, 'hits': hits, 'vfd': vfd,
                            'overlays': [{'image': 'vfd_glare', 'x': x + 3, 'y': y + 3}]}

    # The live tuner: the note on its dots, then a strip of segments the plugin draws. A click opens the TN-1.
    x, y, w, h, dot = window3.TUNER
    tuner = vfd_object(ex, 'live_tuner', x, y, w, h, dot, 'live_tuner')
    left, top = tuner['vfd']['rect'][:2]
    strip = window3.TUNER_STRIP
    tuner['strip'] = {**strip, 'x': left + strip['x'], 'y': top + strip['y']}
    tuner['hits'] = [{'name': 'open', 'rect': [left, top, w, h]}]

    lip_y = 26  # the lip rises 6.3 px above the bottom of the face
    for name, (x, y, w, h), label in (('vu_in', window3.VU_IN, 'IN'), ('vu_out', window3.VU_OUT, 'OUT')):
        ex.region(name, x, y, w, h, gear2.vu(x, y, w, h, 0, label, parts='face'))
        if 'vu_lip' not in ex.images:
            ex.region('vu_lip', x, y + lip_y, w, h - lip_y, gear2.vu(x, y, w, h, 0, label, parts='lip'))
        nd = gear2.vu_needle(x, y, w, h)
        needle = {'cx': num(nd['cx'] - x), 'cy': num(nd['cy'] - y), 'length': num(nd['length']),
                  'from_deg': nd['from_deg'], 'to_deg': nd['to_deg'], 'red_from_deg': nd['red_from_deg'],
                  'width': 1.1, 'color': '#14110c', 'clip': [0, 0, w, h]}
        ex.objects[name] = {'image': name, 'x': x, 'y': y, 'needle': needle,
                            'overlays': [{'image': 'vu_lip', 'x': 0, 'y': lip_y}]}


# ---------- floor ----------

def kit_object(ex, name, face, x, y, w, h, rx, without=()):
    """A kit face as an object: its body `<name>_body` (w x h at (x, y) in the window), drop shadow, knobs
    (kit filmstrips), lamps and click zones (`without`: the names of the lamps and zones to leave out)."""
    k = w / face.w
    assert abs(face.h * k - h) < 1, name
    ex.image(f'{name}_body', w, h, f'<g transform="scale({k:.6f})">{face.svg}</g>')
    shadow = shadow_image(ex, f'{name}_shadow', w, h, rx, window3.PEDAL_SCALE)
    obj = {'image': f'{name}_body', 'x': x, 'y': y, 'shadow': shadow}
    kit_controls(ex, name, face, k, obj, without)
    ex.objects[name] = obj


def kit_controls(ex, name, face, k, obj, without=()):
    """The manifest entries of a face drawn at scale k: knobs, lamps (sprites named after the object) and
    hits, relative to the face's top left corner. `without`: the names of the lamps and zones to leave out."""
    def kept(entries):
        return [e for e in entries if e['name'] not in without]
    knobs = []
    for kn in face.knobs:
        strip = ex.kit_knob_filmstrip(kn['style'], kn['r'], k)
        # whole pixels: one filmstrip serves every knob of that size
        knobs.append({'label': kn['label'], 'filmstrip': strip, 'cx': round(kn['cx'] * k), 'cy': round(kn['cy'] * k)})
    lamps = []
    for lamp in kept(face.lamps):
        states = (True,) if lamp['body_off'] else (True, False)
        images = {}
        for on in states:
            images[on], cx, cy = ex.sprite(f'{name}_{lamp["name"]}_{"on" if on else "off"}', lamp['cx'], lamp['cy'],
                                           lamp['reach'], k, lamp['draw'](on))
        lamps.append({'name': lamp['name'], 'on': images[True], 'off': images.get(False), 'cx': cx, 'cy': cy})
    hits = [{'name': h['name'], 'rect': [num(v * k) for v in h['rect']]} for h in kept(face.hits)]
    for key, entries in (('knobs', knobs), ('lamps', lamps), ('hits', hits)):
        if entries:
            obj[key] = entries


def floor(ex):
    y0, y1 = window3.FLOOR
    ex.region('floor', 0, y0, WIN_W, y1 - y0, window3.rails(WIN_W, y0, y1))
    ex.objects['floor'] = {'image': 'floor', 'x': 0, 'y': y0}

    rects = window3.board_rects()
    # The board shows its lamps unlit: the plugin lights them.
    faces = {'tn1': tn1.face(parts='fixed'), 'clamp': gear2.clamp_pedal(parts='fixed'),
             'ember': gear2.ember_pedal(parts='fixed'), 'rime': board_pedals.rime(parts='fixed'),
             'whorl': board_pedals.whorl(parts='fixed'), 'wake': board_pedals.wake(parts='fixed')}
    radii = {name: num(units * rects[name][2] / kit.W) for name, units in
             (('tn1', 16), ('clamp', 16), ('ember', 24), ('rime', 24), ('whorl', 24), ('wake', 16))}  # the faces' corners
    # the small TN-1's plugs are the cables layer's, and its buttons are too small to press
    without = {'tn1': {'plug_output', 'plug_bypass', *tn1.BUTTONS, *tn1.PITCH}}
    for name, face in faces.items():
        kit_object(ex, name, face, *rects[name], radii[name], without.get(name, ()))
    # The small TN-1 opens from anywhere on its body: its face shows the note, its buttons do nothing.
    pedal, = (hit for hit in ex.objects['tn1']['hits'] if hit['name'] == 'pedal')
    pedal['rect'] = [0, 0, *rects['tn1'][2:]]

    # Where each pedal's cables plug in, from its top; the TN-1 has two outputs (rule R42).
    for name in faces:
        ex.objects[name]['jacks'] = {'in': jack(name), 'out': jack(name)}
    ex.objects['tn1']['jacks']['bypass'] = round(tn1.JACK_Y['bypass'] * rects['tn1'][2] / kit.W)

    # The plugs and the bare jack; the plugin places them and draws the cables between them.
    k = window3.PEDAL_SCALE
    for name, side in (('plug_l', 'l'), ('plug_r', 'r')):
        ex.centred(name, 2 * math.ceil(28 * k), 2 * math.ceil(28 * k), gear2.plug(0, 0, side)[0], k)
    ex.centred('jack_nut', 2 * math.ceil(4 * k), 2 * math.ceil(7 * k), gear2.jack_nut(0, 0), k)
    ex.centred('plug_front', 2 * math.ceil(14 * window3.AMP_SCALE), 2 * math.ceil(14 * window3.AMP_SCALE),
               window3.plug_front(0, 0), window3.AMP_SCALE)
    ex.objects['patch'] = {'image': 'plug_front', 'x': 0, 'y': 0, 'sprites': ['plug_l', 'plug_r', 'jack_nut']}


def jack(name):
    """How far the side jacks are from the top of the pedal `name`, in the window's pixels."""
    return round(window3.KIT_JACKS[name] * window3.PEDAL_SCALE * 100 / kit.W)


# ---------- stage ----------

def stage(ex):
    y0, y1 = window3.STAGE
    k = window3.AMP_SCALE
    (hw, hh), head_at = window3.HEAD, window3.HEAD_AT
    cab_at = window3.CAB_AT
    # The head's image: whole pixels, 0.2 px wider than the gear on each side.
    x, w = math.floor(head_at[0]), math.ceil(hw * k)

    # The stage is still: the shadows of the head and the cabinet fall on it, and the head's handle stands above it.
    ground = (f'<ellipse cx="{head_at[0] + hw * k / 2}" cy="{head_at[1] + hh * k + 4}" rx="{hw * k / 2 + 12}" ry="12" fill="#000" '
              'opacity=".85" filter="url(#cab-soft)"/>')
    body = (f'<rect x="0" y="{y0}" width="{WIN_W}" height="{y1 - y0}" fill="url(#cab-room)"/>' + ground
            + cabinet.ground(*cab_at) + window3.placed(gear2.handle(hw / 2, 0), head_at, k))
    ex.region('stage', 0, y0, WIN_W, y1 - y0, body)
    ex.objects['stage'] = {'image': 'stage', 'x': 0, 'y': y0}

    ex.region('cab_a', *cab_at, cabinet.W, cabinet.H, window3.placed(cabinet.box(), cab_at, 1))
    ex.objects['cab_a'] = {'image': 'cab_a', 'x': cab_at[0], 'y': cab_at[1]}
    # The tip of the microphone is the centre of its images: the plugin puts it where the player drags it.
    for name, drawing in (('mic_shadow', cabinet.mic_shadow()), ('mic', cabinet.mic())):
        ex.centred(name, 208, 320, drawing)
    ex.objects['mic'] = {'image': 'mic', 'x': 0, 'y': 0, 'sprites': ['mic_shadow']}

    y, h = head_at[1], math.ceil(hh * k)
    with Capture(ex, origin=(x, y), at=head_at, scale=k) as cap:
        amp, jack = gear2.amp_forge(0, 0, hw, hh, 'A', res_eq=True)
    assert jack == window3.amp_input(0, 0, hw, hh)
    ex.region('forge_a', x, y, w, h, window3.placed(body_without_drop(amp), head_at, k))
    # The tube glow shines through the plate, behind the badge, the tag and the panel: masked by them.
    assert len(cap.glows) == 1
    gh = 112
    mask = (f'<mask id="glowMask" maskUnits="userSpaceOnUse" x="0" y="0" width="{hw}" height="{gh}">'
            f'<rect width="{hw}" height="{gh}" fill="#fff"/>{gear2.forge_glow_mask(0, 0, hw, hh, "A")}</mask>')
    glow = f'{mask}<g mask="url(#glowMask)">{window3.with_room(_TUBE_GLOW(*cap.glows[0], True), "tubeGlow", 14)}</g>'
    glow_h = 2 * math.ceil(gh * k / 2)
    ex.region('forge_glow', x, y, w, glow_h, window3.placed(glow, head_at, k))
    cap.lamps.append({'name': 'tube_glow', 'on': 'forge_glow', 'off': None, 'cx': w // 2, 'cy': glow_h // 2})
    jx, jy = window3.in_window(*jack, head_at, k)
    cap.zone('name', *gear2.FORGE_BADGE)
    amp_input = [round(jx - x), round(jy - y)]
    ex.objects['forge_a'] = cap.manifest('forge_a', x, y, input=amp_input)

    # RAMPART, in the same place, with its jack where FORGE has its own.
    with Capture(ex, origin=(x, y), at=head_at, scale=k) as cap:
        amp, jack = rampart.amp_rampart(0, 0, hw, hh)
    assert jack == window3.amp_input(0, 0, hw, hh)
    ex.region('rampart_a', x, y, w, h, window3.placed(body_without_drop(amp), head_at, k))
    cap.zone('name', *rampart.NAME_PLATE)
    ex.objects['rampart_a'] = cap.manifest('rampart_a', x, y, input=amp_input)

    # REGENT, likewise.
    with Capture(ex, origin=(x, y), at=head_at, scale=k) as cap:
        amp, jack = regent.amp_regent(0, 0, hw, hh)
    assert jack == window3.amp_input(0, 0, hw, hh)
    ex.region('regent_a', x, y, w, h, window3.placed(body_without_drop(amp), head_at, k))
    cap.zone('name', *regent.NAME)
    ex.objects['regent_a'] = cap.manifest('regent_a', x, y, input=amp_input)

    # SOVEREIGN, with a second input beside the first: each jack is a zone, centred on it.
    with Capture(ex, origin=(x, y), at=head_at, scale=k) as cap:
        amp, jack = sovereign.amp_sovereign(0, 0, hw, hh)
    assert jack == window3.amp_input(0, 0, hw, hh)
    ex.region('sovereign_a', x, y, w, h, window3.placed(body_without_drop(amp), head_at, k))
    cap.zone('name', *sovereign.NAME)
    for name, at in (('jack_1', 'I'), ('jack_2', 'II')):
        cap.zone(name, dict(sovereign.JACKS)[at] - 13, jack[1] - 14, 26, 28)
    ex.objects['sovereign_a'] = cap.manifest('sovereign_a', x, y, input=amp_input)


# ---------- TN-1, open ----------

def tn1_big(ex):
    """The TN-1 opened over the window, at 440 x 778: the body unlit (with its two bare output jacks, out of
    the box on the right), a lit sprite for each light and for the plug in each output jack, the buttons' and
    jacks' zones, and where each tuning mode is printed on the scale (`modes`: label and the LED it sits
    under, in printed order)."""
    face = tn1.face(parts='fixed')
    X, Y = (WIN_W - face.w) // 2, (WIN_H - face.h) // 2  # the box centred on the window
    ex.image('tn1_big', face.w + tn1.OUTSIDE_W, face.h, face.svg)
    obj = {'image': 'tn1_big', 'x': X, 'y': Y, 'shadow': shadow_image(ex, 'tn1_big_shadow', face.w, face.h, 16),
           'modes': [{'label': label, 'led': led} for label, led in tn1.MODES]}
    kit_controls(ex, 'tn1_big', face, 1, obj)
    ex.objects['tn1_big'] = obj


# ---------- settings panel ----------

def settings(ex):
    """The settings panel (rule R43): the plate and its shadow, the sprites the interface places itself
    (`sprites`), the controls' zones; and its three displays, objects of their own like the top bar's: the
    dark window, the dots' layout and the glare over them."""
    art = settings_art
    ex.image('settings_panel', art.W, art.H, art.DEFS + art.panel())
    pad = art.SHADOW_PAD
    ex.image('settings_shadow', art.W + 2 * pad, art.H + 2 * pad, art.DEFS + art.shadow(),
             view=(-pad, -pad, art.W + 2 * pad, art.H + 2 * pad))
    for name, (w, h, body) in art.SPRITES.items():
        ex.image(name, w, h, art.DEFS + body)
    ex.objects['settings_panel'] = {'image': 'settings_panel', 'x': art.X, 'y': art.Y,
                                    'shadow': {'image': 'settings_shadow', 'dx': -pad, 'dy': -pad},
                                    'hits': art.hits(), 'sprites': list(art.SPRITES)}
    for name, (x, y, w, h, dot) in art.VFDS.items():
        # one image serves every display of a size
        vfd_object(ex, f'settings_vfd_{name}', art.X + x, art.Y + y, w, h, dot, f'settings_vfd_{w}')


def fonts(out):
    """Static instances for egui: Archivo Regular, the weights of the settings panel, and Archivo Expanded
    Black."""
    d = os.path.join(out, 'fonts')
    os.makedirs(d, exist_ok=True)
    for fname, wght, wdth in (('Archivo-Regular.ttf', 400, 100), ('Archivo-Medium.ttf', 500, 100),
                              ('Archivo-SemiBold.ttf', 600, 100), ('Archivo-Bold.ttf', 700, 100),
                              ('Archivo-ExpandedBlack.ttf', 900, 125)):
        static_font(wght, wdth).save(os.path.join(d, fname))


def installer(out):
    """The Windows installer's images (task 10), in `<out>/installer/`: `cargo xtask art` makes BMPs and an
    ICO of them. Pixel sizes are in the file names; the SVGs are exactly that size."""
    d = os.path.join(out, 'installer')
    os.makedirs(d, exist_ok=True)
    for name, w, h, body, view in installer_art.layers():
        with open(os.path.join(d, name + '.svg'), 'w', encoding='utf-8', newline='\n') as fh:
            fh.write(svg_doc(w, h, body, view))


def main(out):
    ex = Export(out)
    topbar(ex)
    floor(ex)
    stage(ex)
    tn1_big(ex)
    settings(ex)
    fonts(out)
    installer(out)
    manifest = {'scales': SCALES, 'images': ex.images, 'filmstrips': ex.filmstrips, 'objects': ex.objects}
    with open(os.path.join(out, 'manifest.json'), 'w', encoding='utf-8', newline='\n') as fh:
        json.dump(manifest, fh, indent=2, sort_keys=True, ensure_ascii=False)
        fh.write('\n')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit('usage: export.py <out dir>')
    main(sys.argv[1])
