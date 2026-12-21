"""Boréal logo, round 5. A: the script alone (clean), two treatments. B: cloisonné enamel badges,
clean filled fields separated by brass wires, two layouts. The icon is a small B."""
import sys, os, math, random; sys.path.insert(0, os.path.dirname(__file__))
from glyphs import text_path
from spruce import spruce_glyph
from logo4 import swash, arc_text
def f(v): return f'{v:.2f}'

DEFS5 = '''
<linearGradient id="l5Brass" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6e2a6"/><stop offset=".3" stop-color="#c49a45"/><stop offset=".55" stop-color="#f1d48c"/><stop offset=".8" stop-color="#a27a30"/><stop offset="1" stop-color="#e3c47a"/></linearGradient>
<linearGradient id="l5BrassV" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f6e2a6"/><stop offset=".5" stop-color="#c9a24f"/><stop offset="1" stop-color="#8f6a28"/></linearGradient>
<linearGradient id="l5Sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#05080d"/><stop offset=".65" stop-color="#0f1b29"/><stop offset="1" stop-color="#16283a"/></linearGradient>
<linearGradient id="l5Aur" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#1f8f6e"/><stop offset=".5" stop-color="#5ff2c6"/><stop offset="1" stop-color="#1f8f6e"/></linearGradient>
<linearGradient id="l5Aur2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5ff2c6" stop-opacity=".95"/><stop offset="1" stop-color="#1f8f6e" stop-opacity=".55"/></linearGradient>
<linearGradient id="l5Gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".22"/><stop offset=".5" stop-color="#fff" stop-opacity="0"/></linearGradient>
<linearGradient id="l5Enamel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#11151b"/><stop offset="1" stop-color="#07090c"/></linearGradient>
<linearGradient id="l5Chrome" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fbfcfd"/><stop offset=".45" stop-color="#c3c9cf"/><stop offset=".52" stop-color="#5d646c"/><stop offset=".6" stop-color="#a3abb3"/><stop offset="1" stop-color="#eef1f4"/></linearGradient>
<filter id="l5Drop" x="-10%" y="-20%" width="120%" height="150%"><feDropShadow dx="0" dy="2.5" stdDeviation="2.2" flood-color="#000" flood-opacity=".7"/></filter>
'''
WIRE = 'url(#l5BrassV)'

def script(x, y, size, font='Mr_Dafoe', word='Boréal'):
    d, w = text_path(font, word, x, y, size)
    return d, w

def logo_a1(x, y, size, finish='chrome'):
    """A1: the script alone, chrome or cream, with its swash. The é keeps its own accent."""
    d, w = script(x, y, size)
    sw = swash(x + size*0.05, x + w + size*0.25, y + size*0.2, size)
    fill, edge, hi = (('url(#l5Chrome)', '#2b2f34', '#fff') if finish == 'chrome' else ('var(--gear-cream)', '#6b5f48', '#fff8e6'))
    def layer(dy, paint, extra=''):
        return f'<g transform="translate(0 {f(dy)})" {extra}><path d="{d}" style="fill:{paint}"/><path d="{sw}" style="fill:{paint}"/></g>'
    return (layer(size*0.035, '#000', 'opacity=".55" filter="url(#l5Drop)"') + layer(size*0.018, edge) + layer(0, fill)
            + f'<path d="{d}" fill="none" stroke="{hi}" stroke-opacity=".5" stroke-width="{f(size*0.006)}"/>')

