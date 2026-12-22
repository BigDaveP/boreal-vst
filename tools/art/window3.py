import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gear2 import *
import kit
import tn1
import gear as _gear
from textpath import text_path

def chevron(x, ch):
    if _gear.OUTLINE: return text_path(ch, x, 35, 22, 400, 100, style='fill:var(--ink-200)')
    return f'<text x="{x}" y="35" text-anchor="middle" style="font-family:var(--font-sans);font-size:22px;fill:var(--ink-200)">{ch}</text>'

def icon_fork(x, y, c='var(--ink-200)'):
    return f'<path d="M{x-4} {y-9} v8 a4 4 0 0 0 8 0 v-8 M{x} {y+3} v8" fill="none" style="stroke:{c}" stroke-width="1.8" stroke-linecap="round"/>'
def icon_loop(x, y, c='var(--ink-200)'):
    return (f'<path d="M{x-8} {y} a8 6 0 0 1 14 -4 M{x+8} {y} a8 6 0 0 1 -14 4" fill="none" style="stroke:{c}" stroke-width="1.8" stroke-linecap="round"/>'
            f'<path d="M{x+6} {y-9} l1 5 -5 1" fill="none" style="stroke:{c}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>')
def icon_cog(x, y, c='var(--ink-200)'):
    return f'<circle cx="{x}" cy="{y}" r="6" fill="none" style="stroke:{c}" stroke-width="1.8"/><circle cx="{x}" cy="{y}" r="9" fill="none" style="stroke:{c}" stroke-width="3" stroke-dasharray="2.4 2.3"/>'

# Top bar geometry (the plugin export reads it too).
VFD = (232, 11, 290, 34, 2.2)        # x, y, w, h, dot
TUNER = (552, 11, 208, 34, 2.2)      # the live tuner's display: the note, then its strip of segments
TUNER_STRIP = {'x': 71, 'y': 12, 'step': 8.6, 'w': 4.6, 'h': 10, 'count': 15}   # from the display's corner
VU_IN, VU_OUT = (928, 12, 76, 34), (1016, 12, 76, 34)
FORK, COG = (776, 28), (1166, 28)

def topbar(W, step3=False):
    """step3: the bar of the plugin's step 3 (rule R32): no preset arrows, A/B or looper, and the fork beside the
    live tuner; the VFD, VU faces and knob cap are left to the plugin (it draws the dots, the needles and the
    cap), and the live tuner is an object of its own."""
    if step3:  # the plugin places the needles and the cog from these constants
        assert (W-272, W-184, W-34) == (VU_IN[0], VU_OUT[0], COG[0])
    g = [f'<rect x="0" y="0" width="{W}" height="56" style="fill:var(--bg-000)"/>', f'<line x1="0" y1="55.5" x2="{W}" y2="55.5" style="stroke:var(--line-100)"/>']
    g.append(icon6(36, 28, 34, uid='tb'))
    g.append(logo_a2(132, 28, 136, 38, 25))
    if step3:
        g.append(vfd(*VFD[:4], '', VFD[4], parts='frame'))
    else:
        g.append(chevron(216, '\u2039'))
        g.append(vfd(232, 11, 290, 34, '07 DROP C CHUG', 2.2))
        g.append(chevron(538, '\u203a'))
        g.append(f'<rect x="560" y="14" width="58" height="28" rx="4" style="fill:var(--bg-200);stroke:var(--line-control)"/><rect x="562" y="16" width="27" height="24" rx="3" style="fill:var(--bg-400)"/>')
        g.append(silk(575, 33, 'A', 11, 'var(--ink-100)', weight=800) + silk(603, 33, 'B', 11, 'var(--ink-300)', weight=800))
    g.append(icon_fork(*FORK) if step3 else icon_fork(W-340, 28) + icon_loop(W-302, 29))
    parts = 'bezel' if step3 else 'all'
    g.append(vu(W-272, 12, 76, 34, 0.45, 'IN', parts=parts) + vu(W-184, 12, 76, 34, 0.68, 'OUT', parts=parts))
    g.append(knob(W-80, 28, 14, 0.62, 'chrome'))
    g.append(icon_cog(W-34, 28))
    return ''.join(g)

def plug_down(cx, cy):
    """Straight plug in a jack on the bottom edge, cable going down."""
    return (f'<g filter="url(#dropsm)"><rect x="{cx-4}" y="{cy-1}" width="8" height="10" rx="2" fill="url(#chromeLin)"/>'
            f'<rect x="{cx-7}" y="{cy+8}" width="14" height="26" rx="5" fill="#121314"/><rect x="{cx-7}" y="{cy+8}" width="14" height="5" rx="2" fill="url(#chromeLin)"/>'
            f'<rect x="{cx-4}" y="{cy+32}" width="8" height="8" rx="3" fill="#0b0c0d"/></g>'), (cx, cy+38)

