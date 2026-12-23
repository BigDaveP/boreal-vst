import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gear2 import *
from window3 import window
ROOT = sys.argv[1]; C = os.path.join(ROOT, 'project', 'components')
def svg(w, h, body, label): return f'<svg viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{label}" style="display:block">{DEFS}{body}</svg>'
def write(comp, marker, inner, readme=None, script=''):
    d = os.path.join(C, comp); os.makedirs(d, exist_ok=True)
    open(os.path.join(d, 'preview.html'), 'w').write(f'{marker}\n<!doctype html>\n<html><head><meta charset="utf-8"></head><body style="margin:0;background:var(--bg-000)">\n<div style="padding:16px;background:var(--bg-000)">{inner}</div>\n{script}\n</body></html>\n')
    if readme: open(os.path.join(d, 'README.md'), 'w').write(readme)

# ---- Pedal
W, H = 1000, 300
body = f'<rect width="{W}" height="{H}" fill="url(#rails)"/>'
P = [('clamp', 40, 60, 100, 176), ('ember', 186, 60, 104, 176), ('anvil', 336, 60, 160, 176), ('warp', 542, 48, 128, 214), ('howl', 716, 48, 116, 214), ('split', 878, 60, 112, 176)]
jy = {k: y + (72 if k in ('warp', 'howl') else 40) for k, x, y, w, h in P}
for k, x, y, w, h in P: body += dc_jack(x+w/2, y)
ends, parts = {}, ''
for k, x, y, w, h in P:
    s_, e = plug(x, jy[k], 'l'); parts += s_; ends[(k, 'l')] = e
    if k != 'split': s_, e = plug(x+w, jy[k], 'r'); parts += s_; ends[(k, 'r')] = e
order = [p[0] for p in P]
for a, b in zip(order, order[1:]): body += loop(ends[(a, 'r')], ends[(b, 'l')], 58)
d = {p[0]: p[1:] for p in P}
x, y, w, h = d['clamp']; body += compact(x, y, w, h, 'var(--gear-steel)', 'CLAMP', [('THRESH', .35), ('DECAY', .4)], 'var(--gear-ink)')
x, y, w, h = d['ember']; body += stomp(x, y, w, h, 'var(--ember-500)', 'EMBER', [('DRIVE', .12), ('LEVEL', .85), ('TONE', .6)], 'var(--gear-ink)', knob_style='cream')
x, y, w, h = d['anvil']; body += stomp(x, y, w, h, 'var(--gear-anvil)', 'ANVIL', [('LEVEL', .55), ('GAIN', .8), ('LOW', .6), ('HIGH', .45)], 'var(--ember-500)', on=False, finish='hammer', toggles=[('TIGHT', True), ('MID+', False)])
x, y, w, h = d['warp']; body += treadle(x, y, w, h, 'var(--gear-brass)', 'WARP', 'var(--gear-ink)', display_text='+12', knob_v=.7)
x, y, w, h = d['howl']; body += treadle(x, y, w, h, 'var(--gear-anvil)', 'HOWL', 'var(--ink-100)', chrome_strip=True, on=False)
x, y, w, h = d['split']; body += splitter(x, y, w, h, 'var(--gear-steel)', 'var(--gear-ink)')
body += parts
write('Pedal', '<!-- @dsCard group="Gear" height=340 width=1040 subtitle="Five real pedal builds, patched with real plugs" -->', svg(W, H, body, 'Pedals on the board'), """# Pedal

An effect pedal seen from above, sitting on the pedalboard rails, powered and patched like a real one.

## Builds (each one copies a real construction, never a real product)
| build | proportions | what makes it real | used by |
|---|---|---|---|
| **Compact with treadle** | 100 × 176 | knobs and LED on top, the whole lower half is a hinged plate with a ribbed rubber pad and a thumbscrew | CLAMP (gate) |
| **Small die-cast box** | 104 × 176 | printed border, 3 knobs in a triangle, chrome 3PDT footswitch on its hex nut | EMBER (boost/overdrive) |
| **Wide die-cast box** | 160 × 176 | 4 knobs in a row, two mini toggles, hammertone finish | ANVIL (metal distortion) |
| **Treadle** | 116 to 128 × 214 | rocking plate on two pivot bolts, dotted rubber grip, 7-segment display or chrome toe strip | WARP (pitch shifter), HOWL (wah) |
| **Splitter** | 112 × 176 | one input on the side, A and B outputs on the bottom edge, phase toggle | SPLIT |

The proportions above are design units; the plugin window draws the pedals at 150 %.

## Hardware details (all of them, on every pedal)
- **Bevel**: light from the top left, a bright 1px edge, a darker lower right.
- **Finish**: powder coat with fine grain, or hammertone with lit relief.
- **LED** in a chrome bezel with a domed lens; lit = `ember-300` with a glow.
- **Footswitch**: hex nut, washer, knurled chrome cap.
- **DC jack** on the top edge with its thin power cable running up behind the rail.
- **Jacks** on the sides at the height of real ones, each with a **right-angle pancake plug** (chrome sleeve, black body, metal cap ring, strain relief).
- **Patch cables** hang between pedals in a soft U, with a dark jacket, a long highlight and a shadow on the board.

## Colour = the model
`gear-steel` (CLAMP, SPLIT), `ember-500` (EMBER), `gear-anvil` + `ember-500` print (ANVIL), `gear-brass` (WARP), `gear-anvil` + chrome (HOWL). Silkscreen `gear-ink` on light finishes, `ink-100` / `ember-500` on dark ones.

## Behaviour
Click the footswitch (or the treadle plate on a compact) to toggle. Drag a pedal to move it: the cables re-route. Rock a treadle with the mouse wheel or a MIDI expression pedal. Right-click: *Duplicate, Remove, MIDI learn*.
""")

