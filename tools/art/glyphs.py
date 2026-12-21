"""Text to SVG path outlines (so logos don't depend on a web font)."""
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
import os
FD = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'fonts')
_cache = {}
def font(name):
    if name not in _cache: _cache[name] = TTFont(os.path.join(FD, name + '.ttf'))
    return _cache[name]
def text_path(name, s, x, y, size, tracking=0.0):
    """Returns (path d, advance width). Baseline at y."""
    f = font(name); gs = f.getGlyphSet(); cmap = f.getBestCmap(); upm = f['head'].unitsPerEm
    sc = size / upm; pen = SVGPathPen(gs); cx = 0
    kern = {}
    for ch in s:
        g = cmap.get(ord(ch))
        if g is None: continue
        tp = TransformPen(pen, (sc, 0, 0, -sc, x + cx * sc, y))
        gs[g].draw(tp)
        cx += gs[g].width + tracking * upm
    return pen.getCommands(), cx * sc
def glyph_box(name, s, size):
    from fontTools.pens.boundsPen import BoundsPen
    f = font(name); gs = f.getGlyphSet(); cmap = f.getBestCmap(); upm = f['head'].unitsPerEm
    return f['hhea'].ascent * size / upm
