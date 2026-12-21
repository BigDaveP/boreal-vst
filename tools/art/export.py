"""Exports the plugin's image layers: python3 tools/art/export.py <out dir>.

Writes, in <out dir>:
  *.svg           one file per image or filmstrip (no <text>, no var(): text is
                  outlined and the design tokens are resolved); `cargo xtask art`
                  rasterises them with resvg at 1x and 2x
  manifest.json   where everything goes (format: tools/art/README.md)
  fonts/*.ttf     the static Archivo instances egui loads

The output is deterministic: no timestamps, sorted JSON keys, fixed number format.

The layers are cut from the mockup (tools/art/window3.py) at the same positions.
Moving parts (knob caps, lamps, toggles, slider caps) are captured while an
object is drawn: the functions that draw them are swapped for versions that
draw only the fixed part (ticks, label, slider track) and record the moving
part for the manifest. Each moving part is exported once, as a filmstrip or as
a pair of images.

The pedals of the board (TN-1, CLAMP, EMBER) are kit faces (kit.Face): drawn
with parts='fixed', they list their knobs, lamps and click zones themselves.
"""
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gear
import gear2
import kit
import installer_art
import settings_art
import tn1
import window3
from gear2 import DEFS
from textpath import static_font
from tokens import resolve

gear.OUTLINE = True
# The real drawings, kept for the lamp and toggle images while Capture has swapped them.
_LED, _JEWEL, _TOGGLE, _TUBE_GLOW = gear2.led, gear2.jewel, gear2.toggle, gear2.tube_glow

FRAMES = 128
SCALES = [1, 2]
WIN_W, WIN_H = 1200, 870
FLOOR, STAGE, RACK = (56, 338), (338, 672), (672, 870)
GEQ_LABELS = ['80', '240', '750', '2.2K', '6.6K']


def svg_doc(w, h, body, view=None, defs=True):
    x, y, vw, vh = view or (0, 0, w, h)
    return resolve(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {vw} {vh}">'
                   f'{DEFS if defs else ""}{body}</svg>\n')


def num(v):
    """A coordinate for the manifest: an int when whole, else rounded to 0.01."""
    v = round(v, 2)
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

    def centred(self, name, w, h, body):
        """An image of w x h whose centre is the origin of `body` (lamps, toggles, caps). Made once."""
        if name not in self.images:
            assert w % 2 == 0 and h % 2 == 0, name  # whole-pixel centre at both scales
            self.image(name, w, h, f'<g transform="translate({w // 2} {h // 2})">{body}</g>')
        return name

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

    def on_off(self, base, cell, draw):
        """`<base>_on` and `<base>_off`, from draw(on) centred on the origin."""
        for state in (True, False):
            self.centred(f'{base}_{"on" if state else "off"}', cell, cell, draw(state))
        return f'{base}_on', f'{base}_off'

    def lamp_images(self, r):
        """led_on / led_off (default radius) in a cell that holds the glow."""
        base = 'led' if r == 3.2 else f'led_r{r:g}'.replace('.', '_')
        return self.on_off(base, 2 * math.ceil(r * 3.2 + 16), lambda on: _LED(0, 0, on, r))

    def jewel_images(self, r):
        # glow: a disc of 2.2 r blurred by 5 px
        return self.on_off(f'jewel_r{r:g}'.replace('.', '_'), 2 * math.ceil(r * 2.2 + 16),
                           lambda on: _JEWEL(0, 0, r, on))

    def chan_lamp_images(self, i):
        # lit: the channel's own colour with its glow (r 5 blurred by 5 px, in a 44 px cell)
        on = self.centred(f'chan_lamp_{i + 1}_on', 44, 44, gear2.chan_lamp(0, 0, i, True))
        # unlit: the same dark lens (#2a2420) for the three channels, so one image serves them all
        off = self.centred('chan_lamp_off', 44, 44, gear2.chan_lamp(0, 0, 0, False))
        return on, off

    def toggle_images(self):
        # the lever reaches 11.4 px from the pivot, plus the small drop shadow
        return (self.centred('toggle_up', 24, 38, _TOGGLE(0, 0, True)),
                self.centred('toggle_down', 24, 38, _TOGGLE(0, 0, False)))


