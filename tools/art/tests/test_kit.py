"""The pedal kit (rule R39): labels never touch, every pedal has its own grain, the TN-1's meter.

Run from the repository root: python -m pytest tools/art/tests
"""
import os
import re
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
import board_pedals  # noqa: E402
import gear2  # noqa: E402
import kit  # noqa: E402
import tn1  # noqa: E402

PEDALS = {
    'tn1': lambda: tn1.face(),
    'clamp': lambda: gear2.clamp_pedal(),
    'ember': lambda: gear2.ember_pedal(),
    'warp': lambda: kit.warp(),
    **{name: getattr(board_pedals, name) for name in ('press', 'howl', 'delve', 'anvil', 'burr', 'tide', 'orbit', 'wake')},
}


@pytest.mark.parametrize('name', sorted(PEDALS))
def test_text_never_overlaps(name):
    face = PEDALS[name]()  # drawing a face already checks its labels
    assert len(face.silk.items) >= (3 if name == 'howl' else 5)   # a wah has no knobs to name
    kit.check_text_gaps(face.silk.items)


def test_text_gap_check_fails_on_close_labels():
    silk = kit.Silk()
    silk.text('DRIVE', 100, 50, 17)
    silk.text('LEVEL', 100, 64, 17)   # caps 11.7 tall: 2.3 apart
    with pytest.raises(ValueError, match='too close'):
        silk.check()
    silk = kit.Silk()
    silk.text('DRIVE', 100, 50, 17)
    silk.text('LEVEL', 100, 68, 17)   # 6.3 apart
    silk.check()


def test_text_gap_check_sees_rotated_glyphs():
    silk = kit.Silk()
    svg, _ = silk.arc('CHROMATIC', tn1.polar, tn1.R_TXT, 20, 9.5, '#fff')
    assert svg.count('rotate(') == len('CHROMATIC')
    silk.text('X', *tn1.polar(tn1.R_TXT, 20), 9.5)   # on the word
    with pytest.raises(ValueError):
        silk.check()


def test_seeds_differ():
    paint = [p for p, _ in kit.SEEDS.values()]
    rub = [r for _, r in kit.SEEDS.values()]
    assert len(set(paint)) == len(paint) and len(set(rub)) == len(rub)
    seeds = dict(re.findall(r'<filter id="kit-(\w+-\w+)"[^>]*>.*?seed="(\d+)"', kit.DEFS))
    for name in PEDALS:
        assert seeds[f'paint-{name}'] != seeds[f'rubber-{name}']
        face = PEDALS[name]()
        # each pedal is painted with its own grain, and no other
        assert f'url(#kit-paint-{name})' in face.svg
        assert set(re.findall(r'url\(#kit-paint-(\w+)\)', face.svg)) == {name}
    assert len(set(seeds.values())) == len(seeds)


def test_tn1_led_order():
    assert [i for i, _, _ in tn1.LEDS] == list(range(-10, 11))
    xs = [x for _, x, _ in tn1.LEDS]
    assert all(a < b for a, b in zip(xs, xs[1:]))
    for (_, xa, ya), (_, xb, yb) in zip(tn1.LEDS, reversed(tn1.LEDS)):
        assert abs((xa - 220) + (xb - 220)) < 0.01 and abs(ya - yb) < 0.01


def test_tn1_lamps_and_zones():
    face = tn1.face(parts='fixed')
    names = [lamp['name'] for lamp in face.lamps]
    assert [n for n in names if n.startswith('led_')] == [f'led_{i}' for i in range(-10, 11)]
    assert {'check', 'flat_arrow', 'sharp_arrow', 'sharp'} <= set(names)
    assert [n for n in names if n.startswith('seg_')] == [f'seg_{s}' for s in 'abcdefg']
    assert all(lamp['body_off'] for lamp in face.lamps)
    assert {h['name'] for h in face.hits} == {'stream_cent', 'mode', 'pitch_down', 'pitch_up', 'pedal',
                                               'jack_output', 'jack_bypass'}
    assert len(tn1.MODES) == 14


def _span(polys):
    xs = [x for poly in polys for x, _ in poly]
    ys = [y for poly in polys for _, y in poly]
    return min(xs), min(ys), max(xs), max(ys)


def test_tn1_has_two_output_jacks():
    """Rule R42: OUTPUT above BYPASS on the output flank, each printed beside its jack, labels apart."""
    face = tn1.face(parts='fixed')
    hits = {h['name']: h['rect'] for h in face.hits}
    out, byp = hits['jack_output'], hits['jack_bypass']
    # both on the output side, out of the box, OUTPUT's zone wholly above BYPASS's
    assert out[0] >= tn1.W and byp[0] >= tn1.W
    assert out[1] + out[3] < byp[1]
    # the plug of each jack is a lamp the plugin shows on the chosen one; the bare jack is in the body
    lamps = {lamp['name']: lamp for lamp in face.lamps}
    assert lamps['plug_output']['cy'] < lamps['plug_bypass']['cy']
    assert lamps['plug_output']['body_off'] and lamps['plug_bypass']['body_off']
    jy = tn1.JACK_Y
    assert jy['output'] < jy['bypass']
    for name, rect in (('output', out), ('bypass', byp)):
        assert rect[1] < jy[name] < rect[1] + rect[3], name
    assert out[2:] == byp[2:] == [100, 110], 'the zones hold the jack and its plug, not the cable'
    # a cable leaves the plug and runs out of the window, inside its sprite; the bare jack has none
    for name in ('output', 'bypass'):
        lamp = lamps[f'plug_{name}']
        assert 'cableShadow' in lamp['draw'](True) and 'cableShadow' not in lamp['draw'](False)
        assert lamp['cy'] + lamp['reach'][1] >= tn1.WINDOW_BOTTOM, name
        assert jy[name] + tn1.PLUG_SCALE * tn1.cable_end(name)[1] > lamp['cy'] + lamp['reach'][1], name
    # on the board the cables are window3's
    assert 'cableShadow' not in tn1.face().svg
    labels = dict(face.silk.items)
    o, b = _span(labels['OUTPUT →']), _span(labels['BYPASS →'])
    assert o[3] < b[1], 'OUTPUT is printed above BYPASS'
    assert o[2] > tn1.W - 40 and b[2] > tn1.W - 40, 'both against the output flank'
    assert o[1] - 8 < jy['output'] < o[3] + 8 and b[1] - 8 < jy['bypass'] < b[3] + 8, 'each beside its jack'
    kit.check_text_gaps(face.silk.items)


def test_fixed_faces_leave_the_moving_parts_out():
    for draw in (gear2.clamp_pedal, gear2.ember_pedal):
        whole, fixed = draw(), draw(parts='fixed')
        assert fixed.knobs and fixed.lamps
        assert 'kit-knobDrop' in whole.svg and 'kit-knobDrop' not in fixed.svg
        assert 'kit-chromeNut' in whole.svg and 'kit-chromeNut' not in fixed.svg
