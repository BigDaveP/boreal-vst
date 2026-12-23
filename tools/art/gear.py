"""SVG drawing kit for Ironwood gear (pedals, amps, cabs, rack units)."""
import math

def f(x): return f"{x:.1f}".rstrip('0').rstrip('.')

# When True, every label is emitted as Archivo outlines (<path>) instead of <text>.
# Only the plugin export (export.py) turns it on; the design-system previews keep <text>.
OUTLINE = False
from textpath import text_path  # noqa: E402

DEFS = '''<defs>
<filter id="grain" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" stitchTiles="stitch" result="n"/>
<feColorMatrix in="n" type="matrix" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 -0.9 0.55" result="na"/><feComposite in="na" in2="SourceGraphic" operator="in" result="nb"/>
<feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="nb"/></feMerge></filter>
<filter id="tolex" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="1.6" numOctaves="3" seed="4" result="n"/>
<feDiffuseLighting in="n" surfaceScale="1.6" lighting-color="#ffffff" result="l"><feDistantLight azimuth="235" elevation="55"/></feDiffuseLighting>
<feComposite in="l" in2="SourceGraphic" operator="arithmetic" k1="1" k2="0" k3="0" k4="0" result="lit"/><feComposite in="lit" in2="SourceGraphic" operator="in"/></filter>
<filter id="brushed" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="0.004 0.9" numOctaves="2" seed="7" result="n"/>
<feColorMatrix in="n" type="matrix" values="0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0.16 -0.05" result="na"/><feComposite in="na" in2="SourceGraphic" operator="in" result="nb"/>
<feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="nb"/></feMerge></filter>
<filter id="drop" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="6" stdDeviation="6" flood-color="#000" flood-opacity="0.7"/></filter>
<filter id="dropsm" x="-30%" y="-30%" width="160%" height="170%"><feDropShadow dx="0" dy="2" stdDeviation="1.6" flood-color="#000" flood-opacity="0.75"/></filter>
<filter id="glow" x="-200%" y="-200%" width="500%" height="500%"><feGaussianBlur stdDeviation="5"/></filter>
<radialGradient id="chrome" cx="38%" cy="32%" r="75%"><stop offset="0" style="stop-color:var(--gear-chrome-hi)"/><stop offset=".45" style="stop-color:#a9afb6"/><stop offset=".8" style="stop-color:var(--gear-chrome-lo)"/><stop offset="1" style="stop-color:#2a2d31"/></radialGradient>
<linearGradient id="chromeLin" x1="0" y1="0" x2="1" y2="1"><stop offset="0" style="stop-color:var(--gear-chrome-hi)"/><stop offset=".5" style="stop-color:#8d939a"/><stop offset="1" style="stop-color:#d9dde1"/></linearGradient>
<radialGradient id="cream" cx="40%" cy="35%" r="70%"><stop offset="0" style="stop-color:#fffaf0"/><stop offset=".6" style="stop-color:var(--gear-cream)"/><stop offset="1" style="stop-color:#b9ab8c"/></radialGradient>
<radialGradient id="blackKnob" cx="40%" cy="30%" r="80%"><stop offset="0" stop-color="#4a4d52"/><stop offset=".55" stop-color="#1c1d20"/><stop offset="1" stop-color="#0a0a0b"/></radialGradient>
<radialGradient id="goldCap" cx="40%" cy="35%" r="70%"><stop offset="0" style="stop-color:var(--gear-gold-hi)"/><stop offset=".7" style="stop-color:var(--gear-gold)"/><stop offset="1" stop-color="#7a6230"/></radialGradient>
<linearGradient id="goldPanel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" style="stop-color:var(--gear-gold-hi)"/><stop offset=".5" style="stop-color:var(--gear-gold)"/><stop offset="1" stop-color="#9c7f3e"/></linearGradient>
<linearGradient id="steelPanel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2b2e33"/><stop offset="1" stop-color="#16181b"/></linearGradient>
<linearGradient id="rubber" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#121314"/><stop offset=".5" stop-color="#25272a"/><stop offset="1" stop-color="#121314"/></linearGradient>
<radialGradient id="jewelOn" cx="45%" cy="40%" r="60%"><stop offset="0" stop-color="#fff3d6"/><stop offset=".35" style="stop-color:var(--ember-300)"/><stop offset=".8" style="stop-color:var(--ember-500)"/><stop offset="1" stop-color="#7a2e00"/></radialGradient>
<radialGradient id="jewelOff" cx="45%" cy="40%" r="60%"><stop offset="0" stop-color="#6a4a3a"/><stop offset=".7" stop-color="#3a1f14"/><stop offset="1" stop-color="#1a0d08"/></radialGradient>
<radialGradient id="cone" cx="50%" cy="50%" r="50%"><stop offset="0" stop-color="#000" stop-opacity=".0"/><stop offset=".25" stop-color="#000" stop-opacity=".35"/><stop offset=".3" stop-color="#000" stop-opacity=".1"/><stop offset=".95" stop-color="#000" stop-opacity=".45"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>
<pattern id="grilleBlack" width="4" height="4" patternUnits="userSpaceOnUse"><rect width="4" height="4" fill="#141413"/><rect width="2" height="2" fill="#2c2b29"/><rect x="2" y="2" width="2" height="2" fill="#24231f"/></pattern>
<pattern id="grilleWeave" width="6" height="6" patternUnits="userSpaceOnUse"><rect width="6" height="6" fill="#2a2520"/><path d="M0 0h3v3H0zM3 3h3v3H3z" fill="#5a4e3e"/><path d="M0 1.5h3M3 4.5h3" stroke="#7a6a52" stroke-width=".6"/></pattern>
<pattern id="diamond" width="14" height="14" patternUnits="userSpaceOnUse"><rect width="14" height="14" fill="#1b1c1f"/><rect x="2" y="5.5" width="7" height="2.4" rx="1.2" transform="rotate(45 5.5 6.7)" fill="#3a3d42"/><rect x="9" y="12.5" width="7" height="2.4" rx="1.2" transform="rotate(-45 12.5 13.7)" fill="#33363b"/></pattern>
<pattern id="rails" width="40" height="34" patternUnits="userSpaceOnUse"><rect width="40" height="34" fill="#141619"/><rect y="0" width="40" height="22" fill="#1b1e22"/><rect y="22" width="40" height="2" fill="#0a0b0c"/><rect y="0" width="40" height="1" fill="#262a2f"/></pattern>
</defs>'''

