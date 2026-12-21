"""A faithful spruce silhouette. Tiers of drooping branches: each runs from a notch near the trunk
out to a pointed tip, its underside hangs with needle clusters, and the edge steps deep back in
before the next tier. Irregular lengths and spacing, a narrow leader at the top. One closed path."""
import random, math
def f(v): return f'{v:.2f}'
def spruce_real(cx, base, h, seed=11, w_ratio=0.46, detail=1.0):
    rnd = random.Random(seed)
    W = h*w_ratio; top = base - h
    trunk_h = h*0.05; crown_base = base - trunk_h
    n = max(5, int(15*detail))
    lv = [0.0]
    for i in range(n):
        lv.append(lv[-1] + (0.6 + 0.8*(i/n)) * rnd.uniform(0.85, 1.15))
    lv = [top + h*0.07 + (crown_base - top - h*0.1) * v/lv[-1] for v in lv[:-1]]
    def env(y):
        t = max(0, (y - top)/(crown_base - top))
        return W/2 * (0.12 + 0.88*t**0.92)
    def side(sd):
        r_ = rnd
        pts = [(cx, top), (cx + sd*h*0.006, top + h*0.05)]
        for i, yl in enumerate(lv):
            r = env(yl) * r_.uniform(0.84, 1.08)
            droop = r*r_.uniform(0.34, 0.48)
            back = r_.uniform(0.45, 0.6)
            nx, ny = cx + sd*r*back, yl
            pts.append((nx, ny))
            # upper edge: sags a little on the way out
            pts.append((cx + sd*r*0.62, yl + droop*0.45 + h*0.004))
            tip = (cx + sd*r, yl + droop)
            pts.append(tip)
            # underside: hanging needle clusters on the way back in
            k = max(1, int(4*detail + r/(h*0.04)*detail))
            ret = back*r_.uniform(0.75, 0.95)
            for j in range(1, k+1):
                u = j/(k+1)
                bx = cx + sd*r*(1 - u*(1 - ret))
                by = tip[1] - droop*0.35*u
                hang = h*0.028*r_.uniform(0.5, 1.3)*(0.5 + 0.7*(1-u))
                pts.append((bx + sd*h*0.002, by + hang))
                pts.append((bx - sd*h*0.009, by + h*0.004))
            pts.append((cx + sd*r*ret, yl + droop*0.62))
        ly = pts[-1][1]
        pts.append((cx + sd*h*0.022, ly + h*0.004))
        pts.append((cx + sd*h*0.02, base))
        return pts
    L = side(-1); R = side(1)
    pts = L + list(reversed(R))
    return 'M' + ' L'.join(f'{f(x)} {f(y)}' for x, y in pts) + 'Z'
