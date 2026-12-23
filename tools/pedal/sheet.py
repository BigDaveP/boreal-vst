"""The sheet of a pedal, `pedal.json`: reads it and says what breaks the standard.

The rules are those of `docs/standard/pedales.md`; each message starts with the rule's number. The
content of `sound` is described in `docs/standard/blocs.md` and checked by the engine: here, only its
links to the knobs are followed.
"""
import json
import re
import unicodedata
from pathlib import Path

FORMAT = 1
MAX_SHEET = 64 * 1024      # bytes, as in the engine

# The pedals of Boréal have a plain name; those of the community, `author.pedal`.
BOREAL_ID = re.compile(r'[a-z][a-z0-9]{1,15}')
COMMUNITY_ID = re.compile(r'[a-z0-9][a-z0-9-]{0,38}\.[a-z][a-z0-9-]{1,15}')
KNOB_ID = re.compile(r'[a-z][a-z0-9_]{1,15}')
VERSION = re.compile(r'(0|[1-9]\d{0,3})(\.(0|[1-9]\d{0,3})){2}')
NAME = re.compile(r'[A-Z0-9][A-Z0-9 \-]{0,8}[A-Z0-9]')
LABEL = re.compile(r'[A-Z0-9−+][A-Z0-9 −+\-]{0,8}')
COLOUR = re.compile(r'#[0-9a-f]{6}')
URL = re.compile(r'https://[^\s<>"]{4,200}')

# Licences that let the pedal ship with Boréal, which is GPL-3.0-or-later.
LICENCES = ('CC0-1.0', 'CC-BY-4.0', 'GPL-3.0-or-later')

# Each category, and where its pedals usually go.
CATEGORIES = {
    'compressor': 'before', 'equalizer': 'before', 'boost': 'before', 'overdrive': 'before',
    'distortion': 'before', 'fuzz': 'before', 'wah': 'before', 'filter': 'before', 'octaver': 'before',
    'pitch': 'before', 'harmonizer': 'before', 'gate': 'before',
    'chorus': 'after', 'phaser': 'after', 'flanger': 'after', 'tremolo': 'after', 'vibrato': 'after',
    'delay': 'after', 'reverb': 'after',
}
ENCLOSURES = ('compact', 'stomp')
PAINTS = ('cream', 'steel', 'red', 'ember', 'sage', 'char', 'mustard', 'plum', 'coal', 'sea', 'indigo', 'rose')

# Makers and products that no text of a pedal may name. A list never holds them all: whoever listens to
# the pedal also looks for a likeness.
MARKS = ('boss', 'ibanez', 'tube screamer', 'electro-harmonix', 'electro harmonix', 'ehx', 'big muff', 'mxr',
         'dunlop', 'cry baby', 'crybaby', 'digitech', 'whammy', 'strymon', 'eventide', 'klon', 'proco', 'pro co',
         'fulltone', 'jhs', 'walrus audio', 'earthquaker', 'keeley', 'wampler', 'tc electronic', 'polytune',
         'line 6', 'helix', 'neural dsp', 'quad cortex', 'positive grid', 'bias fx', 'marshall', 'mesa boogie',
         'mesa', 'fender', 'gibson', 'vox', 'blackstar', 'orange amps', 'peavey', 'soldano', 'friedman', 'diezel',
         'engl', 'bogner', 'hiwatt', 'ampeg', 'roland', 'korg', 'behringer', 'maxon', 'revv', 'fortin', 'darkglass',
         'metal zone', 'blues driver', 'dark terror', 'uni-vibe', 'univibe', 'small clone', 'phase 90', 'rat pedal')
NAME_MARKS = ('rat', 'centaur', 'boreal')
INSIDE_NAMES = ('muff', 'scream', 'whamm', 'klon')          # even inside another word, as in a pun

FILES = {'pedal.json', 'README.md', 'LICENSE', 'LICENCE'}


class Problems(list):
    def add(self, rule, message):
        self.append(f'{rule}  {message}')


def _plain(text):
    text = unicodedata.normalize('NFKD', text).encode('ascii', 'ignore').decode()
    return re.sub(r'\s+', ' ', text.lower())


def marks_in(text, words=MARKS):
    """The names of makers and products that `text` holds, as whole words."""
    plain = _plain(text)
    return [w for w in words if re.search(rf'(?<![a-z0-9]){re.escape(w)}(?![a-z0-9])', plain)]


def _pairs(pairs):
    seen = {}
    for key, value in pairs:
        if key in seen:
            raise ValueError(f'`{key}` appears twice')
        seen[key] = value
    return seen


def _constant(name):
    raise ValueError(f'`{name}` is not a number')


def parse(text):
    return json.loads(text, object_pairs_hook=_pairs, parse_constant=_constant)