def ang(v, span=300):  # value 0..1 -> degrees, 0 = up
    return -span/2 + v*span

def pt(cx, cy, r, deg):
    a = math.radians(deg); return cx + r*math.sin(a), cy - r*math.cos(a)

def ticks(cx, cy, r, n=11, color='var(--ink-200)', w=1.2, length=3.5):
    out = []
    for i in range(n):
        d = ang(i/(n-1)); x0,y0 = pt(cx,cy,r,d); x1,y1 = pt(cx,cy,r+length,d)
        out.append(f'<line x1="{f(x0)}" y1="{f(y0)}" x2="{f(x1)}" y2="{f(y1)}" style="stroke:{color}" stroke-width="{w}" stroke-linecap="round"/>')
    return ''.join(out)

def knob(cx, cy, r, v, style='black', tick=None, label=None, label_color='var(--ink-100)', label_dy=None, label_above=False, label_size=7.5, parts='all',
         tick_gap=4, label_y=None, key=None):
    """`parts` splits the knob for the plugin export: 'fixed' = ticks and label (they stay still),
    'moving' = the cap with its pointer (one filmstrip frame), 'all' = both (design-system previews).
    `tick_gap`: space between the cap and its tick ring. `label_y`: baseline of the label, to line up
    knobs of different sizes. `key`: its name in the export, when two knobs of an object share a label."""
    d = ang(v); g = []; bd = []
    if style == 'chrome':
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#chrome)"/>')
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{r-0.6}" fill="none" stroke="#3b3f44" stroke-width="1.2" stroke-dasharray="1 1.4"/>')
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{f(r*0.62)}" fill="url(#chrome)" stroke="#6b7076" stroke-width=".6"/>')
        px,py = pt(cx,cy,r*0.92,d); qx,qy = pt(cx,cy,r*0.35,d)
        bd.append(f'<line x1="{f(qx)}" y1="{f(qy)}" x2="{f(px)}" y2="{f(py)}" stroke="#111" stroke-width="2" stroke-linecap="round"/>')
    elif style == 'gold':
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#blackKnob)"/>')
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{r-0.8}" fill="none" stroke="#000" stroke-width="1.6" stroke-dasharray="1.2 1.2"/>')
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{f(r*0.55)}" fill="url(#goldCap)"/>')
        px,py = pt(cx,cy,r*0.95,d); qx,qy = pt(cx,cy,r*0.58,d)
        bd.append(f'<line x1="{f(qx)}" y1="{f(qy)}" x2="{f(px)}" y2="{f(py)}" stroke="#f4efe2" stroke-width="2" stroke-linecap="round"/>')
    elif style == 'chicken':
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{f(r*0.8)}" fill="url(#blackKnob)"/>')
        tip = pt(cx,cy,r*1.15,d); l = pt(cx,cy,r*0.55,d-90); rr = pt(cx,cy,r*0.55,d+90); back = pt(cx,cy,r*0.7,d+180)
        bd.append(f'<path d="M{f(tip[0])} {f(tip[1])} Q{f(l[0])} {f(l[1])} {f(back[0])} {f(back[1])} Q{f(rr[0])} {f(rr[1])} {f(tip[0])} {f(tip[1])}Z" fill="url(#blackKnob)" stroke="#000" stroke-width=".6"/>')
        a = pt(cx,cy,r*1.0,d); b = pt(cx,cy,r*0.3,d)
        bd.append(f'<line x1="{f(b[0])}" y1="{f(b[1])}" x2="{f(a[0])}" y2="{f(a[1])}" stroke="#f4efe2" stroke-width="1.6" stroke-linecap="round"/>')
    elif style == 'cream':
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#cream)"/>')
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{r-0.5}" fill="none" stroke="#9c8f72" stroke-width="1" stroke-dasharray="1 1.3"/>')
        px,py = pt(cx,cy,r*0.9,d); qx,qy = pt(cx,cy,r*0.25,d)
        bd.append(f'<line x1="{f(qx)}" y1="{f(qy)}" x2="{f(px)}" y2="{f(py)}" stroke="#1a1612" stroke-width="2" stroke-linecap="round"/>')
    else:  # black pedal knob
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#blackKnob)"/>')
        bd.append(f'<circle cx="{cx}" cy="{cy}" r="{r-0.6}" fill="none" stroke="#000" stroke-width="1.2" stroke-dasharray="1 1.2"/>')
        px,py = pt(cx,cy,r*0.9,d); qx,qy = pt(cx,cy,r*0.3,d)
        bd.append(f'<line x1="{f(qx)}" y1="{f(qy)}" x2="{f(px)}" y2="{f(py)}" stroke="#f4efe2" stroke-width="1.8" stroke-linecap="round"/>')
    if tick and parts != 'moving': g.append(ticks(cx, cy, r+tick_gap, color=tick))
    if parts != 'fixed': g.append('<g filter="url(#dropsm)">' + ''.join(bd) + '</g>')
    if label and parts != 'moving':
        ly = label_y if label_y is not None else (cy - r - 9) if label_above else (cy + r + (label_dy or 13))
        g.append(silk(cx, ly, label, label_size, label_color))
    return ''.join(g)

def silk(x, y, text, size=8, color='var(--ink-100)', weight=700, stretch=112, anchor='middle', spacing=0.08, extra=''):
    if OUTLINE:
        return text_path(text, x, y, size, weight, stretch, anchor=anchor, spacing=spacing, style=f'fill:{color};{extra}')
    return (f'<text x="{f(x)}" y="{f(y)}" text-anchor="{anchor}" style="font-family:var(--font-display);font-size:{size}px;'
            f'font-weight:{weight};font-stretch:{stretch}%;font-variation-settings:\'wdth\' {stretch};letter-spacing:{spacing}em;fill:{color};{extra}">{text}</text>')

def jewel(cx, cy, r=5, on=True):
    g = []
    if on: g.append(f'<circle cx="{cx}" cy="{cy}" r="{r*2.2}" style="fill:var(--ember-500)" opacity=".55" filter="url(#glow)"/>')
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{r+1.6}" fill="url(#chrome)"/>')
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#{"jewelOn" if on else "jewelOff"})"/>')
    # facets
    for k in range(6):
        a = pt(cx, cy, r*0.95, k*60); b = pt(cx, cy, r*0.95, k*60+60)
        g.append(f'<line x1="{f(a[0])}" y1="{f(a[1])}" x2="{f(b[0])}" y2="{f(b[1])}" stroke="#fff" stroke-opacity=".18" stroke-width=".6"/>')
    g.append(f'<circle cx="{f(cx-r*0.3)}" cy="{f(cy-r*0.35)}" r="{f(r*0.28)}" fill="#fff" opacity=".7"/>')
    return ''.join(g)

def led(cx, cy, on=True, r=2.6):
    g = []
    if on: g.append(f'<circle cx="{cx}" cy="{cy}" r="{r*3}" style="fill:var(--ember-500)" opacity=".6" filter="url(#glow)"/>')
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{r+1}" fill="#0b0b0b"/>')
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" style="fill:{"var(--ember-300)" if on else "#3a2418"}"/>')
    return ''.join(g)

def footswitch(cx, cy, r=11):
    nut = ' '.join(f"{f(pt(cx,cy,r*1.25,k*60+30)[0])},{f(pt(cx,cy,r*1.25,k*60+30)[1])}" for k in range(6))
    return (f'<g filter="url(#dropsm)"><polygon points="{nut}" fill="url(#chromeLin)" stroke="#55595e" stroke-width=".6"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#chrome)" stroke="#4a4e53" stroke-width=".8"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{f(r*0.55)}" fill="none" stroke="#fff" stroke-opacity=".35" stroke-width=".8"/></g>')

def toggle(cx, cy, up=True):
    tip_y = cy - 9 if up else cy + 9
    return (f'<g filter="url(#dropsm)"><circle cx="{cx}" cy="{cy}" r="5.5" fill="url(#chromeLin)" stroke="#4a4e53" stroke-width=".6"/>'
            f'<line x1="{cx}" y1="{cy}" x2="{cx}" y2="{tip_y}" stroke="url(#chromeLin)" stroke-width="3.4" stroke-linecap="round"/>'
            f'<circle cx="{cx}" cy="{tip_y}" r="2.4" fill="url(#chrome)"/></g>')

def jack(cx, cy, side='l'):
    return (f'<g><rect x="{cx-6}" y="{cy-6}" width="12" height="12" rx="2" fill="#0c0c0d"/>'
            f'<circle cx="{cx}" cy="{cy}" r="4.2" fill="url(#chromeLin)"/><circle cx="{cx}" cy="{cy}" r="2" fill="#050505"/></g>')

SEG = {'0':'abcdef','1':'bc','2':'abged','3':'abgcd','4':'fgbc','5':'afgcd','6':'afgedc','7':'abc','8':'abcdefg','9':'abcdfg','-':'g',' ':'','E':'afged','C':'afed','d':'bcdeg','b':'fgcde','A':'abcefg','F':'afge','r':'eg','P':'abefg','L':'fed','o':'cdeg','n':'ceg','t':'fged','S':'afgcd','H':'fbgec'}
def seg7(x, y, text, h=18, color='var(--led-red)', off='#2a0c08'):
    w = h*0.55; t = h*0.12; out = []; i = -1
    for ch in text:
        if ch != '.': i += 1
        ox = x + i*(w + h*0.25)
        if ch == '+':
            out.append(f'<rect x="{f(ox+w*0.15)}" y="{f(y+h/2-t/2)}" width="{f(w*0.7)}" height="{f(t)}" style="fill:{color}"/>'
                       f'<rect x="{f(ox+w/2-t/2)}" y="{f(y+h*0.2)}" width="{f(t)}" height="{f(h*0.6)}" style="fill:{color}"/>'); continue
        if ch == '.':
            out.append(f'<rect x="{f(ox+w+h*0.06)}" y="{f(y+h-t*1.4)}" width="{f(t*1.4)}" height="{f(t*1.4)}" style="fill:{color}"/>'); continue
        segs = {'a':(ox+t,y,w-2*t,t),'g':(ox+t,y+h/2-t/2,w-2*t,t),'d':(ox+t,y+h-t,w-2*t,t),
                'f':(ox,y+t,t,h/2-1.5*t),'b':(ox+w-t,y+t,t,h/2-1.5*t),'e':(ox,y+h/2+t/2,t,h/2-1.5*t),'c':(ox+w-t,y+h/2+t/2,t,h/2-1.5*t)}
        lit = SEG.get(ch, '')
        for k,(sx,sy,sw,sh) in segs.items():
            col = color if k in lit else off
            out.append(f'<rect x="{f(sx)}" y="{f(sy)}" width="{f(sw)}" height="{f(sh)}" rx="{f(t/2)}" style="fill:{col}"/>')
    return ''.join(out)

def display(x, y, w, h, text, digit_h=None, color='var(--led-red)'):
    dh = digit_h or h*0.6
    n = len([c for c in text if c != '.'])
    tw = n*(dh*0.55) + (n-1)*dh*0.25
    return (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="3" fill="#0b0605" stroke="#000" stroke-width="1"/>'
            f'<rect x="{x+2}" y="{y+2}" width="{w-4}" height="{f(h*0.35)}" rx="2" fill="#fff" opacity=".04"/>'
            + seg7(x + (w-tw)/2, y + (h-dh)/2, text, dh, color))

# ---------- Pedals (top view) ----------
def enclosure(x, y, w, h, fill, r=9, hammered=False):
    return (f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" style="fill:{fill}" filter="url(#grain)"/></g>'
            f'<rect x="{x+1}" y="{y+1}" width="{w-2}" height="{h-2}" rx="{r-1}" fill="none" stroke="#fff" stroke-opacity=".14" stroke-width="1"/>'
            f'<rect x="{x}" y="{y+h-10}" width="{w}" height="10" rx="{r}" fill="#000" opacity=".18"/>')

def stomp(x, y, w, h, fill, name, knobs, ink='var(--ink-100)', knob_style='black', on=True, name_size=15):
    """Top view of a compact stompbox. knobs: (label, value), 2 to 4. Layouts follow real pedals:
    2 side by side, 3 in a triangle (two up, one centred below), 4 in a square."""
    g = [enclosure(x, y, w, h, fill)]
    g.append(jack(x-2, y+34)); g.append(jack(x+w+2, y+34))
    n = len(knobs)
    if n == 2:
        pos = [(x+w*0.3, y+30), (x+w*0.7, y+30)]; r = 13; ly = y+70
    elif n == 3:
        pos = [(x+w*0.27, y+27), (x+w*0.73, y+27), (x+w*0.5, y+58)]; r = 11; ly = y+86
    else:
        pos = [(x+w*0.29, y+25), (x+w*0.71, y+25), (x+w*0.29, y+60), (x+w*0.71, y+60)]; r = 10; ly = y+90
    for (lab, v), (kx, ky) in zip(knobs, pos):
        g.append(knob(kx, ky, r, v, knob_style, label=lab, label_color=ink, label_dy=11))
    g.append(led(x+w/2, ly, on))
    g.append(silk(x+w/2, ly+26, name, name_size, ink, weight=800, stretch=125, spacing=0.04))
    g.append(footswitch(x+w/2, y+h-28))
    return ''.join(g)

def treadle(x, y, w, h, body, name, ink='var(--ink-100)', display_text=None, knob_v=None, on=True, chrome_strip=False):
    g = [enclosure(x, y, w, h, body, r=12)]
    g.append(jack(x-2, y+h*0.35)); g.append(jack(x+w+2, y+h*0.35))
    # treadle rubber
    tx, ty, tw, th = x+12, y+12, w-24, h*0.62
    g.append(f'<g filter="url(#dropsm)"><rect x="{tx}" y="{ty}" width="{tw}" height="{f(th)}" rx="8" fill="url(#rubber)"/></g>')
    for i in range(1, int(th/9)):
        yy = ty + i*9
        g.append(f'<rect x="{tx+8}" y="{f(yy)}" width="{tw-16}" height="3" rx="1.5" fill="#0a0a0b"/><rect x="{tx+8}" y="{f(yy+3)}" width="{tw-16}" height="1" fill="#333639" opacity=".6"/>')
    if chrome_strip:
        g.append(f'<rect x="{tx-4}" y="{ty-3}" width="{tw+8}" height="6" rx="3" fill="url(#chromeLin)"/>')
    base = ty + th + 10
    if display_text:
        g.append(display(x+w/2-34, base, 68, 26, display_text, 16))
        base += 34
    if knob_v is not None:
        g.append(knob(x+22, base+12, 9, knob_v, 'black'))
    g.append(led(x+w-22, base+12, on))
    g.append(silk(x+w/2, y+h-10, name, 14, ink, weight=800, stretch=125, spacing=0.04))
    return ''.join(g)

def splitter(x, y, w, h, fill, a_on=True, b_on=True, ink='#14171a'):
    """ABY box: one input on the left, outputs A and B on the bottom edge (they go down to the amps)."""
    g = [enclosure(x, y, w, h, fill)]
    g.append(jack(x-2, y+34)); g.append(jack(x+24, y+h+2)); g.append(jack(x+w-24, y+h+2))
    g.append(silk(x+w/2, y+40, 'SPLIT', 15, ink, weight=800, stretch=125, spacing=0.04))
    g.append(toggle(x+w/2, y+66, True)); g.append(silk(x+w/2+14, y+62, '\u00d8', 8, ink, anchor='start'))
    for i, (lab, on) in enumerate([('A', a_on), ('B', b_on)]):
        cx = x + w*(0.28 if i == 0 else 0.72)
        g.append(led(cx, y+96, on))
        g.append(silk(cx, y+116, lab, 11, ink, weight=800))
        g.append(footswitch(cx, y+h-28, 9))
    return ''.join(g)

def cable(x1, y1, x2, y2, sag=20, color='#08090a'):
    mx = (x1+x2)/2
    return (f'<path d="M{x1} {y1} C{x1+sag} {y1+sag}, {x2-sag} {y2+sag}, {x2} {y2}" fill="none" stroke="{color}" stroke-width="5" stroke-linecap="round"/>'
            f'<path d="M{x1} {y1} C{x1+sag} {y1+sag}, {x2-sag} {y2+sag}, {x2} {y2}" fill="none" stroke="#3a3d42" stroke-width="1" stroke-linecap="round" opacity=".6" transform="translate(0,-1.2)"/>')

def cable_path(d):
    return (f'<path d="{d}" fill="none" stroke="#08090a" stroke-width="5" stroke-linecap="round"/>'
            f'<path d="{d}" fill="none" stroke="#3a3d42" stroke-width="1" stroke-linecap="round" opacity=".6" transform="translate(0,-1.2)"/>')

# ---------- Amp head (front) ----------
def amp_head(x, y, w, h, kind, name, knobs, tag, on=True, hover=None):
    """kind: 'forge' (black diamond plate, chrome knobs) or 'sovereign' (gold panel, gold-cap knobs)."""
    g = [f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" fill="#1a1918" filter="url(#tolex)"/></g>']
    g.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" fill="none" stroke="#000" stroke-width="1.5"/>')
    # piping
    g.append(f'<rect x="{x+9}" y="{y+9}" width="{w-18}" height="{h*0.42}" rx="4" fill="none" style="stroke:{"var(--gear-cream)" if kind=="sovereign" else "#55595e"}" stroke-width="1.4" opacity=".8"/>')
    # grille band
    gx, gy, gw, gh = x+12, y+12, w-24, h*0.42-6
    g.append(f'<rect x="{gx}" y="{gy}" width="{gw}" height="{f(gh)}" rx="3" fill="url(#{"grilleWeave" if kind=="sovereign" else "grilleBlack"})"/>')
    # logo
    if kind == 'sovereign':
        g.append(silk(gx+28, gy+gh/2+9, name, 26, 'var(--gear-cream)', weight=700, stretch=100, anchor='start', spacing=0.02, extra='font-style:italic'))
    else:
        g.append(f'<rect x="{gx+18}" y="{f(gy+gh/2-15)}" width="128" height="30" rx="3" fill="url(#chromeLin)" filter="url(#dropsm)"/>')
        g.append(silk(gx+82, gy+gh/2+7, name, 18, '#111316', weight=900, stretch=125, spacing=0.06))
    # tag A/B
    g.append(f'<rect x="{x+w-46}" y="{f(gy+gh/2-11)}" width="22" height="22" rx="4" fill="#0d0e0f" style="stroke:var(--line-control)"/>')
    g.append(silk(x+w-35, gy+gh/2+5, tag, 13, 'var(--ink-100)', weight=800))
    # control panel
    px, py, pw, ph = x+9, y+h*0.42+14, w-18, h*0.58-23
    if kind == 'sovereign':
        g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="4" fill="url(#goldPanel)" filter="url(#brushed)"/>')
        ink, kstyle, tick = '#2a1f0c', 'gold', '#2a1f0c'
    else:
        g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="4" fill="url(#diamond)"/>')
        g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="4" fill="none" stroke="#5a5f66" stroke-width="1"/>')
        ink, kstyle, tick = 'var(--ink-100)', 'chrome', 'var(--ink-200)'
    # input jack + knobs + switches + jewel
    ky = py + ph/2 + 6
    g.append(jewel(px+26, ky, 7, on)); g.append(silk(px+26, py+15, 'POWER', 6.5, ink))
    g.append(toggle(px+70, ky, True)); g.append(silk(px+70, py+15, 'BRIGHT', 6.5, ink))
    g.append(jack(px+pw-24, ky)); g.append(silk(px+pw-24, py+15, 'INPUT', 6.5, ink))
    n = len(knobs); start = px+124; end = px+pw-82; step = (end-start)/(n-1)
    for i,(lab, v) in enumerate(knobs):
        kx = start + i*step
        g.append(knob(kx, ky, 14, v, kstyle, tick=tick, label=lab, label_color=ink, label_above=True))
        if hover and hover[0] == i:
            g.append(f'<g><rect x="{f(kx-26)}" y="{f(ky+22)}" width="52" height="20" rx="4" fill="#0b0c0e" stroke="#000"/>'
                     + (text_path(hover[1], kx, ky+36, 11, 400, 100, style='fill:var(--ember-300)') if OUTLINE else
                        f'<text x="{f(kx)}" y="{f(ky+36)}" text-anchor="middle" style="font-family:var(--font-mono);font-size:11px;fill:var(--ember-300)">{hover[1]}</text>') + '</g>')
    return ''.join(g)

def cab(x, y, w, h, kind, mic=(0.32, 0.5), speakers=2):
    g = [f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" fill="#1a1918" filter="url(#tolex)"/></g>']
    gx, gy, gw, gh = x+12, y+10, w-24, h-10
    g.append(f'<rect x="{gx}" y="{gy}" width="{gw}" height="{gh}" rx="3" fill="url(#{"grilleWeave" if kind=="sovereign" else "grilleBlack"})"/>')
    cid = f'cab{int(x)}x{int(y)}'
    g.append(f'<clipPath id="{cid}"><rect x="{gx}" y="{gy}" width="{gw}" height="{gh}" rx="3"/></clipPath><g clip-path="url(#{cid})">')
    # speakers seen through the cloth
    r = min(gw/(speakers*2)*0.8, 64)
    for i in range(speakers):
        cx = gx + gw*(2*i+1)/(2*speakers); cy = gy + r + 8
        g.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="url(#cone)"/>')
    # mic (top-down dynamic instrument mic, side-on), positioned on the first speaker
    cx0 = gx + gw/(2*speakers); cy0 = gy + r + 8
    mx = cx0 + (mic[0]-0.5)*2*r; my = cy0 + (mic[1]-0.5)*2*r*0.4
    g.append(f'<g filter="url(#dropsm)"><rect x="{f(mx-7)}" y="{f(my-30)}" width="14" height="34" rx="6" fill="#2b2e33"/>'
             f'<rect x="{f(mx-8)}" y="{f(my-2)}" width="16" height="12" rx="5" fill="url(#chromeLin)"/>'
             f'<circle cx="{f(mx)}" cy="{f(my+4)}" r="2" style="fill:var(--ember-500)"/></g></g>')
    return ''.join(g)

# ---------- Rack unit ----------
def rack_unit(x, y, w, h, name, knobs, disp=None, jewel_on=True, accent='var(--cat-time)', toggles=()):
    g = [f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="3" fill="url(#steelPanel)" filter="url(#brushed)"/></g>']
    g.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="3" fill="none" stroke="#000" stroke-width="1"/>')
    for ex in (x, x+w-26):  # rack ears
        g.append(f'<rect x="{ex}" y="{y}" width="26" height="{h}" rx="3" fill="url(#chromeLin)" opacity=".9"/>')
        for ey in (y+h*0.28, y+h*0.72):
            g.append(f'<rect x="{ex+7}" y="{f(ey-3)}" width="12" height="6" rx="3" fill="#0b0c0d"/>')
    g.append(silk(x+40, y+h/2+5, name, 15, 'var(--ink-100)', weight=800, stretch=125, anchor='start', spacing=0.04))
    if disp:
        g.append(display(x+190, y+h/2-13, 74, 26, disp, 15, color=accent))
    ctrls = [('k', lab, v) for lab, v in knobs] + [('t', lab, up) for lab, up in toggles]
    x0, x1 = x+330, x+w-130; step = (x1-x0)/max(1, len(ctrls)-1)
    for i, (kind, lab, v) in enumerate(ctrls):
        cx = x0 + i*step
        if kind == 'k': g.append(knob(cx, y+h/2+5, 12, v, 'black', label=lab, label_color='var(--ink-200)', label_above=True))
        else: g.append(toggle(cx, y+h/2+5, v)); g.append(silk(cx, y+h/2-12, lab, 7.5, 'var(--ink-200)'))
    g.append(jewel(x+w-52, y+h/2, 6, jewel_on))
    return ''.join(g)
