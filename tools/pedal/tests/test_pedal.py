"""The sheet and the face of a pedal: what is accepted, what is refused and under which rule."""
import copy
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/pedal'))

import face  # noqa: E402
import sheet  # noqa: E402

GOOD = {
    'format': 1, 'id': 'marie.brume', 'version': '1.0.0', 'name': 'BRUME', 'author': {'name': 'Marie'},
    'licence': 'CC-BY-4.0', 'category': 'tremolo', 'place': 'after', 'sweeps': True,
    'about': {'fr': 'Un va-et-vient lent, comme une vague.', 'en': 'A slow swell, like a wave.'},
    'knobs': [{'id': 'rate', 'label': 'RATE', 'name': {'fr': 'Vitesse', 'en': 'Rate'}, 'default': 4},
              {'id': 'depth', 'label': 'DEPTH', 'name': {'fr': 'Profondeur', 'en': 'Depth'}, 'default': 5}],
    'face': {'enclosure': 'stomp', 'paint': '#3d5a4c', 'mark': {'path': 'M10 60 C70 60 60 20 120 20', 'stroke': 5}},
    'sound': {'version': 1, 'trims': [{'id': 'body'}], 'circuit': [
        {'hz': {'knob': 'rate'}, 'db': {'value': 0, 'mod': {'by': 'lfo', 'amount': {'knob': 'depth'}}}},
        {'q': {'knob': 'body'}}]},
}
MISSING = object()


def changed(path, value):
    s = copy.deepcopy(GOOD)
    at = s
    for key in path[:-1]:
        at = at[key]
    if value is MISSING:
        del at[path[-1]]
    else:
        at[path[-1]] = value
    return s


def rules(s, **kw):
    return {p.split()[0] for p in sheet.check_sheet(s, **kw)}


def folder(tmp_path, text):
    d = tmp_path / 'marie.brume'
    d.mkdir()
    (d / 'pedal.json').write_text(text, encoding='utf-8')
    return d


def test_a_good_sheet_passes():
    assert sheet.check_sheet(GOOD, 'marie.brume') == []


@pytest.mark.parametrize('path, value, rule', [
    (('format',), 2, 'F1'), (('format',), True, 'F1'), (('about',), MISSING, 'F1'), (('extra',), 1, 'F1'),
    (('id',), 'brume', 'F2'), (('id',), 'Marie.Brume', 'F2'), (('id',), '../x.brume', 'F2'),
    (('id',), 'marie.brume\n', 'F2'), (('version',), '1.0', 'F3'), (('version',), 1, 'F3'),
    (('author',), 'Marie', 'F1'), (('author', 'name'), '', 'F4'), (('author', 'url'), 'http://x.ca', 'F4'),
    (('author', 'url'), 'javascript:alert(1)', 'F4'),
    (('licence',), 'CC-BY-NC-4.0', 'L1'), (('licence',), [], 'L1'), (('credits',), 'moi', 'L2'),
    (('category',), 'whammy', 'F5'), (('category',), [], 'F5'), (('place',), 'loop', 'F6'), (('sweeps',), 1, 'F7'),
    (('name',), 'Brume', 'T1'), (('name',), 'BRUME DU MATIN', 'T1'), (('about', 'en'), MISSING, 'F1'),
    (('about', 'fr'), 'x' * 91, 'T2'), (('about', 'fr'), 'Une vague\u202e lente et longue.', 'T2'),
    (('knobs',), [], 'B1'), (('knobs',), GOOD['knobs'] * 3, 'B1'), (('knobs', 0, 'id'), 'Rate', 'B2'),
    (('knobs', 1, 'id'), 'rate', 'B2'), (('knobs', 1, 'label'), 'RATE', 'B3'), (('knobs', 0, 'label'), 'rate', 'B3'),
    (('knobs', 0, 'default'), 11, 'B4'), (('knobs', 0, 'default'), True, 'B4'),
    (('knobs', 0, 'default'), float('nan'), 'B4'),
    (('sound', 'circuit'), [], 'B5'), (('sound', 'circuit', 1, 'q', 'knob'), 'ghost', 'B5'),
    (('sound',), [], 'F8'), (('sound', 'version'), '1', 'F8'),
    (('name',), 'KLON', 'M1'), (('name',), 'RAT', 'M1'), (('name',), 'MUFFIN', 'M1'), (('about', 'en'), 'Sounds like a Tube Screamer.', 'M1'),
    (('about', 'fr'), 'Le son des amplis Mésa.', 'M1'), (('knobs', 0, 'label'), 'BOSS', 'M1'),
    (('face', 'enclosure'), 'round', 'A1'), (('face', 'paint'), 'pink', 'A1'), (('face', 'drawing'), 'ember', 'F1'),
    (('face', 'enclosure'), 'compact', 'A2'), (('face', 'mark', 'stroke'), 40, 'A2'),
    (('face', 'mark', 'path'), 'M0 0"/><script>', 'A2'),
])
def test_each_rule_refuses(path, value, rule):
    assert rule in rules(changed(path, value))


