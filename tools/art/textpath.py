"""Text to SVG path outlines in Archivo (OFL), for the plugin export.

The plugin renders its images with resvg, which has no access to the web font
the design-system previews rely on, so every label is converted to outlines.
Instances of the variable font are made with fontTools' instancer and cached
per (weight, width, italic).
"""
import html
import os
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FONTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'fonts')
FILES = {False: 'Archivo[wdth,wght].ttf', True: 'Archivo-Italic[wdth,wght].ttf'}
_instances = {}


def _num(v):
    s = f'{v:.2f}'.rstrip('0').rstrip('.')
    return '0' if s in ('-0', '') else s


def _clamp(v, lo, hi):
    return max(lo, min(hi, v))


def static_font(weight, width, italic=False):
    """A static TTFont of Archivo at (wght, wdth); cached. The timestamp is not
    touched so saving it twice gives the same bytes."""
    key = (int(round(weight)), int(round(width)), bool(italic))
    if key not in _instances:
        var = TTFont(os.path.join(FONTS, FILES[key[2]]), recalcTimestamp=False)
        axes = {a.axisTag: a for a in var['fvar'].axes}
        loc = {'wght': _clamp(key[0], axes['wght'].minValue, axes['wght'].maxValue),
               'wdth': _clamp(key[1], axes['wdth'].minValue, axes['wdth'].maxValue)}
        _instances[key] = instancer.instantiateVariableFont(var, loc, inplace=False)
    return _instances[key]


def text_width(text, size, weight, width, italic=False, spacing=0.0):
    """Advance of the run, in user units. `spacing` is a CSS letter-spacing in
    em, added after every glyph (the last one too, as a browser does)."""
    font = static_font(weight, width, italic)
    gs, cmap, upm = font.getGlyphSet(), font.getBestCmap(), font['head'].unitsPerEm
    adv = 0.0
    for ch in text:
        adv += gs[_glyph(cmap, ch)].width * size / upm + spacing * size
    return adv


def _glyph(cmap, ch):
    g = cmap.get(ord(ch))
    if g is None:
        raise ValueError(f'Archivo has no glyph for {ch!r}')
    return g


def text_path(text, x, y, size, weight, width, italic=False, anchor='middle', spacing=0.0, style=''):
    """A `<path>` with the outlines of `text`, baseline at y, like `<text x y>`."""
    text = html.unescape(text)
    font = static_font(weight, width, italic)
    gs, cmap, upm = font.getGlyphSet(), font.getBestCmap(), font['head'].unitsPerEm
    sc = size / upm
    total = text_width(text, size, weight, width, italic, spacing)
    x0 = {'start': x, 'middle': x - total / 2, 'end': x - total}[anchor]
    pen = SVGPathPen(gs, ntos=_num)
    cx = x0
    for ch in text:
        g = gs[_glyph(cmap, ch)]
        g.draw(TransformPen(pen, (sc, 0, 0, -sc, cx, y)))
        cx += g.width * sc + spacing * size
    st = f' style="{style}"' if style else ''
    return f'<path d="{pen.getCommands()}"{st}/>'