def plug_front(cx, cy):
    """Straight plug seen end-on, in a front-panel jack."""
    return (f'<g filter="url(#dropsm)"><circle cx="{cx}" cy="{cy}" r="8" fill="url(#chromeLin)"/><circle cx="{cx}" cy="{cy}" r="6.4" fill="#141516"/>'
            f'<circle cx="{cx-1.5}" cy="{cy-1.5}" r="2.2" fill="#3a3d42"/></g>')

def rails(W, y0, y1):
    return f'<rect x="0" y="{y0}" width="{W}" height="{y1-y0}" fill="url(#rails)"/>' + f'<rect x="0" y="{y1-8}" width="{W}" height="8" fill="#000" opacity=".55"/>'

def pedal_rects(y0):
    """x, y, w, h of each pedal on a floor that starts at y0, 46 px apart. The TN-1 is always first (R34);
    TN-1, CLAMP and EMBER are the kit's 440 x 778 faces at 100 px wide."""
    t = y0 + 34
    return {'tn1': (60, t+12, 100, 177), 'clamp': (206, t+12, 100, 177), 'ember': (352, t+12, 100, 177),
            'anvil': (498, t+12, 160, 176), 'warp': (704, t, 128, 214), 'howl': (878, t, 116, 214),
            'split': (1040, t+12, 112, 176)}

# Where the side jacks of the kit's faces are (centre height, in face units): compact boxes 303, EMBER 199.
KIT_JACKS = {'tn1': 303, 'clamp': 303, 'ember': 199}

def jack_y(P, k):
    """Height of a pedal's side jacks."""
    if k in KIT_JACKS:
        return P[k][1] + round(KIT_JACKS[k] * P[k][2] / kit.W)
    return P[k][1] + (72 if k in ('warp', 'howl') else 40)

def kit_pedals(P, rest=False):
    """TN-1, CLAMP and EMBER drawn with the pedal kit at their place. `rest`: the TN-1 unlit, as on
    the board when the tuner is closed."""
    state = None if rest else dict(lit={-3}, digit='E', flat_arrow=True, check=True)
    faces = {'tn1': tn1.face(state), 'clamp': clamp_pedal(), 'ember': ember_pedal()}
    return ''.join(kit.place(faces[k], P[k][0], P[k][1], P[k][2]) for k in faces)

def floor(W, y0, y1):
    g = [f'<rect x="0" y="{y0}" width="{W}" height="{y1-y0}" fill="url(#rails)"/>', f'<rect x="0" y="{y1-8}" width="{W}" height="8" fill="#000" opacity=".55"/>']
    t = y0 + 34
    P = pedal_rects(y0)
    jy = lambda k: jack_y(P, k)
    # DC power cables first (behind)
    for k, (x, y, w, h) in P.items(): g.append(dc_jack(x + w*0.5, y))
    parts, ends = [], {}
    for k, (x, y, w, h) in P.items():
        if k != 'clamp' or True:
            s, e = plug(x, jy(k), 'l'); parts.append(s); ends[(k, 'l')] = e
        if k != 'split':
            s, e = plug(x+w, jy(k), 'r'); parts.append(s); ends[(k, 'r')] = e
    # input cable from off-board
    ex, ey = ends[('tn1', 'l')]
    g.append(cable(f'M{ex} {ey} C {ex} {ey+80}, {ex-60} {ey+60}, -20 {ey+40}'))
    order = ['tn1', 'clamp', 'ember', 'anvil', 'warp', 'howl', 'split']
    for a, b in zip(order, order[1:]):
        g.append(loop(ends[(a, 'r')], ends[(b, 'l')], depth=58))
    g.append(f'<g filter="url(#drop)">{kit_pedals(P)}</g>')
    x, y, w, h = P['anvil']; g.append(stomp(x, y, w, h, 'var(--gear-anvil)', 'ANVIL', [('LEVEL', .55), ('GAIN', .8), ('LOW', .6), ('HIGH', .45)], 'var(--ember-500)', on=False, finish='hammer', toggles=[('TIGHT', True), ('MID+', False)]))
    x, y, w, h = P['warp']; g.append(treadle(x, y, w, h, 'var(--gear-brass)', 'WARP', 'var(--gear-ink)', display_text='+12', knob_v=.7))
    x, y, w, h = P['howl']; g.append(treadle(x, y, w, h, 'var(--gear-anvil)', 'HOWL', 'var(--ink-100)', chrome_strip=True, on=False))
    x, y, w, h = P['split']; g.append(splitter(x, y, w, h, 'var(--gear-steel)', 'var(--gear-ink)'))
    g.extend(parts)
    # SPLIT outputs on the bottom edge
    x, y, w, h = P['split']
    sa, ea = plug_down(x+28, y+h); sb, eb = plug_down(x+w-28, y+h)
    g.append(sa + sb)
    return ''.join(g), (ea, eb)