# ---- AmpPanel
W, H = 1180, 230
body = f'<rect width="{W}" height="{H}" style="fill:var(--bg-000)"/>'
fa, _ = amp_forge(12, 30, 560, 180, 'A'); fb, _ = amp_sovereign(608, 30, 560, 180, 'B')
write('AmpPanel', '<!-- @dsCard group="Gear" height=270 width=1220 subtitle="Two amp families with their own personality" -->', svg(W, H, fa+fb, 'Amp heads'), """# AmpPanel

An amp head seen from the front, built like the real thing: tolex box, chrome corners, leather handle, a lit front, a control panel full of hardware.

## FORGE: American high-gain
- Full-width **diamond-plate** front with a framed bevel, the name as a **raised chrome italic badge** with a chrome underline.
- **Black anodised panel** with white silkscreen: power jewel and toggle, **three channel buttons** (I, II, III) each with its lamp (`aurora-400`, amber, red), six knurled chrome knobs with tick rings, a **5-band graphic EQ** of chrome sliders set in a V, input on the right.
- Personality: dense, technical, aggressive: the "modern metal" amp.

## Sovereign: British crunch and lead
- **Salt-and-pepper grille** framed by **cream piping**, a big **cream script logo** with a swash underline, raised.
- **Brushed gold panel**, black silkscreen: mains jewel, POWER and STANDBY toggles, six black knobs with gold caps (Presence first, like vintage British heads), two inputs I and II.
- Personality: warm, vintage, a bit proud.

## Shared rules
- **Tube glow**: when the amp is on, a soft `ember-500` glow shows through the front, as if you could see the valves. Off = no glow, jewel dark.
- **A / B** badge on the front: which side of SPLIT feeds it.
- Click the logo to change the model; values appear only while turning a knob (VFD bubble).
- Original names and logos only. Same *kind* of front as the real families, never a copy of a real brand's logo or exact layout.
""")

# ---- Cab
W, H = 1180, 200
body = f'<rect width="{W}" height="{H}" style="fill:var(--bg-000)"/>' + cab(12, 14, 560, 176, 'forge', (0.35, 0.45)) + cab(608, 14, 560, 176, 'sovereign', (0.62, 0.5))
write('Cab', '<!-- @dsCard group="Gear" height=240 width=1220 subtitle="Cabinets with a real dynamic mic" -->', svg(W, H, body, 'Cabinets and microphones'), """# Cab

The speaker cabinet under each head: matching grille, chrome corners, the speakers showing through the cloth, and a real instrument microphone on a stand.

- **Microphone**: side view of a dynamic mic: mesh grille head, chrome ring, matte black body with a highlight, XLR end, stand clip and boom. It is the control: drag it across the cone (centre = brighter, edge = darker), scroll to move it closer or further.
- Grille: black cloth with a chrome frame under FORGE, salt-and-pepper with cream piping under Sovereign.
- Right-click the mic: dynamic, ribbon or condenser, or add a second one. Right-click the cab: load your own IR (`.wav`).
""")

