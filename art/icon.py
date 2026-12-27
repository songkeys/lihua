"""Draws the icon: the tabby, curled up into an @ on the desk. `python3 art/icon.py` writes the four pictures of it in
assets: icon.svg, icon-square.svg for phones, and lihua.svg and lihua-night.svg, which are the cat alone.

A point is a complex number, seen from the middle of the ring that the cat lies in. How far along the cat it is goes from
0 at the neck to 1 at the tip of the tail, and how far across it from -1 at the belly to 1 at the back.
"""

import cmath
import math
from pathlib import Path

ASSETS = Path(__file__).parent.parent / "assets"

# From where to where the cat lies round that middle, in degrees, how far from it, and how wide it is there.
FROM, TO = 96, -302
AWAY = [(0, 26), (0.07, 70), (0.14, 134), (0.22, 208), (0.30, 240), (0.44, 248), (0.62, 250), (0.8, 254), (1, 259)]
WIDE = [(0, 70), (0.07, 112), (0.14, 136), (0.22, 150), (0.32, 161), (0.48, 168), (0.60, 153), (0.69, 118), (0.77, 94),
        (0.9, 86), (1, 78)]
# Where the stripes are, how far they reach, how wide they are and how far they lean over.
STRIPES = [(0.254, 1.2, 44, 18), (0.31, 1.34, 50, 16), (0.367, 1.42, 53, 12), (0.424, 1.45, 54, 8), (0.481, 1.45, 54, 3),
           (0.538, 1.42, 52, -3), (0.594, 1.4, 47, -8)]
RINGS = [0.655, 0.717, 0.779, 0.841, 0.903]
TIP = 0.955

HEAD = 'transform="translate(-8 -5) rotate(-18) scale(1.01)"'
SKULL = ("M-88 -8L-85 -104Q-83 -118 -72 -109L-38 -81Q0 -89 38 -81L72 -109Q83 -118 85 -104L88 -8C88 45 50 79 0 79"
         "C-50 79 -88 45 -88 -8Z")
FACE = """<path d="M-11 -92H11L3 -36Q0 -30 -3 -36Z"/><path d="M-45 -88L-24 -90L-20 -48Q-22 -42 -26 -47Z"/><path d="M45 -88L24 -90L20 -48Q22 -42 26 -47Z"/>
<path d="M-62 -3q18 18 36 0M26 -3q18 18 36 0" fill="none" stroke="{dark}" stroke-width="13" stroke-linecap="round"/>
<path d="M-13 25H13Q18 25 14 31L4 42Q0 46 -4 42L-14 31Q-18 25 -13 25Z" fill="#c4523a"/>"""


def between(keys, at):
    """What lies between some values, without going beyond any of them: a monotone cubic spline."""
    steps = [(y1 - y0) / (x1 - x0) for (x0, y0), (x1, y1) in zip(keys, keys[1:])]
    inner = [0 if a * b <= 0 else 2 / (1 / a + 1 / b) for a, b in zip(steps, steps[1:])]
    slopes = [steps[0], *inner, steps[-1]]
    i = max(0, min(len(steps) - 1, sum(x <= at for x, _ in keys) - 1))
    (x0, y0), (x1, y1) = keys[i], keys[i + 1]
    u, h = (at - x0) / (x1 - x0), x1 - x0
    return ((2 * u**3 - 3 * u**2 + 1) * y0 + (u**3 - 2 * u**2 + u) * h * slopes[i]
            + (3 * u**2 - 2 * u**3) * y1 + (u**3 - u**2) * h * slopes[i + 1])


def point(along, across, on=0):
    """A point of the cat, or one that lies so many units further on."""
    away = between(AWAY, along) + across * between(WIDE, along) / 2
    return cmath.rect(away, math.radians(FROM + (TO - FROM) * along) - on / max(away, 1))


