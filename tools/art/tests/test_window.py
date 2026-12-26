"""The plugin's window as exported: where its objects are, what scales with them, labels inside their box.

Run from the repository root: python -m pytest tools/art/tests
"""
import json
import os
import re
import sys
from pathlib import Path

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
import cabinet  # noqa: E402
import export  # noqa: E402
import gear  # noqa: E402
import gear2  # noqa: E402
import kit  # noqa: E402
import tn1  # noqa: E402
import window3  # noqa: E402
from textpath import text_width  # noqa: E402

W, H = 1200, 870


@pytest.fixture(scope='module')
def exported(tmp_path_factory):
    """The folder export.py wrote."""
    out = tmp_path_factory.mktemp('window')
    export.main(str(out))
    return out


@pytest.fixture(scope='module')
def manifest(exported):
    return json.loads((exported / 'manifest.json').read_text(encoding='utf-8'))


def rect(manifest, name):
    """An object's image in the window: x, y, w, h."""
    o = manifest['objects'][name]
    image = manifest['images'][o['image']]
    return o['x'], o['y'], image['w'], image['h']


def test_zones(manifest):
    assert rect(manifest, 'topbar') == (0, 0, W, 56)
    assert rect(manifest, 'floor') == (0, 56, W, 374)
    assert rect(manifest, 'stage') == (0, 430, W, 440)
    assert 'rack' not in manifest['objects'] and 'rack' not in manifest['images']


def test_pedals(manifest):
    assert window3.PEDAL_SCALE == 1.5
    for name, x in (('tn1', 86), ('clamp', 305), ('ember', 524)):
        assert rect(manifest, name) == (x, 112, 150, 265), name


def test_amp_beside_its_cabinet(manifest):
    assert window3.AMP_SCALE == 1.2
    x, y, w, h = rect(manifest, 'forge_a')
    assert (w, h) == (658, 216)
    cx, cy, cw, ch = rect(manifest, 'cab_a')
    assert cx + cw < x and x + w < W, 'side by side'
    assert cy >= 430 and abs((cy + ch) - (y + h)) <= 2 and cy + ch < H, 'both whole, on the ground'


def rust_numbers(path, name):
    """The numbers of the constant `name` of a Rust file."""
    source = (Path(__file__).parents[3] / 'crates' / path).read_text(encoding='utf-8')
    value = re.search(rf'const {name}: [^=]*= (.*?);', source, re.S).group(1)
    return [float(v) for v in re.findall(r'\d+\.\d+', value)]


def test_the_sound_knows_the_speakers():
    """The microphone is heard where it is seen: same front, same speakers, in cm."""
    mic = 'boreal-dsp/src/cab/mic.rs'
    front = rust_numbers(mic, 'FRONT_CM')
    centres = rust_numbers(mic, 'SPEAKERS_CM')
    drawn = [v for c in cabinet.speakers() for v in c]
    for i, (cm, px) in enumerate(zip(centres, drawn, strict=True)):
        size = (cabinet.W, cabinet.H)[i % 2]
        assert abs(cm / front[i % 2] - px / size) < 0.003
    cone, = rust_numbers(mic, 'CONE_CM')
    assert cone / front[0] * cabinet.W < cabinet.SPEAKER


def test_the_stand_holds_the_microphone():
    assert rust_numbers('boreal-gui/src/views/cab.rs', 'CLIP') == list(cabinet.CLIP)
    assert rust_numbers('boreal-gui/src/views/cab.rs', 'TAIL') == list(cabinet.TAIL)