class Capture:
    """Replaces the drawing functions of gear2 (and window3, which imported them) for the duration of one
    object. Coordinates are recorded relative to `origin`, the object's top-left corner in the window."""

    NAMES = ('knob', 'led', 'footswitch', 'jewel', 'chan_buttons', 'eq_sliders', 'minitoggle', 'tube_glow')

    def __init__(self, ex, origin=(0, 0)):
        self.ex, self.ox, self.oy = ex, origin[0], origin[1]
        self.knobs, self.lamps, self.hits, self.toggles, self.sliders, self.glows = [], [], [], [], [], []
        self.saved = []

    def rel(self, x, y):
        return num(x - self.ox), num(y - self.oy)

    def manifest(self, image, x, y, **extra):
        obj = {'image': image, 'x': x, 'y': y}
        for key in ('knobs', 'lamps', 'hits', 'toggles', 'sliders'):
            if getattr(self, key):
                obj[key] = getattr(self, key)
        obj.update(extra)
        return obj

    def __enter__(self):
        orig = {name: getattr(gear2, name) for name in self.NAMES}
        ex = self.ex

        def knob(cx, cy, r, v, style='black', **kw):
            cx, cy = round(cx), round(cy)  # whole pixels: one filmstrip serves every knob of that size
            strip = ex.knob_filmstrip(style, r)
            rx, ry = self.rel(cx, cy)
            self.knobs.append({'label': kw.get('label'), 'filmstrip': strip, 'cx': rx, 'cy': ry})
            return orig['knob'](cx, cy, r, v, style, parts='fixed', **kw)

        def led(cx, cy, on=True, r=3.2):
            on_name, off_name = ex.lamp_images(r)
            rx, ry = self.rel(round(cx), round(cy))
            self.lamps.append({'name': 'led', 'on': on_name, 'off': off_name, 'cx': rx, 'cy': ry})
            return ''

        def footswitch(cx, cy, r=12):
            reach = math.ceil(r * 1.32) + 1  # the hex nut
            x, y = self.rel(round(cx) - reach, round(cy) - reach)
            self.hits.append({'name': 'footswitch', 'rect': [x, y, 2 * reach, 2 * reach]})
            return orig['footswitch'](cx, cy, r)

        def jewel(cx, cy, r=5, on=True):
            on_name, off_name = ex.jewel_images(r)
            rx, ry = self.rel(round(cx), round(cy))
            self.lamps.append({'name': 'jewel', 'on': on_name, 'off': off_name, 'cx': rx, 'cy': ry})
            return ''

        def chan_buttons(x, y, active=2, ink='var(--ink-100)'):
            for i, label in enumerate(['I', 'II', 'III']):
                bx = x + i * 22
                on_name, off_name = ex.chan_lamp_images(i)
                rx, ry = self.rel(round(bx), round(y - 16))
                self.lamps.append({'name': f'chan_{i + 1}', 'on': on_name, 'off': off_name, 'cx': rx, 'cy': ry})
                hx, hy = self.rel(round(bx - 9), round(y - 8))  # the button and 2 px around it
                self.hits.append({'name': f'chan_{i + 1}', 'label': label, 'rect': [hx, hy, 18, 16]})
            return orig['chan_buttons'](x, y, active, ink, parts='fixed')

        def eq_sliders(x, y, vals, h=40, ink='var(--ink-100)'):
            assert len(vals) == len(GEQ_LABELS)
            cap = ex.centred('slider_cap', 14, 10, gear2.slider_cap(0, 0))
            for i, label in enumerate(GEQ_LABELS):
                cx, top = self.rel(x + i * 13, y)
                self.sliders.append({'label': label, 'cap': cap, 'cx': cx, 'top': top, 'bottom': num(top + h)})
            return orig['eq_sliders'](x, y, vals, h, ink, parts='fixed')

        def minitoggle(cx, cy, up=True, label=None):
            assert label, 'a captured toggle needs its label'
            up_name, down_name = ex.toggle_images()
            rx, ry = self.rel(round(cx), round(cy))
            name = label.lower()
            self.toggles.append({'name': name, 'label': label, 'up': up_name, 'down': down_name, 'cx': rx, 'cy': ry})
            # gear.toggle(): body r 5.5, lever tip 9 px above (up) or below (down) with a r 2.4 ball, so it
            # spans 11 px across and +-11.4 px up and down over both states; the zone adds 2 px of margin
            self.hits.append({'name': name, 'rect': [rx - 8, ry - 13, 16, 26]})
            return ''

        def tube_glow(x, y, w, h, on=True):
            self.glows.append((x, y, w, h))
            return ''

        for name, fn in (('knob', knob), ('led', led), ('footswitch', footswitch), ('jewel', jewel),
                         ('chan_buttons', chan_buttons), ('eq_sliders', eq_sliders), ('minitoggle', minitoggle),
                         ('tube_glow', tube_glow)):
            for mod in (gear2, window3):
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