def amp_rects(W, y0):
    """x, y, w, h of the two heads and their cabs on a stage that starts at y0."""
    hw, hh = 548, 180; ax, bx = 32, W-32-548; hy = y0 + 30
    cy = hy + hh + 8
    return {'amp_a': (ax, hy, hw, hh), 'amp_b': (bx, hy, hw, hh), 'cab_a': (ax, cy, hw, 170), 'cab_b': (bx, cy, hw, 170)}

def stage(W, y0, y1, outs):
    g = [f'<rect x="0" y="{y0}" width="{W}" height="{y1-y0}" style="fill:var(--bg-000)"/>']
    hw, hh = 548, 180; ax, bx = 32, W-32-548; hy = y0 + 30
    cy = hy + hh + 8
    g.append(cab(ax, cy, hw, 170, 'forge', (0.35, 0.45)))
    g.append(cab(bx, cy, hw, 170, 'sovereign', (0.62, 0.5)))
    fa, ja = amp_forge(ax, hy, hw, hh, 'A', hover=(0, '7.2'))
    fb, jb = amp_sovereign(bx, hy, hw, hh, 'B')
    g.append(fa + fb)
    g.append(f'<rect x="0" y="{y1-30}" width="{W}" height="30" fill="url(#fadeDown)"/>')
    (ea, eb) = outs
    g.append(cable(f'M{ea[0]} {ea[1]} C {ea[0]} {y0+26}, {W/2+30} {y0-4}, {W/2} {y0+30} S {W/2} {ja[1]-30}, {W/2-6} {ja[1]-6} S {ja[0]+18} {ja[1]}, {ja[0]} {ja[1]}'))
    g.append(cable(f'M{eb[0]} {eb[1]} C {eb[0]} {y0+20}, {W-30} {y0+4}, {W-16} {y0+40} S {W-14} {jb[1]-20}, {W-24} {jb[1]-4} S {jb[0]+18} {jb[1]}, {jb[0]} {jb[1]}'))
    g.append(plug_front(*ja) + plug_front(*jb))
    return ''.join(g)

def rack_frame(W, y0, y1):
    """The empty rack: back panel, top line, the two rails."""
    g = [f'<rect x="0" y="{y0}" width="{W}" height="{y1-y0}" fill="#0a0d12"/>', f'<line x1="0" y1="{y0+.5}" x2="{W}" y2="{y0+.5}" style="stroke:var(--line-100)"/>']
    for rx in (24, W-40): g.append(f'<rect x="{rx}" y="{y0+8}" width="16" height="{3*58+4}" rx="2" fill="url(#chromeLin)" opacity=".55"/>')
    return ''.join(g)

def rack(W, y0, y1):
    g = [rack_frame(W, y0, y1)]
    ux, uw, uh, uy = 30, W-60, 50, y0+14
    g.append(rack_unit(ux, uy, uw, uh, 'BLEND', [('A LEVEL', .75), ('A PAN', .15), ('B LEVEL', .7), ('B PAN', .85)], toggles=[('\u00d8 B', True)]))
    g.append(rack_unit(ux, uy+58, uw, uh, 'DRIFT', [('TIME', .5), ('REPEATS', .35), ('MIX', .25), ('WIDTH', .8)], disp='375MS', toggles=[('SYNC', True)]))
    g.append(rack_unit(ux, uy+116, uw, uh, 'VAULT', [('DECAY', .55), ('PRE', .3), ('TONE', .45), ('MIX', .2)], disp='2.4 S', toggles=[('SHIMMER', False)]))
    return ''.join(g)

def amp_input(x, y, w, h):
    """The input jack of amp_forge(x, y, w, h), where the guitar cable plugs in."""
    py, ph = y + h*0.44 + 20, h*0.56 - 30
    return (x + w - 28, py + ph/2 + 8)

# ---------- the plugin's window ----------
# Its zones and its gear: three pedals and one amp, larger than on the mockup, which keeps its own geometry
# above. Pedals and amp are laid out in their own units (the mockup's sizes) and drawn at these scales; the
# export rasterises them at the size they have in the window.
FLOOR, STAGE = (56, 430), (430, 870)     # y0, y1
PEDAL_SCALE, AMP_SCALE = 1.5, 1.2
BOARD_AT = (-4, 112)                     # where the board's (0, 0) is in the window
BOARD = {'tn1': (60, 0, 100, 177), 'clamp': (206, 0, 100, 177), 'ember': (352, 0, 100, 177)}   # board units
HEAD, CAB = (548, 180), (548, 170)       # amp units
HEAD_AT = (round((1200 - HEAD[0]*AMP_SCALE)/2, 3), 474)   # centred
CAB_AT = (HEAD_AT[0], 700)               # it leaves by the bottom of the window