def test_controls_scale_with_their_object(manifest):
    objects, strips, images = manifest['objects'], manifest['filmstrips'], manifest['images']
    def strips_of(name):
        return {k['label']: k['filmstrip'] for k in objects[name]['knobs']}
    # one filmstrip for each size
    assert strips_of('clamp') == {'THRESH': 'knob_skirt_black_r17_05', 'DECAY': 'knob_skirt_black_r17_05'}
    assert strips_of('ember') == {'DRIVE': 'knob_skirt_cream_r17_05', 'LEVEL': 'knob_skirt_cream_r17_05',
                                  'TONE': 'knob_skirt_cream_r12_27'}
    forge = strips_of('forge_a')
    assert forge.pop('RES') == 'knob_chrome_r10_8'
    assert set(forge.values()) == {'knob_chrome_r15'} and len(forge) == 6
    assert strips_of('topbar') == {'VOLUME': 'knob_chrome_r14'}
    assert strips_of('rime') == {'RATE': 'knob_skirt_cream_r17_05', 'DEPTH': 'knob_skirt_cream_r17_05',
                                 'MIX': 'knob_skirt_cream_r12_95'}
    assert strips_of('whorl') == {'RATE': 'knob_skirt_cream_r24_55', 'DEPTH': 'knob_skirt_cream_r12_95',
                                  'FEEDBACK': 'knob_skirt_cream_r12_95'}
    assert set(strips_of('wake').values()) == {'knob_skirt_black_r11_59'}
    rampart = strips_of('rampart_a')
    assert set(rampart.values()) == {'knob_black_r15'} and len(rampart) == 9, 'PRE and POST have a name for each channel'
    regent = strips_of('regent_a')
    assert set(regent.values()) == {'knob_cream_r13_8'} and len(regent) == 8, 'MASTER and LEAD MASTER are two knobs'
    sovereign = strips_of('sovereign_a')
    assert set(sovereign.values()) == {'knob_black_r15'} and len(sovereign) == 6
    assert len(strips) == 11
    # an image of the 2x strip fits in deflate's 32 KB window with the one before, which is nearly the same:
    # above that, the file is six times larger; only WHORL's big knob is worth it
    large = {name for name, s in strips.items() if 2 * s['cell'][0] * 2 * s['cell'][1] * 4 > 32768}
    assert large == {'knob_skirt_cream_r24_55'}
    # whole pixels, so that a filmstrip or a lamp is as sharp in every place
    for name in ('tn1', 'clamp', 'ember', 'rime', 'whorl', 'wake', 'forge_a', 'rampart_a', 'regent_a', 'sovereign_a'):
        o = objects[name]
        for part in o.get('knobs', []) + o.get('lamps', []) + o.get('toggles', []):
            assert part['cx'] == int(part['cx']) and part['cy'] == int(part['cy']), (name, part)
        for slider in o.get('sliders', []):
            assert slider['cx'] == int(slider['cx']), slider
    # the moving parts of the amp, 1.2 times the design system's
    assert images['jewel_r7_8_on']['w'] >= 1.2 * 60
    assert images['toggle_up']['h'] >= 1.2 * 2 * 11.4
    assert images['slider_cap']['w'] >= 1.2 * 10
    sliders = objects['forge_a']['sliders']
    assert all(s['bottom'] - s['top'] == pytest.approx(1.2 * 44.8, abs=.05) for s in sliders)
    pitch = [b['cx'] - a['cx'] for a, b in zip(sliders, sliders[1:])]
    assert all(images['slider_cap']['w'] <= p for p in pitch), 'neighbouring caps stay apart'
    # shadows grow with their pedal: 1.5 times 28 px around it
    for name in ('tn1', 'clamp', 'ember', 'rime', 'whorl', 'wake'):
        assert rect(manifest, name)[2] + 2 * 42 == images[f'{name}_shadow']['w'], name


def test_small_tn1_keeps_its_lamps(manifest):
    names = [lamp['name'] for lamp in manifest['objects']['tn1']['lamps']]
    whole = [lamp['name'] for lamp in tn1.face(parts='fixed').lamps]
    assert names == [n for n in whole if not n.startswith('plug_')]
    assert len(names) == 21 + 7 + 4
    zones = {h['name']: h['rect'] for h in manifest['objects']['tn1']['hits']}
    assert set(zones) == {'pedal', 'jack_output', 'jack_bypass'}
    assert zones['pedal'] == [0, 0, 150, 265], 'a click anywhere on the body opens the TN-1'
    assert all(zones[jack][0] >= 150 for jack in ('jack_output', 'jack_bypass')), 'the jacks stay free'