def test_a_name_inside_a_word_is_no_mark():
    assert sheet.marks_in('Une vitrine, un bossu et des voxels') == []


@pytest.mark.parametrize('text', ['{"a": 1, "a": 2}', '{"a": NaN}', '[' * 60_000, '{', '\ufeff{}'])
def test_unreadable_files_are_refused(tmp_path, text):
    read, problems = sheet.check_folder(folder(tmp_path, text))
    assert read is None and problems[0].startswith('F1')


def test_nothing_else_comes_with_a_pedal(tmp_path):
    d = folder(tmp_path, json.dumps(GOOD))
    assert sheet.check_folder(d)[1] == []
    (d / 'run.exe').write_bytes(b'MZ')
    assert [p.split()[0] for p in sheet.check_folder(d)[1]] == ['F9']


def test_the_folder_has_the_name_of_the_pedal():
    assert rules(GOOD, folder_name='marie.autre') == {'F2'}


@pytest.mark.parametrize('path', sorted((ROOT / 'pedals').iterdir()), ids=lambda p: p.name)
def test_the_pedals_of_the_repository(path):
    read, problems = sheet.check_folder(path)
    assert problems == []
    assert face.svg(read).startswith('<svg')


# ---------------------------------------------------------------- the face

@pytest.mark.parametrize('enclosure', sheet.ENCLOSURES)
@pytest.mark.parametrize('n', [1, 2, 3, 4])
def test_long_words_fit(n, enclosure):
    s = changed(('face',), {'enclosure': enclosure, 'paint': 'sage'})
    s['name'] = 'WWWWWWWWWW'
    s['knobs'] = [dict(GOOD['knobs'][0], id=f'k{i}', label=f'FEEDBAC{i}') for i in range(n)]
    face.draw(s)


def test_a_label_too_small_to_read_is_refused():
    s = changed(('face',), {'enclosure': 'compact', 'paint': 'sage'})
    s['knobs'] = [dict(GOOD['knobs'][0], id=f'k{i}', label=f'WWWWWWWW{i}') for i in range(4)]
    with pytest.raises(face.FaceError, match='A3'):
        face.draw(s)


@pytest.mark.parametrize('enclosure', sheet.ENCLOSURES)
def test_every_category_has_a_word_on_the_face(enclosure):
    for category in sheet.CATEGORIES:
        s = changed(('face',), {'enclosure': enclosure, 'paint': 'coal'})
        s['category'] = category
        face.draw(s)


def test_a_paint_where_no_print_can_be_read_is_refused():
    def best(g):
        return max(face.contrast(face.kit.INK, g), face.contrast(face.kit.CREAM_INK, g))
    greys = [f'#{v:02x}{v:02x}{v:02x}' for v in range(256)]
    with pytest.raises(face.FaceError, match='A1'):
        face.draw(changed(('face', 'paint'), min(greys, key=best)))


def test_a_drawing_stays_in_its_box():
    with pytest.raises(face.FaceError, match='A2'):
        face.draw(changed(('face', 'mark', 'path'), 'M0 0 L900 0'))


def test_each_pedal_has_its_own_grain_always_the_same():
    assert face.svg(GOOD) == face.svg(GOOD)
    assert face.svg(GOOD) != face.svg(changed(('id',), 'marie.brise'))


def test_only_the_pedals_of_boreal_carry_its_name():
    def words(pedal_id):
        s = changed(('face',), {'enclosure': 'compact', 'paint': 'sage'})
        s['id'] = pedal_id
        return [text for text, _ in face.draw(s).silk.items]
    assert 'MARIE' in words('marie.brume') and 'BORÉAL' not in words('marie.brume')
    assert 'BORÉAL' in words('ember')