def placed(svg, at, scale):
    """`svg`, drawn in its own units, at `at` in the window."""
    return f'<g transform="translate({at[0]} {at[1]}) scale({scale})">{svg}</g>'

def in_window(x, y, at, scale):
    """Where the point (x, y) of a drawing placed(svg, at, scale) falls in the window."""
    return round(at[0] + x*scale, 3), round(at[1] + y*scale, 3)

def board_rects():
    """x, y, w, h of the plugin's pedals in the window, whole pixels."""
    return {k: (*(round(v) for v in in_window(x, y, BOARD_AT, PEDAL_SCALE)), int(w*PEDAL_SCALE), int(h*PEDAL_SCALE))
            for k, (x, y, w, h) in BOARD.items()}

def tn1_outputs(P):
    """Heights of the TN-1's two output jacks on the board (rule R42): OUTPUT, then BYPASS below it."""
    x, y, w, h = P['tn1']
    return {name: y + round(jy * w / kit.W) for name, jy in tn1.JACK_Y.items()}

def with_room(svg, blur, deviation):
    """`svg` with gear2's filter `blur` (a Gaussian of that standard deviation) given all the room it needs.
    gear2's stays within the shape's own box and a little around it, which cuts the blur of a thin shape
    (a cable that hangs straight down, a tube): at the window's scales, the cut shows."""
    return (f'<defs><filter id="{blur}Room" filterUnits="userSpaceOnUse" x="-100" y="-100" width="1400" height="1100">'
            f'<feGaussianBlur stdDeviation="{deviation}"/></filter></defs>' + svg.replace(f'#{blur})', f'#{blur}Room)'))

def cables_step3(bypass=False):
    """The cables of the plugin's step 3: guitar into the TN-1, then CLAMP, EMBER and FORGE A. The TN-1's
    cable to CLAMP leaves from its OUTPUT jack, or from its BYPASS jack with `bypass`; the other jack shows its
    bare nut. Returns (behind, front), in the window: the cables run behind the pedals, the plugs sit in front
    of them."""
    P = BOARD
    behind, front, ends = [], [], {}
    chain = ('tn1', 'clamp', 'ember')
    outs = tn1_outputs(P)
    assert outs['output'] == jack_y(P, 'tn1')
    for k in chain:
        x, y, w, h = P[k]
        behind.append(dc_jack(x + w*0.5, y))
        for side, jx in (('l', x), ('r', x + w)):
            jy = jack_y(P, k)
            if (k, side) == ('tn1', 'r'):
                front.extend(jack_nut(jx + 3, oy) for oy in outs.values())
                jy = outs['bypass' if bypass else 'output']
            s, e = plug(jx, jy, side); front.append(s); ends[(k, side)] = e
    ex, ey = ends[('tn1', 'l')]
    behind.append(cable(f'M{ex} {ey} C {ex} {ey+80}, {ex-60} {ey+60}, -20 {ey+40}'))
    for a, b in zip(chain, chain[1:]):
        behind.append(loop(ends[(a, 'r')], ends[(b, 'l')], depth=58))
    # EMBER's output crosses the board to the right, runs down beside the head and comes into FORGE A's input
    # from the right, clear of its controls.
    sx, sy = in_window(*ends[('ember', 'r')], BOARD_AT, PEDAL_SCALE)
    jx, jy = in_window(*amp_input(0, 0, *HEAD), HEAD_AT, AMP_SCALE)
    amp = cable(f'M{f(sx)} {f(sy)} C {f(sx)} {f(sy+190)}, {f(sx+250)} {f(sy+120)}, {f(jx+70)} {STAGE[0]+60} '
                f'S {f(jx+60)} {f(jy)}, {f(jx)} {f(jy)}', w=9)
    return (with_room(placed(''.join(behind), BOARD_AT, PEDAL_SCALE) + amp, 'cableShadow', 3),
            placed(''.join(front), BOARD_AT, PEDAL_SCALE) + placed(plug_front(0, 0), (jx, jy), AMP_SCALE))

FADE_DOWN = '<linearGradient id="fadeDown" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#080b10" stop-opacity="0"/><stop offset="1" stop-color="#080b10"/></linearGradient>'

def window(W=1200, H=870):
    defs = DEFS.replace('</defs>', FADE_DOWN + '</defs>')
    fl, outs = floor(W, 56, 338)
    body = fl + stage(W, 338, 672, outs) + rack(W, 672, H) + topbar(W)
    return (f'<svg viewBox="0 0 {W} {H}" width="{W}" height="{H}" role="img" aria-label="Boréal plugin window mockup" '
            f'style="display:block;border-radius:14px;overflow:hidden;background:var(--bg-000)">{defs}{body}</svg>')