# ---------- each control where the drawing puts it ----------

def parts(manifest, name):
    """The controls of an object: (kind, name) -> centre x, y, width, height, from the object's corner. An image
    or a filmstrip cell is a little larger than the part drawn in its middle."""
    o, images, strips = manifest['objects'][name], manifest['images'], manifest['filmstrips']
    found = {}
    for k in o.get('knobs', []):
        found['knob', k['label']] = (k['cx'], k['cy'], *strips[k['filmstrip']]['cell'])
    for kind, image in (('lamp', 'on'), ('toggle', 'up')):
        for p in o.get(f'{kind}s', []):
            found[kind, p['name']] = (p['cx'], p['cy'], images[p[image]]['w'], images[p[image]]['h'])
    for s in o.get('sliders', []):
        # its slot, from the cap's highest place to its lowest
        found['slider', s['label']] = (s['cx'], (s['top'] + s['bottom']) / 2, 0, s['bottom'] - s['top'])
    for h in o['hits']:
        x, y, w, h_ = h['rect']
        found['zone', h['name']] = (x + w / 2, y + h_ / 2, w, h_)
    return found


def check_parts(manifest, name, drawn):
    """`drawn`: (kind, name) -> centre x, y, width, height in the object, how far the centre may be, and how much
    larger the part may be."""
    found = parts(manifest, name)
    assert set(found) == set(drawn), name
    for part, (x, y, w, h, tolerance, room) in drawn.items():
        cx, cy, pw, ph = found[part]
        assert max(abs(cx - x), abs(cy - y)) <= tolerance + .005, f'{name} {part} at {cx, cy}, drawn at {x, y}'
        assert -.5 <= pw - w <= room and -.5 <= ph - h <= room, f'{name} {part}: {pw, ph}, drawn {w, h}'


@pytest.mark.parametrize('name, face, scale', [
    ('tn1', tn1.face, 150 / 440), ('clamp', gear2.clamp_pedal, 150 / 440), ('ember', gear2.ember_pedal, 150 / 440),
    ('tn1_big', tn1.face, 1)])
def test_pedal_controls_are_where_they_are_drawn(manifest, name, face, scale):
    face = face(parts='fixed')
    drawn = {}
    for k in face.knobs:
        size = 2 * kit.knob_reach(k['r'])
        drawn['knob', k['label']] = (k['cx'], k['cy'], size, size)
    for lamp in face.lamps:
        across, down = lamp['reach'] if isinstance(lamp['reach'], tuple) else (lamp['reach'], lamp['reach'])
        drawn['lamp', lamp['name']] = (lamp['cx'], lamp['cy'], 2 * across, 2 * down)
    for hit in face.hits:
        x, y, w, h = hit['rect']
        drawn['zone', hit['name']] = (x + w / 2, y + h / 2, w, h)
    if name == 'tn1':  # the small one: no buttons, the plugs belong to the cables, the whole body opens it
        drawn = {part: at for part, at in drawn.items()
                 if part[0] == 'lamp' and not part[1].startswith('plug_') or part[1].startswith('jack_')}
        drawn['zone', 'pedal'] = (220, 389, 440, 778)
    # an image: whole pixels around its centre
    check_parts(manifest, name, {part: (*(v * scale for v in at), .5, .5 if part[0] == 'zone' else 4)
                                 for part, at in drawn.items()})