def silhouette(x, y, w, h, rx, fill='#000'):
    """A box with its drop shadow: the shadow of an object drawn in another layer."""
    return f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"/></g>'


def shadow_image(ex, name, w, h, rx):
    """The drop shadow of a w x h box as its own layer, padded so the blur fits. Returns the manifest entry."""
    pad = 28
    ex.image(name, w + 2 * pad, h + 2 * pad, silhouette(0, 0, w, h, rx),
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
            {'name': 'cog', 'rect': [window3.COG[0] - 14, window3.COG[1] - 14, 28, 28]}]
    ex.objects['topbar'] = {'image': 'topbar', 'x': 0, 'y': 0, 'knobs': cap.knobs, 'hits': hits, 'vfd': vfd,
                            'overlays': [{'image': 'vfd_glare', 'x': x + 3, 'y': y + 3}]}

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

def kit_object(ex, name, face, x, y, w, h, rx, only=None):
    """A kit face as an object: its body `<name>_body` (w x h at (x, y) in the window), drop shadow, knobs
    (kit filmstrips), lamps and click zones (`only`: the names of the lamps and zones to keep)."""
    k = w / face.w
    assert abs(face.h * k - h) < 1, name
    ex.image(f'{name}_body', w, h, f'<g transform="scale({k:.6f})">{face.svg}</g>')
    obj = {'image': f'{name}_body', 'x': x, 'y': y, 'shadow': shadow_image(ex, f'{name}_shadow', w, h, rx)}
    kit_controls(ex, name, face, k, obj, only)
    ex.objects[name] = obj