def logo_a2(cx, cy, w, h, size):
    """A2: the script on an enamel nameplate: a stadium of black enamel in a chrome bezel, cream
    script, a thin brass inner line, the ember jewel where the swash ends."""
    x, y = cx - w/2, cy - h/2; r = h/2
    g = [f'<rect x="{f(x)}" y="{f(y+3)}" width="{w}" height="{h}" rx="{r}" fill="#000" opacity=".6" filter="url(#l5Drop)"/>',
         f'<rect x="{f(x)}" y="{f(y)}" width="{w}" height="{h}" rx="{r}" fill="url(#l5Chrome)"/>',
         f'<rect x="{f(x+4)}" y="{f(y+4)}" width="{w-8}" height="{h-8}" rx="{r-4}" fill="url(#l5Enamel)"/>',
         f'<rect x="{f(x+9)}" y="{f(y+9)}" width="{w-18}" height="{h-18}" rx="{r-9}" fill="none" stroke="url(#l5BrassV)" stroke-width="1.2"/>']
    d, tw = script(0, 0, size)
    tx = cx - tw/2 - size*0.08; ty = cy + size*0.22
    d, _ = script(tx, ty, size)
    sw = swash(tx + size*0.05, tx + tw + size*0.08, ty + size*0.18, size*0.9)
    g.append(f'<g transform="translate(0 {f(size*0.02)})"><path d="{d}" fill="#000" opacity=".6"/><path d="{sw}" fill="#000" opacity=".6"/></g>')
    g.append(f'<path d="{d}" style="fill:var(--gear-cream)"/><path d="{sw}" style="fill:var(--gear-cream)"/>')
    jx, jy = tx + tw + size*0.3, ty + size*0.18 - size*0.9*0.06*2.6 + size*0.01
    g.append(f'<circle cx="{f(jx)}" cy="{f(jy)}" r="{f(size*0.075)}" fill="url(#l5Chrome)"/><circle cx="{f(jx)}" cy="{f(jy)}" r="{f(size*0.055)}" style="fill:var(--ember-500)"/>'
             f'<circle cx="{f(jx - size*0.018)}" cy="{f(jy - size*0.02)}" r="{f(size*0.018)}" fill="#ffd9b0"/>')
    g.append(f'<rect x="{f(x+4)}" y="{f(y+4)}" width="{w-8}" height="{f((h-8)*0.5)}" rx="{r-4}" fill="url(#l5Gloss)"/>')
    return ''.join(g)

def tree(cx, base, h, tiers=6, wr=0.56, fill='url(#l5BrassV)', edge='#5c461a', sw=0.9):
    return f'<g style="fill:{fill}" stroke="{edge}" stroke-width="{sw}" stroke-linejoin="round">' + ''.join(f'<path d="{p}"/>' for p in spruce_glyph(cx, base, h, tiers, wr)) + '</g>'