def forge_as_drawn(monkeypatch):
    """The controls of FORGE as gear2.amp_forge draws them, whole, in its own units."""
    drawn = {}

    def note(fn, part, size):
        real = getattr(gear2, fn)

        def noted(x, y, *args, **kw):
            drawn[part(*args, **kw)] = (x, y, *size(*args))
            return real(x, y, *args, **kw)
        monkeypatch.setattr(gear2, fn, noted)
    # sizes: with the glow (three standard deviations of its blur) or the shadow
    note('knob', lambda *a, **kw: ('knob', kw['label']), lambda r, *a: (2 * (r + 5.8),) * 2)
    note('jewel', lambda *a, **kw: ('lamp', 'jewel'), lambda r, *a: (2 * (2.2 * r + 15),) * 2)
    note('chan_lamp', lambda i, *a, **kw: ('lamp', f'chan_{i + 1}'), lambda *a: (2 * (5 + 15),) * 2)
    note('minitoggle', lambda *a, **kw: ('toggle', kw['label'].lower()), lambda *a: (11, 2 * 11.4))
    note('tube_glow', lambda *a, **kw: ('glow', ''), lambda w, h, *a: (w, h))
    svg, _ = gear2.amp_forge(0, 0, *window3.HEAD, 'A', res_eq=True)
    monkeypatch.undo()
    for i, (x, y, w, h) in enumerate(pads(svg)):  # a channel's zone: its button and 2 around it
        drawn['zone', f'chan_{i + 1}'] = (x + w / 2, y + h / 2, w + 4, h + 4)
    for label, (x, y, w, h) in zip(export.GEQ_LABELS, slots(svg)):
        drawn['slider', label] = (x + w / 2, y + h / 2, 0, h)
    x, y, w, h = drawn['toggle', 'eq']
    drawn['zone', 'eq'] = (x, y, 16, 26)  # both places of the lever, and about 2 around it
    x, y, w, h = gear2.FORGE_BADGE
    drawn['zone', 'name'] = (x + w / 2, y + h / 2, w, h)
    return drawn


def rects(svg, w, h):
    return [tuple(float(v) for v in r)
            for r in re.findall(rf'<rect x="([\d.]+)" y="([\d.]+)" width="({w})" height="({h})"', svg)]


def pads(svg):
    """The buttons of FORGE's channels, as drawn."""
    return rects(svg, 14, 12)


def slots(svg):
    """The slots of FORGE's sliders, as drawn."""
    return rects(svg, r'2\.4', r'[\d.]+')


def in_forge(manifest, x, y):
    """The point (x, y) of FORGE's drawing, from the corner of its object."""
    o = manifest['objects']['forge_a']
    return window3.HEAD_AT[0] + 1.2 * x - o['x'], window3.HEAD_AT[1] + 1.2 * y - o['y']


def test_forge_controls_are_where_they_are_drawn(manifest, monkeypatch):
    drawn = forge_as_drawn(monkeypatch)
    assert len(drawn) == 7 + 4 + 1 + 1 + 5 + 5  # knobs, lamps, toggle, glow, sliders, zones
    x, y, w, h = drawn.pop(('glow', ''))
    room = {'knob': 2, 'lamp': 8, 'toggle': 20}
    want = {part: (*in_forge(manifest, *at[:2]), 1.2 * at[2], 1.2 * at[3], 1, room.get(part[0], .5))
            for part, at in drawn.items()}
    # the glow behind the plate: an image as wide as the head, from its top
    o = manifest['objects']['forge_a']
    glow = manifest['images']['forge_glow']
    want['lamp', 'tube_glow'] = (glow['w'] / 2, glow['h'] / 2, glow['w'], glow['h'], 0, 0)
    assert glow['w'] == manifest['images'][o['image']]['w'] and glow['h'] >= 1.2 * (y + h)
    check_parts(manifest, 'forge_a', want)


def test_rampart_takes_the_place_of_forge(manifest):
    assert rect(manifest, 'rampart_a') == rect(manifest, 'forge_a')
    o, forge = manifest['objects']['rampart_a'], manifest['objects']['forge_a']
    assert o['input'] == forge['input'], 'the cable does not move'
    assert len({k['cy'] for k in o['knobs']}) == 1, 'one row'
    assert {lamp['name'] for lamp in o['lamps']} == {'jewel', 'rhythm', 'lead'}
    assert {t['name'] for t in o['toggles']} == {'channel', 'crunch', 'bright'}
    for amp in (o, forge):
        assert [h['name'] for h in amp['hits']].count('name') == 1


