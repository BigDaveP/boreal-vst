"""The materials of the road case, as seamless PNG tiles in data URIs: egg-crate foam, carpet, laminate.

Each is a height map lit from the top left, so they agree with the rest of the art.
"""
import base64
import struct
import zlib

import numpy as np


def png(rgb):
    """8-bit RGB or RGBA array -> data URI."""
    h, w, n = rgb.shape
    raw = b''.join(b'\0' + rgb[y].tobytes() for y in range(h))
    chunk = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    head = struct.pack('>IIBBBBB', w, h, 8, {3: 2, 4: 6}[n], 0, 0, 0)
    data = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', head) + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b'')
    return 'data:image/png;base64,' + base64.b64encode(data).decode()


def grain(h, w, seed, lo, hi):
    """Seamless noise between `lo` and `hi` cycles per pixel, standard deviation 1."""
    spectrum = np.fft.fft2(np.random.default_rng(seed).standard_normal((h, w)))
    r = np.hypot(np.fft.fftfreq(h)[:, None], np.fft.fftfreq(w)[None])
    n = np.fft.ifft2(spectrum * ((r >= lo) & (r <= hi))).real
    return n / n.std()


def lit(height, depth, light=(-.5, -.62, .6)):
    """Light from the top left on a seamless height map; 1 on the flat."""
    dx, dy = ((np.roll(height, -1, a) - np.roll(height, 1, a)) / 2 * depth for a in (1, 0))
    light = np.array(light) / np.linalg.norm(light)
    return np.clip((-dx * light[0] - dy * light[1] + light[2]) / np.sqrt(dx ** 2 + dy ** 2 + 1), 0, None) / light[2]


def tint(value, color):
    base = np.array([int(color[i:i + 2], 16) for i in (1, 3, 5)], float)
    return np.clip(value[..., None] * base, 0, 255).round().astype(np.uint8)


def foam(w=76, h=60, color='#4a5057'):
    """Egg-crate foam: rows of rounded peaks, each row half a step along; the hollows are dark."""
    y, x = np.mgrid[0:h, 0:w].astype(float)
    height = (np.sin(2 * np.pi * x / w) * np.sin(2 * np.pi * y / h) + 1) / 2
    hollow = .14 + .86 * height ** 1.1
    value = hollow * (.35 + .65 * lit(height, 24, (-.2, -.75, .62))) + .045 * grain(h, w, 3, .2, .5)
    return png(tint(value, color))


def overlay(value):
    """Lightens and darkens what it covers: `value` 0 is neutral."""
    a = np.clip(np.abs(value), 0, 1)
    c = np.where(value > 0, 255, 0)
    return png(np.stack([c, c, c, (a * 255).round()], -1).astype(np.uint8))


def carpet(n=256):
    """Short pile: fine tufts, and the broad nap a hand leaves in it."""
    return overlay(.085 * grain(n, n, 7, .22, .5) + .045 * grain(n, n, 9, .07, .16) + .028 * grain(n, n, 8, .004, .016))


def laminate(n=160):
    """The pebbled black skin of the outside."""
    return overlay(.42 * (lit(grain(n, n, 11, .06, .17), 1.5) - 1))


def brushed(w=256, h=32):
    """Fine scratches along the aluminium."""
    n = np.fft.ifft(np.fft.fft(np.random.default_rng(5).standard_normal((h, w)), axis=1) * (np.abs(np.fft.fftfreq(w)) < .02), axis=1).real
    return overlay(.07 * n / n.std())


def defs():
    """SVG patterns: case-foam, case-carpet, case-laminate, case-brushed. Tiles are drawn at 2x."""
    tile = lambda name, w, h, uri: (f'<pattern id="case-{name}" width="{w}" height="{h}" patternUnits="userSpaceOnUse">'
                                    f'<image width="{w}" height="{h}" href="{uri}"/></pattern>')
    return (tile('foam', 38, 30, foam()) + tile('carpet', 128, 128, carpet())
            + tile('laminate', 80, 80, laminate()) + tile('brushed', 128, 16, brushed()))
