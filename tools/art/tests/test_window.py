"""The plugin's window as exported: where its objects are, what scales with them, labels inside their box.

Run from the repository root: python -m pytest tools/art/tests
"""
import json
import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
import export  # noqa: E402
import gear  # noqa: E402
import gear2  # noqa: E402
import tn1  # noqa: E402
import window3  # noqa: E402
from textpath import text_width  # noqa: E402

W, H = 1200, 870


@pytest.fixture(scope='module')
def manifest(tmp_path_factory):
    out = tmp_path_factory.mktemp('window')
    export.main(str(out))
    return json.loads((out / 'manifest.json').read_text(encoding='utf-8'))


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


def test_amp_is_centred(manifest):
    assert window3.AMP_SCALE == 1.2
    x, y, w, h = rect(manifest, 'forge_a')
    assert (y, h) == (474, 216) and 2 * x + w == W and w == 658
    cx, cy, cw, ch = rect(manifest, 'cab_a')
    assert (cx, cw) == (x, w)
    assert y + h < cy and cy + ch == H, 'the cab stands under the head and leaves by the bottom of the window'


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
    assert len(strips) == 6
    # an image of the 2x strip fits in deflate's 32 KB window with the one before, which is nearly the same:
    # above that, the file is six times larger
    assert all(2 * w * 2 * h * 4 <= 32768 for w, h in (s['cell'] for s in strips.values()))
    # whole pixels, so that a filmstrip or a lamp is as sharp in every place
    for name in ('tn1', 'clamp', 'ember', 'forge_a'):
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
    for name in ('tn1', 'clamp', 'ember'):
        assert rect(manifest, name)[2] + 2 * 42 == images[f'{name}_shadow']['w'], name


def test_small_tn1_keeps_its_lamps(manifest):
    names = [lamp['name'] for lamp in manifest['objects']['tn1']['lamps']]
    whole = [lamp['name'] for lamp in tn1.face(parts='fixed').lamps]
    assert names == [n for n in whole if not n.startswith('plug_')]
    assert len(names) == 21 + 7 + 4
    assert {h['name'] for h in manifest['objects']['tn1']['hits']} == {'pedal', 'jack_output', 'jack_bypass'}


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