def test_regent_takes_the_place_of_forge(manifest):
    assert rect(manifest, 'regent_a') == rect(manifest, 'forge_a')
    o, forge = manifest['objects']['regent_a'], manifest['objects']['forge_a']
    assert o['input'] == forge['input'], 'the cable does not move'
    assert len({k['cy'] for k in o['knobs']}) == 1, 'one row'
    assert {lamp['name'] for lamp in o['lamps']} == {'jewel', 'lead', 'bright', 'shift', 'deep'}
    assert {t['name'] for t in o['toggles']} == {'mode', 'eq'}
    assert [s['label'] for s in o['sliders']] == [s['label'] for s in forge['sliders']]
    centres = {k['label']: (k['cx'], k['cy']) for k in o['knobs']}
    pulls = {lamp['name']: (lamp['cx'], lamp['cy']) for lamp in o['lamps']}
    for name, knob in (('bright', 'VOLUME'), ('shift', 'TREBLE'), ('deep', 'MASTER')):
        assert pulls[name] == centres[knob], 'the shaft is behind its knob'
    assert {'bright', 'shift', 'deep', 'name'} <= {h['name'] for h in o['hits']}


def test_sovereign_takes_the_place_of_forge(manifest):
    assert rect(manifest, 'sovereign_a') == rect(manifest, 'forge_a')
    o, forge = manifest['objects']['sovereign_a'], manifest['objects']['forge_a']
    assert o['input'] == forge['input'], 'the cable does not move'
    assert len({k['cy'] for k in o['knobs']}) == 1, 'one row'
    assert [k['label'] for k in o['knobs']] == ['PRESENCE', 'BASS', 'MIDDLE', 'TREBLE', 'MASTER', 'GAIN']
    assert {lamp['name'] for lamp in o['lamps']} == {'jewel'}
    zones = {h['name']: h['rect'] for h in o['hits']}
    assert set(zones) == {'name', 'jack_1', 'jack_2'}
    (x1, y1, w1, h1), (x2, y2, w2, _) = zones['jack_1'], zones['jack_2']
    assert (x1 + w1 / 2, y1 + h1 / 2) == pytest.approx(o['input'], abs=.6), 'centred on the input'
    assert y1 == y2 and x2 + w2 <= x1, 'two inputs, apart'


def test_forge_rows_have_even_steps(manifest):
    o = manifest['objects']['forge_a']
    rows = {'lamps': [p['cx'] for p in o['lamps'] if p['name'].startswith('chan_')],
            'channel zones': [h['rect'][0] for h in o['hits'] if h['name'].startswith('chan_')],
            'knobs': [k['cx'] for k in o['knobs'] if k['label'] != 'RES'],
            'sliders': [s['cx'] for s in o['sliders']]}
    steps = {name: {round(b - a, 2) for a, b in zip(row, row[1:])} for name, row in rows.items()}
    assert steps == {'lamps': {26}, 'channel zones': {26}, 'knobs': {47}, 'sliders': {16}}