def kit_controls(ex, name, face, k, obj, only=None):
    """The manifest entries of a face drawn at scale k: knobs, lamps (sprites named after the object) and
    hits, relative to the face's top left corner. `only`: the names of the lamps and zones to keep."""
    def kept(entries):
        return [e for e in entries if only is None or e['name'] in only]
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
    y0, y1 = FLOOR
    ex.region('floor', 0, y0, WIN_W, y1 - y0, window3.rails(WIN_W, y0, y1))
    ex.objects['floor'] = {'image': 'floor', 'x': 0, 'y': y0}

    rects = window3.pedal_rects(y0)
    # The board shows the TN-1 at rest: unlit (the plugin lights its CHECK LED while the tuner is open).
    faces = {'tn1': tn1.face(parts='fixed'), 'clamp': gear2.clamp_pedal(parts='fixed'),
             'ember': gear2.ember_pedal(parts='fixed')}
    radii = {'tn1': 4, 'clamp': 4, 'ember': 5}  # the faces' corners (16 and 24 units) at 100 px wide
    # on the board, the TN-1 only lights its CHECK LED; its plugs are the cables layer's
    only = {'tn1': {'check', 'pedal', 'jack_output', 'jack_bypass'}}
    for name, face in faces.items():
        kit_object(ex, name, face, *rects[name], radii[name], only.get(name))

    # The cables: one layer over the scene, as the mockup draws its last cable. Where they pass behind a pedal
    # (and under its shadow) they are masked by the pedal's silhouette; the plugs stay in front. Two versions
    # (rule R42): the TN-1's cable in its OUTPUT jack (`floor_cables`) or in its BYPASS jack
    # (`floor_cables_bypass`); the other cables are the same.
    x, y, w, h = 0, y0, 640, 480
    shapes = ''.join(silhouette(*rects[k], rx) for k, rx in radii.items())
    mask = (f'<mask id="behindPedals" maskUnits="userSpaceOnUse" x="{x}" y="{y}" width="{w}" height="{h}">'
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#fff"/>{shapes}</mask>')
    for name, bypass in (('floor_cables', False), ('floor_cables_bypass', True)):
        behind, front = window3.cables_step3(WIN_W, bypass)
        ex.region(name, x, y, w, h, f'{mask}<g mask="url(#behindPedals)">{behind}</g>{front}')
        ex.objects[name] = {'image': name, 'x': x, 'y': y}


# ---------- stage ----------

def stage(ex):
    y0, y1 = STAGE
    rects = window3.amp_rects(WIN_W, y0)
    ax, ay, aw, ah = rects['amp_a']
    cx, cy, cw, ch = rects['cab_a']
    # The stage is still: the shadows of the head and cab fall on it, and the head's handle stands above the head.
    body = (f'<rect x="0" y="{y0}" width="{WIN_W}" height="{y1 - y0}" style="fill:var(--bg-000)"/>'
            + silhouette(cx, cy, cw, ch, 7, '#151413') + silhouette(ax, ay, aw, ah, 7, '#161514')
            + gear2.handle(ax + aw / 2, ay))
    ex.region('stage', 0, y0, WIN_W, y1 - y0, body)
    ex.objects['stage'] = {'image': 'stage', 'x': 0, 'y': y0}

    # The cab, with the head's shadow on its top edge and the stage's fade at the bottom (the rack hides the rest).
    cab = (body_without_drop(gear2.cab(cx, cy, cw, ch, 'forge', (0.35, 0.45))) + silhouette(ax, ay, aw, ah, 7)
           + f'<defs>{window3.FADE_DOWN}</defs><rect x="{cx}" y="{y1 - 30}" width="{cw}" height="30" fill="url(#fadeDown)"/>')
    ex.region('cab_a', cx, cy, cw, ch, cab)
    ex.objects['cab_a'] = {'image': 'cab_a', 'x': cx, 'y': cy}

    with Capture(ex, origin=(ax, ay)) as cap:
        amp, jack = gear2.amp_forge(ax, ay, aw, ah, 'A', res_eq=True)
    assert jack == window3.amp_input(ax, ay, aw, ah)
    ex.region('forge_a', ax, ay, aw, ah, body_without_drop(amp))
    # The tube glow shines through the plate, behind the badge, the tag and the panel: masked by them.
    assert len(cap.glows) == 1
    gh = 112
    mask = (f'<mask id="glowMask" maskUnits="userSpaceOnUse" x="{ax}" y="{ay}" width="{aw}" height="{gh}">'
            f'<rect x="{ax}" y="{ay}" width="{aw}" height="{gh}" fill="#fff"/>{gear2.forge_glow_mask(ax, ay, aw, ah, "A")}</mask>')
    ex.region('forge_glow', ax, ay, aw, gh, f'{mask}<g mask="url(#glowMask)">{_TUBE_GLOW(*cap.glows[0], True)}</g>')
    cap.lamps.append({'name': 'tube_glow', 'on': 'forge_glow', 'off': None, 'cx': aw // 2, 'cy': gh // 2})
    ex.objects['forge_a'] = cap.manifest('forge_a', ax, ay)


def rack(ex):
    y0, y1 = RACK
    ex.region('rack', 0, y0, WIN_W, y1 - y0, window3.rack_frame(WIN_W, y0, y1))
    ex.objects['rack'] = {'image': 'rack', 'x': 0, 'y': y0}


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
        frame, glare = f'settings_vfd_{w}', f'settings_vfd_{w}_glare'  # one image serves every display of a size
        if frame not in ex.images:
            # 1 px around the window, for its edge
            ex.image(frame, w + 2, h + 2, gear2.vfd(1, 1, w, h, '', dot, parts='frame'))
            ex.region(glare, 4, 4, w - 6, math.ceil((h - 6) * 0.4), gear2.vfd(1, 1, w, h, '', dot, parts='glare'))
        ex.objects[f'settings_vfd_{name}'] = {
            'image': frame, 'x': art.X + x - 1, 'y': art.Y + y - 1, 'vfd': vfd_entry(1, 1, w, h, dot),
            'overlays': [{'image': glare, 'x': 4, 'y': 4}]}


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
    rack(ex)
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
