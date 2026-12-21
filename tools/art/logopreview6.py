import sys, os; sys.path.insert(0, os.path.dirname(__file__))
from gear2 import DEFS
from logo5 import logo_a2, logo_a1
from logo6 import icon6
ROOT = sys.argv[1]
W, H = 1180, 560
def cap(x, y, s): return f'<text x="{x}" y="{y}" style="font-family:var(--font-sans);font-size:12px;font-weight:600;fill:var(--ink-300)">{s}</text>'
b = []
b.append(cap(20, 18, 'Logo : la plaque émaillée'))
b.append(f'<rect x="20" y="28" width="560" height="170" rx="6" fill="#151413" filter="url(#tolex)"/><rect x="32" y="40" width="536" height="146" rx="3" fill="url(#saltpepper)"/>')
b.append(logo_a2(300, 113, 330, 88, 64))
b.append(f'<rect x="600" y="28" width="560" height="170" rx="6" fill="#151413" filter="url(#tolex)"/><rect x="612" y="40" width="536" height="146" rx="3" fill="url(#grilleBlack)"/>')
b.append(logo_a2(880, 113, 330, 88, 64))
b.append(cap(20, 236, 'Icône'))
b.append(f'<rect x="20" y="246" width="1140" height="210" rx="6" style="fill:var(--bg-100)"/>')
b.append(icon6(140, 351, 160, 'a'))
b.append(f'<rect x="268" y="303" width="96" height="96" rx="22" fill="#0e131a" stroke="#1f2731"/>' + icon6(316, 351, 80, 'b'))
b.append(icon6(430, 351, 64, 'c') + icon6(510, 351, 48, 'd') + icon6(572, 351, 32, 'e') + icon6(614, 351, 24, 'f') + icon6(646, 351, 16, 'g'))
b.append(cap(700, 300, 'En contexte'))
b.append(f'<rect x="700" y="312" width="430" height="80" rx="8" fill="#080b10" stroke="#1f2731"/>' + icon6(736, 352, 40, 'h') + logo_a2(880, 352, 200, 54, 38))
b.append(cap(20, 490, 'Le script seul, pour les petits espaces'))
b.append(f'<rect x="20" y="500" width="300" height="50" rx="6" style="fill:var(--bg-100)"/>' + logo_a1(48, 535, 30, 'cream'))
svg = f'<svg viewBox="0 0 {W} {H}" width="{W}" height="{H}" role="img" aria-label="Boréal logo and icon" style="display:block">{DEFS}{"".join(b)}</svg>'
open(os.path.join(ROOT, 'project/components/Logo/preview.html'), 'w').write(
 f'<!-- @dsCard group=Brand height={H+32} width={W+32} page subtitle="The enamel plate and its icon" -->\n<!doctype html>\n<html><head><meta charset="utf-8"></head><body style="margin:0;background:var(--bg-000)">\n<div style="padding:16px;background:var(--bg-000)">{svg}</div>\n</body></html>\n')