def _keys(p, where, value, needed, optional=()):
    """Whether `value` is an object with those keys and no other."""
    if not isinstance(value, dict):
        p.add('F1', f'{where} must be an object')
        return False
    for key in needed:
        if key not in value:
            p.add('F1', f'{where}: `{key}` is missing')
    for key in value:
        if key not in needed and key not in optional:
            p.add('F1', f'{where}: `{key}` is not part of the format')
    return all(key in value for key in needed)


def _text(p, rule, where, value, most, least=1):
    if not isinstance(value, str) or not least <= len(value.strip()) <= most or value != value.strip():
        p.add(rule, f'{where} must be a text of {least} to {most} characters, with no space around it')
        return False
    if any(unicodedata.category(c) in ('Cc', 'Cf', 'Co', 'Cs') for c in value):
        p.add(rule, f'{where} holds an invisible character')
        return False
    return True


def _both(p, rule, where, value, most, least=1):
    if not _keys(p, where, value, ('fr', 'en')):
        return False
    return all([_text(p, rule, f'{where}.{lang}', value[lang], most, least) for lang in ('fr', 'en')])


def _match(p, rule, where, value, pattern, hint):
    if isinstance(value, str) and pattern.fullmatch(value):
        return True
    p.add(rule, f'{where} {hint} (read: {value!r})')
    return False


def _number(value, low, high):
    return isinstance(value, (int, float)) and not isinstance(value, bool) and low <= value <= high


def _links(value, found):
    """The knobs that `sound` names, wherever they are."""
    stack = [value]
    while stack:
        v = stack.pop()
        if isinstance(v, dict):
            if 'knob' in v:
                found.append(v['knob'])
            stack.extend(v.values())
        elif isinstance(v, list):
            stack.extend(v)
    return found


def check_sheet(sheet, folder_name=None, boreal=False):
    """What breaks the standard in a sheet already read. `boreal`: a pedal of Boréal itself."""
    p = Problems()
    if not _keys(p, 'the sheet', sheet,
                 ('format', 'id', 'version', 'name', 'author', 'licence', 'category', 'place', 'sweeps',
                  'about', 'knobs', 'face', 'sound'), ('credits',)):
        return p
    if sheet['format'] != FORMAT or isinstance(sheet['format'], bool):
        p.add('F1', f'`format` must be {FORMAT}')

    # Identity.
    if boreal:
        _match(p, 'F2', '`id`', sheet['id'], BOREAL_ID, 'must be one word in small letters')
    else:
        _match(p, 'F2', '`id`', sheet['id'], COMMUNITY_ID, 'must be `author.pedal`, in small letters without accents')
    if folder_name is not None and sheet['id'] != folder_name:
        p.add('F2', f'the folder is called `{folder_name}` and the pedal `{sheet["id"]}`: they must be the same')
    _match(p, 'F3', '`version`', sheet['version'], VERSION, 'must be three numbers, such as 1.0.0')
    if _keys(p, '`author`', sheet['author'], ('name',), ('url',)):
        _text(p, 'F4', '`author.name`', sheet['author']['name'], 60)
        if 'url' in sheet['author']:
            _match(p, 'F4', '`author.url`', sheet['author']['url'], URL, 'must start with https://')
    if sheet['licence'] not in LICENCES:
        p.add('L1', f'`licence` must be one of {", ".join(LICENCES)} (read: {sheet["licence"]!r})')
    credits = sheet.get('credits', [])
    if not isinstance(credits, list) or len(credits) > 20:
        p.add('L2', '`credits` must be a list of 20 texts at most')
    else:
        for i, c in enumerate(credits):
            _text(p, 'L2', f'`credits[{i}]`', c, 200)

    # Kind and place.
    if not isinstance(sheet['category'], str) or sheet['category'] not in CATEGORIES:
        p.add('F5', f'`category` must be one of {", ".join(CATEGORIES)} (read: {sheet["category"]!r})')
    if sheet['place'] not in ('before', 'after'):
        p.add('F6', '`place` must be `before` or `after`')
    if not isinstance(sheet['sweeps'], bool):
        p.add('F7', '`sweeps` must be true or false')

    # Words.
    texts = []
    if _match(p, 'T1', '`name`', sheet['name'], NAME, 'must be 2 to 10 capital letters or digits, without accents'):
        texts.append(('`name`', sheet['name']))
        inside = [m for m in INSIDE_NAMES if m in _plain(sheet['name'])]
        for mark in marks_in(sheet['name'], NAME_MARKS) + inside:
            p.add('M1', f'`name`: "{mark}" belongs to someone else')
    if _both(p, 'T2', '`about`', sheet['about'], 90, 10):
        texts += [(f'`about.{k}`', v) for k, v in sheet['about'].items()]

    # Knobs.
    knobs, ids = sheet['knobs'], []
    if not isinstance(knobs, list) or not 1 <= len(knobs) <= 4:
        p.add('B1', '`knobs` must be a list of 1 to 4 knobs')
        knobs = []
    labels = []
    for i, k in enumerate(knobs):
        at = f'`knobs[{i}]`'
        if not _keys(p, at, k, ('id', 'label', 'name', 'default')):
            continue
        if _match(p, 'B2', f'{at}.id', k['id'], KNOB_ID, 'must be a word in small letters'):
            ids.append(k['id'])
        if _match(p, 'B3', f'{at}.label', k['label'], LABEL, 'must be 1 to 9 capital letters or digits'):
            labels.append(k['label'])
            texts.append((f'{at}.label', k['label']))
        if _both(p, 'B3', f'{at}.name', k['name'], 30, 2):
            texts += [(f'{at}.name.{lang}', v) for lang, v in k['name'].items()]
        if not _number(k['default'], 0, 10):
            p.add('B4', f'{at}.default must be a number from 0 to 10')
    for what, values, rule in (('id', ids, 'B2'), ('label', labels, 'B3')):
        for v in sorted({v for v in values if values.count(v) > 1}):
            p.add(rule, f'two knobs have the {what} `{v}`')

    # Face.
    face = sheet['face']
    if boreal and isinstance(face, dict) and 'drawing' in face:
        # One of Boréal's own, drawn by hand with the kit (tools/art).
        if face != {'drawing': sheet['id']}:
            p.add('A1', f'`face.drawing` must be "{sheet["id"]}", and alone')
    elif _keys(p, '`face`', face, ('enclosure', 'paint'), ('mark',)):
        if face['enclosure'] not in ENCLOSURES:
            p.add('A1', f'`face.enclosure` must be one of {", ".join(ENCLOSURES)}')
        paint = face['paint']
        if paint not in PAINTS and not (isinstance(paint, str) and COLOUR.fullmatch(paint)):
            p.add('A1', f'`face.paint` must be a colour such as #2b938c, or one of {", ".join(PAINTS)}')
        if 'mark' in face:
            for problem in check_mark(face['mark'], face['enclosure']):
                p.add('A2', problem)

    for where, text in texts:
        for mark in marks_in(text):
            p.add('M1', f'{where}: "{mark}" belongs to someone else')

    # Sound: the content is the engine's; the links to the knobs are ours.
    sound = sheet['sound']
    if not isinstance(sound, dict) or isinstance(sound.get('version'), bool) or not isinstance(sound.get('version'), int):
        p.add('F8', '`sound` must be an object with a whole `version`')
    else:
        trims = sound.get('trims', [])
        inside = [t.get('id') for t in trims if isinstance(t, dict)] if isinstance(trims, list) else []
        links = _links(sound, [])
        for link in links:
            if not isinstance(link, str) or link not in ids + inside:
                p.add('B5', f'`sound` is linked to a knob that does not exist: {link!r}')
        for unused in [k for k in ids if k not in links]:
            p.add('B5', f'the knob `{unused}` moves nothing in `sound`')
    return p


