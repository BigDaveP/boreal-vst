"""The speaker cabinet and the microphone in front of it, at their size in the window (412 x 404).

A closed cabinet with four 12-inch speakers: covered box, piping, a recessed cloth stretched over the
baffle, the speakers seen through it. The microphone is a separate drawing, so that it can be moved; the plugin draws its stand and cable.
"""
import math

from gear2 import corners

W, H = 412, 404
EDGE = 17                      # width of the covered frame around the cloth
SPEAKER = 82                   # radius of a speaker's frame

DEFS = '''
<pattern id="cab-weave" width="4" height="4" patternUnits="userSpaceOnUse">
<rect width="4" height="4" fill="#0d0e10"/>
<path d="M0 .5 H2 M2 2.5 H4" stroke="#33363b" stroke-width="1"/><path d="M2.5 0 V2 M.5 2 V4" stroke="#23262a" stroke-width="1"/>
<rect x="3" y="0" width="1" height="1" fill="#4a4e55" opacity=".5"/></pattern>
<filter id="cab-slub" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".012 .55" numOctaves="2" seed="9"/>
<feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  .55 0 0 0 -.22"/></filter>
<filter id="cab-hide" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".42" numOctaves="3" seed="21" result="n"/>
<feDiffuseLighting in="n" surfaceScale="1.5" diffuseConstant="1.05" lighting-color="#4b4d52" result="l"><feDistantLight azimuth="235" elevation="52"/></feDiffuseLighting>
<feComposite in="l" in2="SourceAlpha" operator="in"/></filter>
<linearGradient id="cab-side" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".16"/><stop offset=".03" stop-color="#fff" stop-opacity=".03"/>
<stop offset=".6" stop-color="#000" stop-opacity=".1"/><stop offset="1" stop-color="#000" stop-opacity=".55"/></linearGradient>
<linearGradient id="cab-light" x1="0" y1="0" x2=".35" y2="1"><stop offset="0" stop-color="#cfdcec" stop-opacity=".17"/><stop offset=".45" stop-color="#cfdcec" stop-opacity=".03"/>
<stop offset="1" stop-color="#000" stop-opacity=".42"/></linearGradient>
<linearGradient id="cab-pipe" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#c9cdd2"/><stop offset=".5" stop-color="#7e848b"/><stop offset="1" stop-color="#4c5157"/></linearGradient>
<radialGradient id="cab-cone" cx=".5" cy=".42" r=".56"><stop offset="0" stop-color="#08090a"/><stop offset=".3" stop-color="#1b1d20"/><stop offset=".78" stop-color="#3c4046"/><stop offset="1" stop-color="#24272b"/></radialGradient>
<radialGradient id="cab-cap" cx=".4" cy=".32" r=".75"><stop offset="0" stop-color="#7a8088"/><stop offset=".45" stop-color="#3a3e44"/><stop offset="1" stop-color="#101214"/></radialGradient>
<radialGradient id="cab-room" cx=".5" cy=".35" r=".75"><stop offset="0" stop-color="#141a22"/><stop offset="1" stop-color="#05070a"/></radialGradient>
<filter id="cab-soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="7"/></filter>
<filter id="cab-soft2" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="2.2"/></filter>
<linearGradient id="mic-body" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1a1c1f"/><stop offset=".16" stop-color="#6d737b"/><stop offset=".3" stop-color="#3a3e44"/><stop offset=".62" stop-color="#17191c"/><stop offset=".88" stop-color="#0a0b0c"/><stop offset="1" stop-color="#2c2f34"/></linearGradient>
<linearGradient id="mic-steel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#62676e"/><stop offset=".2" stop-color="#f3f5f7"/><stop offset=".45" stop-color="#a9afb6"/><stop offset=".7" stop-color="#565b62"/><stop offset="1" stop-color="#b9bec4"/></linearGradient>
<pattern id="mic-mesh" width="2.6" height="2.6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="2.6" height="2.6" fill="#0b0c0e"/><path d="M0 .5 H2.6 M.5 0 V2.6" stroke="#8b929b" stroke-width=".75"/></pattern>
<linearGradient id="mic-round" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity=".5"/><stop offset=".25" stop-color="#fff" stop-opacity=".22"/><stop offset=".55" stop-color="#000" stop-opacity=".1"/><stop offset="1" stop-color="#000" stop-opacity=".7"/></linearGradient>
'''


