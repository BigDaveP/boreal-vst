"""Boréal logo, round 4: three vintage directions, each shown on real gear."""
import sys, os, math; sys.path.insert(0, os.path.dirname(__file__))
from glyphs import text_path
from spruce import spruce, spruce_small
def f(v): return f'{v:.2f}'

LOGO_DEFS = '''
<linearGradient id="lgChrome" x1="0" y1="0" x2="0" y2="1">
 <stop offset="0" stop-color="#fbfcfd"/><stop offset=".42" stop-color="#cfd5db"/><stop offset=".5" stop-color="#5d646c"/>
 <stop offset=".58" stop-color="#9aa2ab"/><stop offset="1" stop-color="#eef1f4"/></linearGradient>
<linearGradient id="lgBrass" x1="0" y1="0" x2="1" y2="1">
 <stop offset="0" stop-color="#f3dc9a"/><stop offset=".35" stop-color="#b8913f"/><stop offset=".6" stop-color="#f0d590"/><stop offset="1" stop-color="#7d5f24"/></linearGradient>
<radialGradient id="lgEnamel" cx="50%" cy="38%" r="70%"><stop offset="0" stop-color="#1a2431"/><stop offset="1" stop-color="#0a0e14"/></radialGradient>
<linearGradient id="lgAlu" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e4e7ea"/><stop offset=".5" stop-color="#b9bec4"/><stop offset="1" stop-color="#8e949b"/></linearGradient>
<filter id="lgBrush" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".9 .012" numOctaves="2" seed="4"/><feColorMatrix values="0 0 0 0 .5  0 0 0 0 .5  0 0 0 0 .5  0 0 0 .22 0"/><feComposite in2="SourceGraphic" operator="in"/></filter>
<filter id="lgDrop" x="-10%" y="-20%" width="120%" height="150%"><feDropShadow dx="0" dy="2.5" stdDeviation="2" flood-color="#000" flood-opacity=".7"/></filter>
'''

def script_word(x, y, size, font='Mr_Dafoe'):
    """'Boreal' set in a script face, plus where the e sits (for the spruce accent)."""
    d, w = text_path(font, 'Boreal', x, y, size)
    _, wb = text_path(font, 'Bor', x, y, size)
    _, we = text_path(font, 'Bore', x, y, size)
    return d, w, x + (wb + we)/2

def swash(x0, x1, y, size):
    """A tapered underline that starts thin under the B, swells, and ends in a point past the l."""
    th = size*0.06
    return (f'M{f(x0)} {f(y + th*0.2)} C{f(x0 + (x1-x0)*0.3)} {f(y - th*0.6)} {f(x0 + (x1-x0)*0.7)} {f(y - th*1.6)} {f(x1)} {f(y - th*2.6)} '
            f'C{f(x0 + (x1-x0)*0.72)} {f(y - th*0.2)} {f(x0 + (x1-x0)*0.3)} {f(y + th*1.3)} {f(x0)} {f(y + th*0.2)}Z')

def logo_script(x, y, size, finish='chrome', uid='a'):
    """Direction A: an amp-front script, chrome (or cream piping), the é accent is a small spruce."""
    d, w, ex = script_word(x, y, size)
    sw = swash(x + size*0.05, x + w + size*0.25, y + size*0.2, size)
    tree = f'<g transform="rotate(18 {f(ex + size*0.1)} {f(y - size*0.42)})">' + spruce_small(ex + size*0.1, y - size*0.42, size*0.4, fill='#000', tiers=4, w_ratio=0.5) + '</g>'
    if finish == 'chrome':
        fill = 'url(#lgChrome)'; edge = '#2b2f34'; hi = '#ffffff'
    else:
        fill = 'var(--gear-cream)'; edge = '#6b5f48'; hi = '#fff8e6'
    def layer(dx, dy, paint, extra=''):
        t = tree.replace('fill:#000', 'fill:' + ('#e4e8ec' if paint == 'url(#lgChrome)' else paint))
        return f'<g transform="translate({dx} {dy})" {extra}><path d="{d}" style="fill:{paint}"/><path d="{sw}" style="fill:{paint}"/>{t}</g>'
    return (layer(0, size*0.035, '#000', 'opacity=".55" filter="url(#lgDrop)"') + layer(0, size*0.018, edge)
            + layer(0, 0, fill) + f'<g opacity=".55"><path d="{d}" fill="none" stroke="{hi}" stroke-width="{f(size*0.006)}"/></g>')