def scene(cx, cy, ir, uid, detail=True, ridge_on=True, tree_h=1.05):
    """The enamel picture inside a badge: night sky, an aurora ribbon, a far ridge of spruces,
    the brass spruce in front. Every field is flat enamel edged by a brass wire."""
    cid = f'l5c{uid}'
    s = [f'<clipPath id="{cid}"><circle cx="{cx}" cy="{cy}" r="{f(ir)}"/></clipPath><g clip-path="url(#{cid})">',
         f'<rect x="{f(cx-ir)}" y="{f(cy-ir)}" width="{f(2*ir)}" height="{f(2*ir)}" fill="url(#l5Sky)"/>']
    # aurora ribbon: a wavy band with a brass wire on its edges
    if detail:
        y0 = cy - ir*0.42
        top = f'M{f(cx-ir)} {f(y0+ir*0.18)} C{f(cx-ir*0.45)} {f(y0-ir*0.28)} {f(cx+ir*0.1)} {f(y0+ir*0.32)} {f(cx+ir)} {f(y0-ir*0.22)}'
        bot = f'L{f(cx+ir)} {f(y0+ir*0.02)} C{f(cx+ir*0.1)} {f(y0+ir*0.56)} {f(cx-ir*0.45)} {f(y0+ir*0.02)} {f(cx-ir)} {f(y0+ir*0.42)}Z'
        s.append(f'<path d="{top} {bot}" fill="url(#l5Aur2)" stroke="{WIRE}" stroke-width="{f(max(.6, ir*0.012))}"/>')
        # stars, few and small
        rnd = random.Random(4)
        for _ in range(9):
            a = rnd.uniform(0, 2*math.pi); rr = rnd.uniform(0.2, 0.85)*ir
            sx, sy = cx + math.cos(a)*rr, cy - abs(math.sin(a))*rr*0.9 - ir*0.05
            s.append(f'<circle cx="{f(sx)}" cy="{f(sy)}" r="{f(ir*0.012)}" fill="#e9dfc8" opacity=".8"/>')
    # far ridge of spruces and the ground
    hy = cy + ir*0.38
    ridge = []
    rnd = random.Random(9); xx = cx - ir
    while xx < cx + ir:
        hh = ir*rnd.uniform(0.16, 0.3)
        ridge += spruce_glyph(xx, hy + ir*0.02, hh, 3, 0.6)
        xx += ir*rnd.uniform(0.09, 0.15)
    if ridge_on: s.append('<g fill="#05070a">' + ''.join(f'<path d="{p}"/>' for p in ridge) + '</g>')
    s.append(f'<rect x="{f(cx-ir)}" y="{f(hy)}" width="{f(2*ir)}" height="{f(ir)}" fill="#05070a"/><line x1="{f(cx-ir)}" y1="{f(hy)}" x2="{f(cx+ir)}" y2="{f(hy)}" stroke="{WIRE}" stroke-width="{f(max(.6, ir*0.012))}"/>')
    s.append(tree(cx, hy + ir*0.16, ir*tree_h, 6 if detail else 4, 0.6, sw=max(.5, ir*0.012)))
    s.append(f'<ellipse cx="{f(cx)}" cy="{f(cy-ir*0.45)}" rx="{f(ir*0.85)}" ry="{f(ir*0.5)}" fill="url(#l5Gloss)"/>')
    s.append('</g>')
    return ''.join(s)

def cabochon(cx, cy, r):
    return (f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r*1.3)}" fill="url(#l5BrassV)" stroke="#5c461a" stroke-width=".8"/>'
            f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" style="fill:var(--ember-500)"/>'
            f'<circle cx="{f(cx - r*0.3)}" cy="{f(cy - r*0.35)}" r="{f(r*0.32)}" fill="#ffd9b0"/>')

def logo_b1(cx, cy, r, uid='b1'):
    """B1: round brass badge, name engraved in the ring, cloisonné scene, ember cabochon."""
    band = r*0.25; ir = r - band
    g = [f'<circle cx="{cx}" cy="{f(cy+3)}" r="{r+1}" fill="#000" opacity=".55" filter="url(#l5Drop)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#l5Brass)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{f(r-1.5)}" fill="none" stroke="#fff3cf" stroke-opacity=".55"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{f(r - band*0.12)}" fill="none" stroke="#7d5f24" stroke-width=".8"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{f(ir + band*0.12)}" fill="none" stroke="#7d5f24" stroke-width=".8"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{f(ir+1.6)}" fill="#5c461a"/>', scene(cx, cy, ir, uid)]
    tr = r - band*0.5
    name = lambda col: arc_text('Cinzel_wght_700', 'BORÉAL', cx, cy, tr - band*0.3, band*0.64, 0, col)
    g.append(f'<g transform="translate(0 .9)">{name("#fff3cf")}</g>{name("#3e2e0d")}')
    g.append(cabochon(cx, cy + tr, band*0.26))
    for side in (-1, 1):
        a = math.radians(122*side)
        g.append(f'<circle cx="{f(cx + tr*math.sin(a))}" cy="{f(cy - tr*math.cos(a))}" r="{f(band*0.06)}" fill="#3e2e0d"/>')
    return ''.join(g)

