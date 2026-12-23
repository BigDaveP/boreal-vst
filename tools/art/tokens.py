"""Design tokens (design/project/tokens.json) resolved into SVG source."""
import json
import os
import re

TOKENS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'design', 'project', 'tokens.json')
_cache = None


def table():
    """name -> value for colours (the "stage" value) and the plain families."""
    global _cache
    if _cache is None:
        t = json.load(open(TOKENS, encoding='utf-8'))
        _cache = {c['name']: c['value']['stage'] for c in t['color']['tokens']}
        for fam in ('spacing', 'radius', 'size', 'shadow'):
            _cache.update({x['name']: x['value'] for x in t[fam]['tokens']})
    return _cache


def value(name, _seen=()):
    t = table()
    if name not in t:
        raise KeyError(f'unknown design token --{name}')
    if name in _seen:
        raise ValueError(f'token reference loop at --{name}')
    v = t[name]
    if v.startswith('{') and v.endswith('}'):
        return value(v[1:-1], _seen + (name,))
    return v


def resolve(svg):
    """Replaces every var(--name) by the token's stage value."""
    return re.sub(r'var\(--([A-Za-z0-9_-]+)\)', lambda m: value(m.group(1)), svg)
