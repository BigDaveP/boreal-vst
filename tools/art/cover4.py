"""Cover: a close-up of an amp front at night. Tolex, piping, grille cloth lit from behind by the
tubes, the chrome script badge, the gold panel cropped at the bottom. No illustration, only gear."""
import sys, os; sys.path.insert(0, os.path.dirname(__file__))
from gear2 import DEFS, knob, jewel, silk, f
from logo5 import logo_a2
ROOT = sys.argv[1]
W, H = 960, 288
defs = DEFS.replace('</defs>', '''
<radialGradient id="cvGlow" cx="50%" cy="50%" r="50%"><stop offset="0" stop-color="#ff7a1a" stop-opacity=".55"/><stop offset=".45" stop-color="#ff7a1a" stop-opacity=".16"/><stop offset="1" stop-color="#ff7a1a" stop-opacity="0"/></radialGradient>
<radialGradient id="cvVig" cx="45%" cy="45%" r="75%"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".75"/></radialGradient>
<linearGradient id="cvGold" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e6cd8e"/><stop offset=".5" stop-color="#c9a55a"/><stop offset="1" stop-color="#9c7c3a"/></linearGradient>
</defs>''')
b = [f'<rect width="{W}" height="{H}" fill="#151413" filter="url(#tolex)"/>']
gx, gy, gw, gh = -20, 26, W + 40, 196
b.append(f'<rect x="{gx}" y="{gy}" width="{gw}" height="{gh}" rx="6" fill="url(#saltpepper)"/>')
for cx in (560, 660, 760, 860):
    b.append(f'<ellipse cx="{cx}" cy="{gy+gh*0.55}" rx="90" ry="120" fill="url(#cvGlow)"/>')
b.append(f'<rect x="{gx}" y="{gy}" width="{gw}" height="{gh}" rx="6" fill="none" style="stroke:var(--gear-cream)" stroke-width="3"/>')
b.append(f'<rect x="{gx+3}" y="{gy+3}" width="{gw-6}" height="{gh-6}" rx="4" fill="none" stroke="#000" stroke-opacity=".45" stroke-width="2"/>')
b.append(logo_a2(250, 124, 400, 108, 80))
# gold panel, cropped by the bottom edge
py = gy + gh + 18
b.append(f'<rect x="-10" y="{py}" width="{W+20}" height="80" rx="3" fill="url(#cvGold)"/><rect x="-10" y="{py}" width="{W+20}" height="80" fill="#fff" opacity=".2" filter="url(#brushed)"/>')
b.append(f'<line x1="0" y1="{py+.5}" x2="{W}" y2="{py+.5}" stroke="#fff3cf" stroke-opacity=".7"/>')
for i, (lab, v) in enumerate([('PRESENCE', .6), ('BASS', .45), ('MIDDLE', .7), ('TREBLE', .55), ('MASTER', .4), ('GAIN', .85)]):
    x = 420 + i*84
    b.append(silk(x, py + 13, lab, 7.5, 'var(--gear-ink)'))
    b.append(knob(x, py + 40, 17, v, 'gold'))
b.append(jewel(330, py + 38, 7))
b.append(f'<rect width="{W}" height="{H}" fill="url(#cvVig)"/>')
svg = f'<svg viewBox="0 0 {W} {H}" width="{W}" height="{H}" role="img" aria-label="Boréal: the badge on an amp front, lit by its tubes" style="display:block">{defs}{"".join(b)}</svg>'
open(os.path.join(ROOT, 'project/components/Cover/preview.html'), 'w').write(
 f'<!-- @dsCard height=288 -->\n<!doctype html>\n<html><head><meta charset="utf-8"></head><body style="margin:0;background:var(--bg-000)">\n{svg}\n</body></html>\n')