def test_forge_engraving_follows_its_controls(exported, manifest, tmp_path, monkeypatch):
    """What the body has engraved for a control (tick ring, label, button, slot) is around that control."""
    rings, labels = [], {}
    ticks, silk = gear.ticks, gear.silk
    monkeypatch.setattr(gear, 'ticks', lambda cx, cy, *a, **kw: rings.append((cx, cy)) or ticks(cx, cy, *a, **kw))
    for module in (gear, gear2):
        monkeypatch.setattr(module, 'silk', lambda x, y, text, *a, **kw:
                            (labels.setdefault(text, x), silk(x, y, text, *a, **kw))[1])   # FORGE is drawn first
    export.stage(export.Export(str(tmp_path)))
    monkeypatch.undo()
    found = parts(manifest, 'forge_a')
    svg = (exported / 'forge_a.svg').read_text(encoding='utf-8')

    def near(got, want):
        return got == pytest.approx(want, abs=.05)
    knobs = {name: at for (kind, name), at in found.items() if kind == 'knob'}
    assert [near(in_forge(manifest, *ring), at[:2]) for ring, at in zip(rings, knobs.values())] == [True] * 7
    for label, at in knobs.items():
        assert near(in_forge(manifest, labels[label], 0)[0], at[0]), label
    assert len(pads(svg)) == 3 and len(slots(svg)) == 5
    for i, (x, y, w, h) in enumerate(pads(svg)):
        zone, lamp = found['zone', f'chan_{i + 1}'], found['lamp', f'chan_{i + 1}']
        assert near(in_forge(manifest, x + w / 2, y + h / 2), zone[:2]) and near(zone[0], lamp[0]), i
        assert near(in_forge(manifest, labels['I' * (i + 1)], 0)[0], zone[0]), i
    for label, (x, y, w, h) in zip(export.GEQ_LABELS, slots(svg)):
        assert near(in_forge(manifest, x + w / 2, y + h / 2), found['slider', label][:2]), label
    assert in_forge(manifest, labels['EQ'], 0)[0] == pytest.approx(found['toggle', 'eq'][0], abs=.5)


def test_live_tuner(manifest):
    o = manifest['objects']['live_tuner']
    x, y, w, h = o['vfd']['rect']
    assert (o['x'] + x, o['y'] + y, w, h) == (552, 11, 208, 34) and o['vfd']['dot'] == 2.2
    assert o['hits'] == [{'name': 'open', 'rect': [x, y, w, h]}]
    assert o['overlays'], 'the glare over the dots'
    strip = o['strip']
    assert set(strip) == {'x', 'y', 'step', 'w', 'h', 'count'} and strip['count'] == 15
    # right of three characters, inside the dark window, centred on its height
    assert strip['x'] >= o['vfd']['origin'][0] + 3 * o['vfd']['cell_w'] - .01
    assert strip['x'] + 14 * strip['step'] + strip['w'] <= x + w - 8
    assert strip['w'] < strip['step']
    assert strip['y'] + strip['h'] / 2 == y + h / 2


def test_fork(manifest):
    zones = {z['name']: z['rect'] for z in manifest['objects']['topbar']['hits']}
    x, y, w, h = zones['fork']
    assert (w, h) == (28, 28) and x + w / 2 == 776
    o = manifest['objects']['live_tuner']
    assert o['x'] + o['hits'][0]['rect'][0] + o['hits'][0]['rect'][2] <= x, 'clear of the display'


def test_labels_stay_in_their_box(monkeypatch):
    for face in (tn1.face(), gear2.clamp_pedal(), gear2.ember_pedal()):
        for label, polys in face.silk.items:
            for px, py in (p for poly in polys for p in poly):
                assert 4 <= px <= face.w - 4 and 4 <= py <= face.h - 4, label
    # the head: every label is on the control panel or the plate
    labels = []

    def silk(x, y, text, size=8, color='', weight=700, stretch=112, anchor='middle', spacing=0.08, extra=''):
        assert anchor == 'middle'
        half = (text_width(text, size, weight, stretch) + spacing * size * len(text)) / 2
        labels.append((text, x - half, y - size, x + half, y))
        return ''
    monkeypatch.setattr(gear, 'silk', silk)
    monkeypatch.setattr(gear2, 'silk', silk)
    gear2.amp_forge(0, 0, 548, 180, 'A', res_eq=True)
    assert {'GAIN', 'RES', 'EQ', 'POWER', 'III', 'A'} <= {label[0] for label in labels}
    for text, x0, y0, x1, y1 in labels:
        assert 12 <= x0 and x1 <= 548 - 12 and 12 <= y0 and y1 <= 180 - 10, text


def test_mockup_keeps_its_own_geometry():
    """window(), the design system's mockup, does not follow the plugin's window."""
    assert window3.pedal_rects(56)['tn1'] == (60, 102, 100, 177)
    assert window3.amp_rects(W, 338)['amp_a'] == (32, 368, 548, 180)
    assert window3.icon_fork(860, 28) in window3.topbar(W)
