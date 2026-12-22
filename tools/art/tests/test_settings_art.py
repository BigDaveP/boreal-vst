"""The "Atelier" settings panel (rule R43): no text in its images, its own ids, sprite sizes and zones.

Run from the repository root: python -m pytest tools/art/tests
"""
import os
import re
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
import export  # noqa: E402
import gear2  # noqa: E402
import settings_art  # noqa: E402

PREFIX = 'atelier-'


@pytest.fixture(scope='module')
def exported(tmp_path_factory):
    out = tmp_path_factory.mktemp('settings')
    ex = export.Export(str(out))
    export.settings(ex)
    return ex, out


def test_panel_has_no_text(exported):
    """The labels are painted by the interface, in its language; every id is the panel's own (an id of the kit
    would win or lose against the panel's, and draw it white)."""
    ex, out = exported
    assert 'settings_panel' in ex.images
    for name in ex.images:
        assert '<text' not in (out / f'{name}.svg').read_text(encoding='utf-8'), name
    ids = re.findall(r'\bid="([^"]+)"', settings_art.DEFS)
    assert ids and len(set(ids)) == len(ids)
    assert all(i.startswith(PREFIX) for i in ids), ids
    assert not set(ids) & set(re.findall(r'\bid="([^"]+)"', gear2.DEFS))
    bodies = [settings_art.panel(), settings_art.shadow(), *(body for _, _, body in settings_art.SPRITES.values())]
    refs = {r for body in bodies for r in re.findall(r'url\(#([^)]+)\)', body)}
    assert refs and refs <= set(ids), refs - set(ids)


def test_sprites_sizes(exported):
    ex, _ = exported
    size = {name: (i['w'], i['h']) for name, i in ex.images.items()}
    w, h = size['settings_panel']
    assert w == 520 and 470 <= h <= 540
    panel = ex.objects['settings_panel']
    assert 0 <= panel['x'] and panel['x'] + w <= export.WIN_W
    assert export.window3.FLOOR[0] <= panel['y'] and panel['y'] + h <= export.WIN_H

    # whole-pixel centres at both scales; a pair is the same size, so nothing moves when it switches
    assert set(panel['sprites']) == set(settings_art.SPRITES)
    assert all(v % 2 == 0 for name in panel['sprites'] for v in size[name])
    assert size['latch_up'] == size['latch_down']
    assert size['step_left'] == size['step_right'] == (settings_art.STEP + 2 * settings_art.PAD,) * 2


def test_zones_are_apart_and_on_the_panel(exported):
    ex, _ = exported
    panel = ex.objects['settings_panel']
    w, h = ex.images['settings_panel']['w'], ex.images['settings_panel']['h']
    rects = {z['name']: z['rect'] for z in panel['hits']}
    assert {'measure', 'cancel', 'ladder', 'input_left', 'input_right', 'input_sum', 'a4_down', 'a4_up', 'vu_down',
            'vu_up', 'scale_75', 'scale_100', 'scale_125', 'scale_150', 'lang_fr', 'lang_en'} == set(rects)
    for name, (x, y, zw, zh) in rects.items():
        assert 0 <= x and 0 <= y and x + zw <= w and y + zh <= h, name
    names = sorted(rects)
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            (ax, ay, aw, ah), (bx, by, bw, bh) = rects[a], rects[b]
            assert ax + aw <= bx or bx + bw <= ax or ay + ah <= by or by + bh <= ay, (a, b)
    # the three displays are the top bar's, dots included
    for name in ('settings_vfd_cal', 'settings_vfd_a4', 'settings_vfd_vu'):
        o = ex.objects[name]
        assert o['vfd']['color'] == export.resolve('var(--aurora-400)') and o['overlays'], name
