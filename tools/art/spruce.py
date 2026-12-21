"""Black spruce (épinette noire), the tree of the boreal forest: tall and narrow, short drooping
branches with upturned tips, a dense club of branches near the top, a thin spire.
spruce() returns SVG elements (a <g>), already filled."""
import random, math
def f(v): return f'{v:.2f}'
def _branch(cx, y, side, r, droop, th):
    x0 = cx; tipx, tipy = cx + side*r, y + droop*0.35
    cx1, cy1 = cx + side*r*0.5, y + droop
    up = [(x0, y - th), (cx1, cy1 - th*0.9), (tipx, tipy - th*0.15)]
    lo = [(tipx, tipy + th*0.1), (cx1, cy1 + th*1.2), (x0, y + th*1.3)]
    d = f'M{f(up[0][0])} {f(up[0][1])} Q{f(up[1][0])} {f(up[1][1])} {f(up[2][0])} {f(up[2][1])} L{f(lo[0][0])} {f(lo[0][1])} Q{f(lo[1][0])} {f(lo[1][1])} {f(lo[2][0])} {f(lo[2][1])}Z'
    return d, (x0, y, cx1, cy1, tipx, tipy)
def spruce_d(cx, base, h, seed=3, w_ratio=0.24, tufts=True, min_step=0):
    rnd = random.Random(seed)
    W = h * w_ratio; top = base - h
    subs = []
    # trunk + spire
    tw = h*0.014
    subs.append(f'M{f(cx-tw)} {f(base)} L{f(cx-h*0.003)} {f(top)} L{f(cx+h*0.003)} {f(top)} L{f(cx+tw)} {f(base)}Z')
    y = top + h*0.07
    while y < base - h*0.05:
        t = (y - top) / h
        # silhouette: thin spire, a club near 0.12-0.3, slimmer waist, widening to the base
        prof = 0.25 + 0.75*t
        if 0.1 < t < 0.32: prof = max(prof, 0.62 + 0.25*math.sin((t-0.1)/0.22*math.pi))
        if t < 0.1: prof = 0.12 + t*2
        for side in (-1, 1):
            if rnd.random() < 0.12 and t > 0.35: continue        # an occasional gap, like a real black spruce
            r = W/2 * prof * rnd.uniform(0.6, 1.05)
            droop = r * rnd.uniform(0.35, 0.55)
            th = h*0.006 + h*0.012*t
            d, (x0, y0, c1x, c1y, tipx, tipy) = _branch(cx, y + rnd.uniform(-1, 1)*h*0.004, side, r, droop, th)
            subs.append(d)
            if tufts:
                k = max(2, int(r / (h*0.016)))
                for j in range(1, k + 1):
                    u = j / (k + 1)
                    bx = (1-u)**2*x0 + 2*(1-u)*u*c1x + u*u*tipx
                    by = (1-u)**2*y0 + 2*(1-u)*u*c1y + u*u*tipy
                    L = h*0.016 * rnd.uniform(0.6, 1.2) * (0.6 + 0.6*t)
                    a = math.radians(rnd.uniform(-15, 15) + side*35)
                    ww = h*0.006
                    subs.append(f'M{f(bx-ww)} {f(by)} L{f(bx + math.sin(a)*L*0.5)} {f(by + math.cos(a)*L)} L{f(bx+ww)} {f(by)}Z')
        y += max(h * rnd.uniform(0.022, 0.034) * (1.25 - 0.4*t), min_step)
    return subs
def spruce(cx, base, h, fill='#14171a', seed=3, w_ratio=0.24, engrave=None, uid='s', tufts=None, min_step=0):
    """engrave = background colour: cuts fine horizontal hatch lines into the lit (left) side."""
    subs = spruce_d(cx, base, h, seed, w_ratio, tufts=(h > 24) if tufts is None else tufts, min_step=min_step)
    g = ''.join(f'<path d="{d}"/>' for d in subs)
    out = f'<g style="fill:{fill}">{g}</g>'
    if engrave:
        tid, lid = f'spt{uid}', f'spl{uid}'
        step = max(1.2, h/90)
        lines = ''.join(f'<line x1="{f(cx - h)}" y1="{f(base - h + i*step)}" x2="{f(cx + h)}" y2="{f(base - h + i*step - h*0.12)}"/>' for i in range(int(h/step) + 20))
        out += (f'<clipPath id="{tid}">{g}</clipPath><clipPath id="{lid}"><rect x="{f(cx - h)}" y="{f(base-h)}" width="{f(h - h*0.035)}" height="{f(h)}"/></clipPath>'
                f'<g clip-path="url(#{tid})"><g clip-path="url(#{lid})" style="stroke:{engrave}" stroke-width="{f(step*0.4)}">{lines}</g></g>')
    return out

def spruce_glyph(cx, base, h, tiers=6, w_ratio=0.42):
    """A compact drawn spruce for small sizes (accent, icon): a needle-thin spire, then drooping
    tiers with upturned tips and clean undersides. One silhouette, like an engraver's simplification."""
    W = h * w_ratio; top = base - h; trunk = h*0.08
    d = []
    tw = max(0.5, h*0.022)
    d.append(f'M{f(cx-tw)} {f(base)} L{f(cx-tw)} {f(base - trunk - h*0.1)} L{f(cx+tw)} {f(base - trunk - h*0.1)} L{f(cx+tw)} {f(base)}Z')
    d.append(f'M{f(cx)} {f(top)} L{f(cx + tw*0.9)} {f(top + h*0.2)} L{f(cx - tw*0.9)} {f(top + h*0.2)}Z')
    first = top + h*0.08
    span = base - trunk - first
    for k in range(tiers):
        t = (k + 1) / tiers
        y0 = first + span*(k/tiers)*0.97 - (span/tiers)*0.45
        y1 = first + span*t
        th = y1 - y0
        half = W/2 * (0.28 + 0.72*t**0.9)
        for side in (-1, 1):
            tipx = cx + side*half; tipy = y1 - th*0.18
            d.append(f'M{f(cx)} {f(y0)} C{f(cx + side*half*0.35)} {f(y0 + th*0.35)} {f(cx + side*half*0.75)} {f(y1 - th*0.05)} {f(tipx)} {f(tipy)} '
                     f'Q{f(cx + side*half*0.55)} {f(y1 - th*0.05)} {f(cx)} {f(y1 - th*0.02)}Z')
    return d
def spruce_small(cx, base, h, fill='#14171a', tiers=6, w_ratio=0.42):
    return f'<g style="fill:{fill}">' + ''.join(f'<path d="{p}"/>' for p in spruce_glyph(cx, base, h, tiers, w_ratio)) + '</g>'