def speakers():
    """The centres of the four speakers. The plugin's sound has them too (cab/mic.rs, in cm)."""
    x0, x1 = EDGE + 7 + SPEAKER + 14, W - EDGE - 7 - SPEAKER - 14
    y0, y1 = EDGE + 7 + SPEAKER + 11, H - EDGE - 7 - SPEAKER - 11
    return [(x, y) for y in (y0, y1) for x in (x0, x1)]


def _speaker(cx, cy):
    """A guitar speaker: steel frame and its screws, corrugated edge, ribbed paper cone, dust cap."""
    r = SPEAKER
    g = [f'<circle cx="{cx}" cy="{cy + 3}" r="{r + 3}" fill="#000" opacity=".8" filter="url(#cab-soft2)"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="#4a4e54"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r - 1.2}" fill="none" stroke="#8c929a" stroke-width="1.4"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r - 8}" fill="#0c0d0f"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r - 11}" fill="url(#cab-cone)"/>']
    for k in range(3):
        g.append(f'<circle cx="{cx}" cy="{cy}" r="{r - 12 - 3 * k}" fill="none" stroke="{("#5b6067", "#15171a")[k % 2]}" stroke-width="1.5"/>')
    for k in range(4):
        g.append(f'<circle cx="{cx}" cy="{cy}" r="{31 + 8.5 * k}" fill="none" stroke="#000" stroke-opacity=".35" stroke-width="1.1"/>'
                 f'<circle cx="{cx}" cy="{cy + .9}" r="{31 + 8.5 * k}" fill="none" stroke="#fff" stroke-opacity=".08" stroke-width=".9"/>')
    g.append(f'<circle cx="{cx}" cy="{cy}" r="21.5" fill="#050506"/><circle cx="{cx}" cy="{cy}" r="20" fill="url(#cab-cap)"/>')
    for k in range(8):
        a = math.radians(22.5 + 45 * k)
        x, y = cx + (r - 4.6) * math.cos(a), cy + (r - 4.6) * math.sin(a)
        g.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="2.3" fill="#b9bec5"/><circle cx="{x:.1f}" cy="{y:.1f}" r=".9" fill="#1b1d20"/>')
    return ''.join(g)


def box():
    """The cabinet, without its shadow on the ground."""
    x, y, w, h = EDGE, EDGE, W - 2 * EDGE, H - 2 * EDGE
    ix, iy, iw, ih = x + 5, y + 5, w - 10, h - 10
    g = ['<g>',
         f'<rect width="{W}" height="{H}" rx="9" fill="#0f1012"/><rect width="{W}" height="{H}" rx="9" fill="#000" filter="url(#cab-hide)" opacity=".62"/>',
         f'<rect width="{W}" height="{H}" rx="9" fill="url(#cab-side)"/>',
         f'<rect x=".8" y=".8" width="{W - 1.6}" height="{H - 1.6}" rx="8.4" fill="none" stroke="#fff" stroke-opacity=".12" stroke-width="1.2"/>',
         # the front is set back: the frame's inner edge catches the light at the bottom
         f'<rect x="{x - 2}" y="{y - 2}" width="{w + 4}" height="{h + 4}" rx="5" fill="#000"/>',
         f'<path d="M{x} {y + h + 1.4} H{x + w}" stroke="#5c6168" stroke-opacity=".7" stroke-width="1.2"/>',
         f'<rect x="{x + 1.6}" y="{y + 1.6}" width="{w - 3.2}" height="{h - 3.2}" rx="4.5" fill="none" stroke="url(#cab-pipe)" stroke-width="2.6"/>',
         f'<clipPath id="cab-in"><rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" rx="2.5"/></clipPath><g clip-path="url(#cab-in)">',
         f'<rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" fill="#101113"/>']
    g += [_speaker(*c) for c in speakers()]
    g += [f'<rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" fill="url(#cab-weave)" opacity=".7"/>',
          f'<rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" fill="#fff" filter="url(#cab-slub)" opacity=".10"/>',
          f'<rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" fill="url(#cab-light)"/>',
          f'<rect x="{ix - 6}" y="{iy - 6}" width="{iw + 12}" height="{ih + 12}" fill="none" stroke="#000" stroke-width="16" opacity=".75" filter="url(#cab-soft)"/>',
          '</g>', corners(0, 0, W, H, 26), '</g>']
    return ''.join(g)