def through(points):
    """A closed line through some points: a Catmull-Rom spline."""
    n = len(points)
    line = f"M{points[0].real:.1f} {points[0].imag:.1f}"
    for i in range(n):
        a, b, c, d = (points[(i + k) % n] for k in (-1, 0, 1, 2))
        curve = [b + (c - a) / 6, c - (d - b) / 6, c]
        line += "C" + " ".join(f"{p.real:.1f} {p.imag:.1f}" for p in curve)
    return line + "Z"


def steps(first, last, count):
    return [first + (last - first) * i / (count - 1) for i in range(count)]


def body():
    """All of it but the head, with round ends."""
    def end(along, ahead):
        turn = cmath.exp(1j * math.radians(FROM + (TO - FROM) * along)) * between(WIDE, along) / 2 * ahead
        return [point(along, 0) + turn * cmath.exp(-1j * angle) for angle in steps(0, math.pi, 7)[1:-1]]

    places = steps(0, 1, 44)
    return through([point(p, 1) for p in places] + end(1, 1) + [point(p, -1) for p in reversed(places)] + end(0, -1))


def stripe(along, deep, wide, lean):
    """One that runs down from the back and thins out."""
    def side(by):
        return [point(along, 1.3 - (deep + 0.24) * u, lean * u**1.5 + by * (wide / 2 * (1 - u**1.6) ** 0.9 + 0.8)) for u in steps(0, 1, 6)]

    return through(side(-1) + side(1)[::-1])


def ring(along, wide=35):
    """One that goes all the way round the tail."""
    def side(by):
        return [point(along, u, 12 * (1 - u * u) + by * wide / 2 * (0.82 + 0.18 * u)) for u in steps(1.3, -1.3, 7)]

    return through(side(-1) + side(1)[::-1])


def tip():
    """All that is beyond the last ring but one."""
    return through([point(TIP, u, 12 * (1 - u * u)) for u in steps(1.4, -1.4, 7)] + [point(1, u, 55) for u in (-1.2, 0, 1.4)])


def cat(fur, dark, shadow=""):
    stripes = [stripe(*one) for one in STRIPES] + [ring(at) for at in RINGS] + [tip()]
    whole = '<use href="#body"/><use href="#head"/>'
    return f"""<defs><path id="body" d="{body()}"/><path id="head" {HEAD} d="{SKULL}"/><clipPath id="fur"><use href="#body"/></clipPath></defs>
{shadow and f'<g transform="translate(0 17)" {shadow}>{whole}</g>'}
<g fill="{fur}">{whole}</g>
<g fill="{dark}"><path clip-path="url(#fur)" d="{"".join(stripes)}"/>
<g {HEAD}>{FACE.format(dark=dark)}</g></g>"""


def icon(desk, size):
    """The cat on the desk, in the light that falls in at the window."""
    panes = "".join(f"M{x} {y}h236l-72 430h-236Z" for y in (-64, 396) for x in (352, 618, 884))
    shadow = 'fill="#12315f" opacity=".38" filter="url(#soft)"'
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
<defs>
<linearGradient id="desk" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#c3ddf6"/><stop offset="1" stop-color="#7fb0e6"/></linearGradient>
<filter id="light" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur stdDeviation="6"/></filter>
<filter id="soft" x="-20%" y="-20%" width="140%" height="150%"><feGaussianBlur stdDeviation="14"/></filter>
<clipPath id="edge"><rect {desk}/></clipPath>
</defs>
<rect {desk} fill="url(#desk)"/>
<g clip-path="url(#edge)"><path d="{panes}" fill="#fff" opacity=".58" filter="url(#light)"/></g>
<g transform="translate(511 527) scale({size})">
{cat("#dfac69", "#3d281a", shadow)}
</g>
</svg>
"""


def alone(fur, dark):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-342 -348 684 684">\n{cat(fur, dark)}\n</svg>\n'


for name, drawn in {
    "icon": icon('x="100" y="100" width="824" height="824" rx="186"', 1),
    "icon-square": icon('width="1024" height="1024"', 0.96),
    "lihua": alone("#dfac69", "#3d281a"),
    "lihua-night": alone("#d3a262", "#553823"),
}.items():
    (ASSETS / f"{name}.svg").write_text(drawn)
