"""Round 6: A2 plate is the logo. The icon is built from the plate's materials: chrome bezel,
black enamel, brass filet, cream spruce (a faithful silhouette), aurora ribbon, ember cabochon."""
import sys, os, math; sys.path.insert(0, os.path.dirname(__file__))
from spruce2 import spruce_real
from logo5 import cabochon, WIRE
def f(v): return f'{v:.2f}'

def icon6(cx, cy, s, uid='i', ring='chrome'):
    r = s/2; bez = max(1.4, r*0.12); ir = r - bez
    rim = 'url(#l5Chrome)' if ring == 'chrome' else 'url(#l5Brass)'
    g = [f'<circle cx="{f(cx)}" cy="{f(cy + max(1, s*0.03))}" r="{f(r)}" fill="#000" opacity=".5"/>',
         f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="{rim}"/>',
         f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(ir)}" fill="url(#l5Enamel)"/>']
    cid = f'i6{uid}'
    g.append(f'<clipPath id="{cid}"><circle cx="{f(cx)}" cy="{f(cy)}" r="{f(ir)}"/></clipPath><g clip-path="url(#{cid})">')
    g.append(f'<rect x="{f(cx-ir)}" y="{f(cy-ir)}" width="{f(2*ir)}" height="{f(2*ir)}" fill="url(#l5Sky)"/>')
    if s >= 32:
        y0 = cy - ir*0.38
        g.append(f'<path d="M{f(cx-ir)} {f(y0+ir*0.2)} C{f(cx-ir*0.45)} {f(y0-ir*0.26)} {f(cx+ir*0.1)} {f(y0+ir*0.3)} {f(cx+ir)} {f(y0-ir*0.2)} '
                 f'L{f(cx+ir)} {f(y0+ir*0.04)} C{f(cx+ir*0.1)} {f(y0+ir*0.54)} {f(cx-ir*0.45)} {f(y0+ir*0.04)} {f(cx-ir)} {f(y0+ir*0.44)}Z" fill="url(#l5Aur2)" opacity=".9"/>')
    detail = 1.0 if s >= 96 else (0.7 if s >= 48 else (0.5 if s >= 28 else 0.35))
    th = ir*1.42
    wr = 0.64 if s >= 40 else 0.8
    g.append(f'<path d="{spruce_real(cx, cy + ir*0.86, th, seed=11, w_ratio=wr, detail=detail)}" style="fill:var(--gear-cream)"/>')
    g.append(f'<rect x="{f(cx-ir)}" y="{f(cy + ir*0.82)}" width="{f(2*ir)}" height="{f(ir)}" fill="#05070a"/>')
    g.append(f'<ellipse cx="{f(cx)}" cy="{f(cy-ir*0.5)}" rx="{f(ir*0.8)}" ry="{f(ir*0.45)}" fill="url(#l5Gloss)"/>')
    g.append('</g>')
    if s >= 40:
        g.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(ir - max(1.2, ir*0.06))}" fill="none" stroke="{WIRE}" stroke-width="{f(max(.8, ir*0.02))}"/>')
    if s >= 32:
        g.append(cabochon(cx + ir*0.52, cy + ir*0.5, max(1.4, ir*0.09)))
    else:
        g.append(f'<circle cx="{f(cx + ir*0.5)}" cy="{f(cy + ir*0.5)}" r="{f(max(1.1, ir*0.14))}" style="fill:var(--ember-500)"/>')
    return ''.join(g)