# The drawing between the knobs and the name: one line, in a box of 360 x 80.
MARK_W, MARK_H = 360, 80
_PATH = re.compile(r'[MLHVCQAZ0-9 .,\-]{4,4000}')


def check_mark(mark, enclosure):
    if enclosure != 'stomp':
        return ['`face.mark` only goes on a `stomp` enclosure: a compact has no room for it']
    if not isinstance(mark, dict) or set(mark) != {'path', 'stroke'}:
        return ['`face.mark` must have a `path` and a `stroke`, and nothing else']
    out = []
    if not _number(mark['stroke'], 2, 10):
        out.append('`face.mark.stroke` must be a number from 2 to 10')
    path = mark['path']
    if not isinstance(path, str) or not _PATH.fullmatch(path) or not path.startswith('M'):
        out.append('`face.mark.path` must be an SVG path of 4000 characters at most, with only M L H V C Q A Z')
    return out


def check_folder(folder, boreal=None):
    """Reads `folder/pedal.json`: (sheet or None, problems)."""
    folder, p = Path(folder), Problems()
    if boreal is None:
        boreal = '.' not in folder.resolve().name
    if not folder.is_dir():
        p.add('F1', f'{folder} is not a folder')
        return None, p
    for f in sorted(folder.rglob('*')):
        rel = f.relative_to(folder).as_posix()
        if f.is_symlink():
            p.add('F9', f'{rel} is a link')
        elif f.is_dir() or rel not in FILES:
            p.add('F9', f'{rel} has no place in a pedal; allowed: {", ".join(sorted(FILES))}')
        elif f.stat().st_size > MAX_SHEET:
            p.add('F9', f'{rel} weighs more than {MAX_SHEET // 1024} KB')
    path = folder / 'pedal.json'
    if path.is_symlink() or not path.is_file():
        p.add('F1', 'pedal.json is missing')
        return None, p
    if path.stat().st_size > MAX_SHEET:
        return None, p
    try:
        sheet = parse(path.read_bytes().decode('utf-8'))
    except (ValueError, RecursionError) as e:
        p.add('F1', f'pedal.json cannot be read: {e}')
        return None, p
    p.extend(check_sheet(sheet, folder.resolve().name, boreal))
    return sheet, p