def logo_b2(cx, cy, r, uid='b2'):
    """B2: round badge with a banner across it. The scene fills the disc, a black enamel ribbon
    with folded ends carries the name in brass capitals, the ember cabochon below."""
    rim = r*0.09; ir = r - rim
    g = [f'<circle cx="{cx}" cy="{f(cy+3)}" r="{r+1}" fill="#000" opacity=".55" filter="url(#l5Drop)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#l5Brass)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{f(r-1.5)}" fill="none" stroke="#fff3cf" stroke-opacity=".55"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{f(ir+1.4)}" fill="#5c461a"/>', scene(cx, cy - ir*0.08, ir, uid)]
    # ribbon: swallowtail ends tucked behind a slightly curved band
    bw, bh = r*2.1, r*0.34; by = cy + r*0.3
    sag = r*0.05; tail = bh*0.9
    for side in (-1, 1):
        ix = cx + side*bw/2*0.78; ox = cx + side*(bw/2 + tail*0.5)
        ty0 = by + bh*0.28; ty1 = ty0 + bh
        g.append(f'<path d="M{f(ix)} {f(ty0)} L{f(ox)} {f(ty0)} L{f(ox - side*tail*0.38)} {f((ty0+ty1)/2)} L{f(ox)} {f(ty1)} L{f(ix)} {f(ty1)}Z" fill="#0b0d10" stroke="{WIRE}" stroke-width="1.1" stroke-linejoin="round"/>')
        ex = cx + side*bw/2*0.88
        g.append(f'<path d="M{f(ex)} {f(by + bh)} L{f(ex)} {f(ty1)} L{f(ex - side*bh*0.3)} {f(by + bh + sag*0.4)}Z" fill="#000"/>')
    g.append(f'<path d="M{f(cx - bw/2*0.88)} {f(by)} Q{f(cx)} {f(by + sag*2)} {f(cx + bw/2*0.88)} {f(by)} L{f(cx + bw/2*0.88)} {f(by + bh)} Q{f(cx)} {f(by + bh + sag*2)} {f(cx - bw/2*0.88)} {f(by + bh)}Z" fill="url(#l5Enamel)" stroke="{WIRE}" stroke-width="1.4"/>')
    size = bh*0.6
    _, tw = text_path('Cinzel_wght_700', 'BORÉAL', 0, 0, size, tracking=0.12)
    d, _ = text_path('Cinzel_wght_700', 'BORÉAL', cx - tw/2, by + bh*0.5 + size*0.36 + sag, size, tracking=0.12)
    g.append(f'<path d="{d}" fill="url(#l5BrassV)"/>')
    g.append(cabochon(cx, cy + r - rim*0.5, rim*0.7))
    return ''.join(g)

def icon5(cx, cy, s, uid='i'):
    """Icon: a small B1 without the name. Brass ring, enamel night, aurora ribbon from 32 px up,
    the brass spruce, the ember cabochon. Below 24 px: ring, night, spruce, ember dot only."""
    r = s/2; ring = max(1.5, r*0.16); ir = r - ring
    g = [f'<circle cx="{cx}" cy="{cy}" r="{f(r)}" fill="url(#l5Brass)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{f(ir + max(.6, ring*0.2))}" fill="#5c461a"/>']
    if s >= 32:
        g.append(scene(cx, cy, ir, uid, detail=True, ridge_on=False, tree_h=1.2))
        g.append(cabochon(cx, cy + r - ring*0.5, ring*0.42))
    else:
        cid = f'l5c{uid}'
        g.append(f'<circle cx="{cx}" cy="{cy}" r="{f(ir)}" fill="url(#l5Sky)"/>')
        g.append(tree(cx, cy + ir*0.72, ir*1.55, 3 if s < 20 else 4, 0.66, sw=0))
        g.append(f'<circle cx="{f(cx + ir*0.5)}" cy="{f(cy + ir*0.45)}" r="{f(max(1, ir*0.16))}" style="fill:var(--ember-500)"/>')
    return ''.join(g)