# ---- Rack
W, H = 1180, 190
body = f'<rect width="{W}" height="{H}" fill="#0a0d12"/>'
for rx in (8, W-24): body += f'<rect x="{rx}" y="6" width="16" height="178" rx="2" fill="url(#chromeLin)" opacity=".55"/>'
body += rack_unit(14, 10, W-28, 50, 'BLEND', [('A LEVEL', .75), ('A PAN', .15), ('B LEVEL', .7), ('B PAN', .85)], toggles=[('\u00d8 B', True)])
body += rack_unit(14, 68, W-28, 50, 'DRIFT', [('TIME', .5), ('REPEATS', .35), ('MIX', .25), ('WIDTH', .8)], disp='375MS', toggles=[('SYNC', True)])
body += rack_unit(14, 126, W-28, 50, 'VAULT', [('DECAY', .55), ('PRE', .3), ('TONE', .45), ('MIX', .2)], disp='2.4 S', toggles=[('SHIMMER', False)])
write('Rack', '<!-- @dsCard group="Gear" height=230 width=1220 subtitle="Stereo rack with VFD displays" -->', svg(W, H, body, 'Rack units'), """# Rack

19-inch rack units after the two amps: the stereo mix, delays and reverbs, as in a studio.

The plugin window has no rack until a rack effect exists; it will come back as a folding drawer.

- **BLEND** first: level and pan of amp A and B, phase flip of B.
- **DRIFT** (delay), **VAULT** (reverb), then modulation and the looper.
- Each time unit has a **VFD display** (5×7 dot matrix, `aurora-400`) showing the one value that matters: `375MS`, `1/4`, `2.4 S`.
- Anodised brushed face, chrome ears with slotted holes, labels above the knobs, power jewel on the right (click to bypass). Drag to reorder.
""")

# ---- VU meter (animated)
W, H = 520, 150
body = f'<rect width="{W}" height="{H}" rx="10" fill="#0a0d12"/>' + vu(30, 22, 210, 100, 0.45, 'IN', 'vu') + vu(280, 22, 210, 100, 0.68, 'OUT', 'vu')
write('VUMeter', '<!-- @dsCard group="Feedback" height=190 width=560 subtitle="Analog VU with real needle ballistics (live)" -->', svg(W, H, body, 'Input and output VU meters'), """# VUMeter

Analog VU meters for input and output: cream face lit from below, chrome bezel, black needle that moves like a real one.

## Ballistics (the needle has momentum)
- The needle is a **damped spring**, not a bar that jumps: natural frequency 16.7 rad/s, damping ratio 0.8. That gives the standard VU feel: about **300 ms** to reach a new level, about **1.5 % overshoot**, and a smooth fall.
- It follows the RMS level (300 ms window), never the peak. A separate peak lamp can be added for clipping.
- Scale: −20 to +3 VU, the red arc from 0 VU. 0 VU = −18 dBFS by default (settable in settings).
- **Reduce motion** on: the needle jumps to its value without the spring.
- In the plugin: computed on the UI thread at 60 fps from the level the audio thread publishes; the same model drives the tuner needle (slower: 8 rad/s, damping 1.0).

The preview animates with a simulated guitar (a strum, then it rings out).
""", script=VU_SCRIPT)

# ---- PluginWindow
open(os.path.join(C, 'PluginWindow', 'preview.html'), 'w').write('<!-- @dsCard group="Pages" height=910 width=1240 page subtitle="Full plugin window, mockup v3 (VU meters live)" -->\n<!doctype html>\n<html><head><meta charset="utf-8"></head><body style="margin:0;padding:20px;background:var(--bg-000)">\n' + window() + '\n' + VU_SCRIPT + '\n</body></html>\n')
print('ok')