def ground(x, y):
    """Its shadow on the ground and its feet, for a cabinet at (x, y)."""
    feet = ''.join(f'<rect x="{x + fx}" y="{y + H - 2}" width="30" height="9" rx="2.5" fill="#08090a" stroke="#24272b" stroke-width=".8"/>' for fx in (30, W - 60))
    return (f'<ellipse cx="{x + W / 2}" cy="{y + H + 6}" rx="{W / 2 + 14}" ry="13" fill="#000" opacity=".85" filter="url(#cab-soft)"/>' + feet)


ANGLE = 58                     # the microphone comes from below, on the right: never over the amp's head
_TURN = (math.cos(math.radians(ANGLE)), math.sin(math.radians(ANGLE)))


def _along(d):
    """The point of the microphone's axis `d` px behind its tip."""
    return round(d * _TURN[0], 1), round(d * _TURN[1], 1)


CLIP, TAIL = _along(81), _along(159)      # where the boom holds it and where its cable leaves, from the tip


def mic_shadow():
    """Of the microphone, right under it; the plugin moves it away as the microphone leaves the cloth."""
    return (f'<g transform="rotate({ANGLE})" filter="url(#cab-soft2)">'
            '<path d="M2 -11 H34 V-9 H150 V9 H34 V11 H2 Z" fill="#000"/></g>')


def mic():
    """A dynamic microphone; the tip of its grille is at (0, 0)."""
    ribs = ''.join(f'<path d="M{x} -11.6 V11.6" stroke="#000" stroke-opacity=".45" stroke-width="1"/>' for x in (109, 113, 117))
    return (f'<g transform="rotate({ANGLE}) scale(1 -1)">'       # lit from the left, as the cabinet
            '<path d="M3 -10.5 Q-1.5 0 3 10.5 L31 12.5 V-12.5 Z" fill="url(#mic-mesh)" stroke="#050506" stroke-width="1"/>'
            '<path d="M3 -10.5 Q-1.5 0 3 10.5 L31 12.5 V-12.5 Z" fill="url(#mic-round)"/>'
            '<rect x="30" y="-13.6" width="6.5" height="27.2" rx="1.8" fill="url(#mic-steel)" stroke="#1c1e21" stroke-width=".6"/>'
            '<path d="M36.5 -12 L44 -10.6 H122 Q126 -10.6 126 -8 V8 Q126 10.6 122 10.6 H44 L36.5 12 Z" fill="url(#mic-body)" stroke="#050506" stroke-width=".8"/>'
            + ribs +
            '<rect x="126" y="-7.4" width="15" height="14.8" rx="2" fill="url(#mic-steel)" stroke="#1c1e21" stroke-width=".6"/>'
            '<rect x="141" y="-5.6" width="18" height="11.2" rx="3.5" fill="#111214" stroke="#2b2e33" stroke-width=".7"/>'
            # the clip
            '<path d="M70 -13.4 H92 Q95 -13.4 95 -10.4 V10.4 Q95 13.4 92 13.4 H70 Q67 13.4 67 10.4 V-10.4 Q67 -13.4 70 -13.4 Z" fill="#1c1e21" stroke="#050506" stroke-width=".8"/>'
            '<rect x="69" y="-12" width="24" height="3.4" rx="1.6" fill="#fff" opacity=".16"/>'
            '<circle cx="81" cy="2" r="4.6" fill="url(#mic-steel)" stroke="#1c1e21" stroke-width=".6"/><path d="M78.4 2 H83.6" stroke="#2a2d31" stroke-width="1.2"/>'
            '</g>')