def arc_text(font, s, cx, cy, r, size, spread_deg, fill, outward=True):
    """Glyphs set on an arc (top of a badge)."""
    widths = [text_path(font, ch, 0, 0, size)[1] for ch in s]
    total = sum(widths); out = ''
    a = -total/2
    for ch, wd in zip(s, widths):
        mid = a + wd/2; ang = mid / r
        px, py = cx + r*math.sin(ang), cy - r*math.cos(ang)
        d, _ = text_path(font, ch, -wd/2, 0, size)
        out += f'<path d="{d}" transform="translate({f(px)} {f(py)}) rotate({f(math.degrees(ang))})" style="fill:{fill}"/>'
        a += wd
    return out

def logo_badge(cx, cy, r, uid='b'):
    """Direction B: a round enamel and brass badge, the kind riveted on old gear. The name is engraved
    in the brass ring, an engraved black spruce stands in the enamel under aurora rays, an ember jewel below."""
    g = [f'<circle cx="{cx}" cy="{f(cy+3)}" r="{r+1}" fill="#000" opacity=".55" filter="url(#lgDrop)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#lgBrass)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r-2}" fill="none" stroke="#fbecc0" stroke-opacity=".6" stroke-width="1"/>']
    band = r*0.26; ir = r - band
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{f(ir+1.5)}" fill="#5c461a"/>')
    cid = f'bdg{uid}'
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{f(ir)}" fill="url(#lgEnamel)"/>')
    g.append(f'<clipPath id="{cid}"><circle cx="{cx}" cy="{cy}" r="{f(ir)}"/></clipPath><g clip-path="url(#{cid})">')
    hy = cy + ir*0.42
    for i in range(25):
        a = math.radians(-78 + i*156/24)
        g.append(f'<line x1="{f(cx + math.sin(a)*ir*0.45)}" y1="{f(hy - math.cos(a)*ir*0.45)}" x2="{f(cx + math.sin(a)*ir*1.8)}" y2="{f(hy - math.cos(a)*ir*1.8)}" style="stroke:var(--aurora-400)" stroke-width=".9" opacity="{f(0.2 + 0.5*math.cos(a))}"/>')
    import random; rnd = random.Random(2)
    xx = cx - ir
    while xx < cx + ir:
        hh = ir*rnd.uniform(0.14, 0.3)
        g.append(spruce(xx, hy + 2, hh, fill='#05070a', seed=int(xx*7) % 97, w_ratio=0.34, uid=f'{uid}h{int(xx)}'))
        xx += rnd.uniform(4, 8)
    g.append(f'<rect x="{f(cx-ir)}" y="{f(hy+1)}" width="{f(2*ir)}" height="{f(ir)}" fill="#05070a"/>')
    g.append(spruce(cx, hy + ir*0.2, ir*1.08, fill='var(--gear-cream)', seed=7, w_ratio=0.36, engrave='#0a0e14', uid=uid+'s'))
    g.append('</g>')
    tr = r - band*0.5
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{f(r - band*0.1)}" fill="none" stroke="#7d5f24" stroke-width=".7"/><circle cx="{cx}" cy="{cy}" r="{f(ir + band*0.12)}" fill="none" stroke="#7d5f24" stroke-width=".7"/>')
    g.append(f'<g transform="translate(0 .9)">' + arc_text('Cinzel_wght_700', 'BORÉAL', cx, cy, tr - band*0.33, band*0.66, 0, '#fff3cf') + '</g>' + arc_text('Cinzel_wght_700', 'BORÉAL', cx, cy, tr - band*0.33, band*0.66, 0, '#3e2e0d'))
    g.append(f'<g transform="translate(0 -.8)" opacity=".5">' + arc_text('Cinzel_wght_700', 'BORÉAL', cx, cy, tr - band*0.3, band*0.62, 0, '#fff3cf') + '</g>'
             if False else '')
    # stars between name ends and the jewel
    for side in (-1, 1):
        for k, aa in enumerate((118,)):
            a = math.radians(aa*side); px, py = cx + tr*math.sin(a), cy - tr*math.cos(a)
            g.append(f'<circle cx="{f(px)}" cy="{f(py)}" r="{f(band*0.07)}" fill="#4a3711"/>')
    jy = cy + tr
    g.append(f'<circle cx="{cx}" cy="{f(jy)}" r="{f(band*0.36)}" fill="#4a3711"/><circle cx="{cx}" cy="{f(jy)}" r="{f(band*0.28)}" style="fill:var(--ember-500)"/>'
             f'<circle cx="{f(cx-band*0.08)}" cy="{f(jy-band*0.09)}" r="{f(band*0.09)}" fill="#ffd9b0"/>')
    return ''.join(g)

def logo_plate(x, y, w, h, uid='c'):
    """Direction C: a brushed aluminium nameplate with screws, the name stamped in deco capitals."""
    size = h*0.52
    d, tw = text_path('Limelight', 'BORÉAL', 0, 0, size, tracking=0.08)
    tx = x + w/2 - tw/2 + h*0.32; ty = y + h/2 + size*0.36
    d, _ = text_path('Limelight', 'BORÉAL', tx, ty, size, tracking=0.08)
    g = [f'<rect x="{x}" y="{f(y+3)}" width="{w}" height="{h}" rx="5" fill="#000" opacity=".55" filter="url(#lgDrop)"/>',
         f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="5" fill="url(#lgAlu)"/>',
         f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="5" fill="#fff" filter="url(#lgBrush)"/>',
         f'<rect x="{x+.5}" y="{y+.5}" width="{w-1}" height="{h-1}" rx="4.5" fill="none" stroke="#fff" stroke-opacity=".6"/>',
         f'<rect x="{x+6}" y="{y+6}" width="{w-12}" height="{h-12}" rx="2.5" fill="none" stroke="#3a3f45" stroke-width="1"/>']
    for sx in (x+14, x+w-14):
        g.append(f'<circle cx="{sx}" cy="{y+h/2}" r="4.2" fill="#7c838b"/><circle cx="{sx}" cy="{y+h/2}" r="3.4" fill="url(#lgAlu)"/>'
                 f'<line x1="{sx-2.6}" y1="{f(y+h/2+1)}" x2="{sx+2.6}" y2="{f(y+h/2-1)}" stroke="#4a4f55" stroke-width="1"/>')
    # spruce in a stamped ring
    rx = x + 30 + h*0.32; ry = y + h/2
    g.append(f'<circle cx="{f(rx)}" cy="{f(ry)}" r="{f(h*0.33)}" fill="#14171a"/>')
    g.append(spruce_small(rx, ry + h*0.25, h*0.5, fill='var(--gear-cream)', tiers=5, w_ratio=0.5))
    g.append(f'<circle cx="{f(rx + h*0.17)}" cy="{f(ry + h*0.17)}" r="{f(h*0.04)}" style="fill:var(--ember-500)"/>')
    # stamped letters: dark fill with a light lower lip
    g.append(f'<path d="{d}" transform="translate(0 1)" fill="#fff" opacity=".7"/><path d="{d}" fill="#14171a"/>')
    return ''.join(g)

def icon_tree(cx, cy, s, bg='#0e131a', ring=True, uid='i'):
    """App icon: the black spruce in a brass ring, an ember dot. Works at 16 px."""
    g = [f'<circle cx="{cx}" cy="{cy}" r="{s/2}" fill="url(#lgBrass)"/>', f'<circle cx="{cx}" cy="{cy}" r="{f(s/2 - max(1.5, s*0.07))}" fill="{bg}"/>']
    g.append(spruce_small(cx, cy + s*0.33, s*0.68, fill='var(--gear-cream)', tiers=5 if s > 30 else (4 if s > 20 else 3), w_ratio=0.6 if s > 20 else 0.7))
    g.append(f'<circle cx="{f(cx + s*0.2)}" cy="{f(cy + s*0.24)}" r="{f(max(1, s*0.055))}" style="fill:var(--ember-500)"/>')
    return ''.join(g)
