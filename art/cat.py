"""Draws the cat that sleeps on the desk: a body from distance fields, fur from
curves, lit once by the sun and once by the sky, by day and by night.

    blender -b --factory-startup -P art/cat.py -- <folder> [size] [hairs] [samples]
    cwebp -q 84 -alpha_q 90 -m 6 -sharp_yuv <folder>/cat.png -o assets/cat.webp

and the same with cat-night. `union` and `ball` are formulas by Inigo Quilez
(https://iquilezles.org/articles, MIT License).
"""

import math
import sys

import bpy
import numpy as np
import openvdb
from mathutils import Vector

ARGS = sys.argv[sys.argv.index("--") + 1 :]
FOLDER = ARGS[0]
SIZE, HAIRS, SAMPLES = [int(a) for a in ARGS[1:4]] + [1120, 380_000, 96][len(ARGS) - 1 :]

# The part of the desk in the picture, in units of the pose, and its middle.
WIDE, MIDDLE = 5.0, (-0.1, -0.58)
# The pose was laid out turned by this much from the picture.
TURN = math.radians(60)

rng = np.random.default_rng(11)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def union(a, b, k):
    """Two bodies in one, with a seam as soft as `k`."""
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b + (a - b) * h - k * h * (1 - h)


GRAIN = rng.random((64, 64, 64)).astype(np.float32)


def noise(p, scale=1.0, shift=0.0):
    q = p * scale + shift + 100.0
    i = np.floor(q).astype(int)
    t = q - i
    t = t * t * (3 - 2 * t)
    out = 0
    for corner in np.ndindex(2, 2, 2):
        weight = np.prod([t[:, a] if c else 1 - t[:, a] for a, c in enumerate(corner)], axis=0)
        out = out + weight * GRAIN[tuple(((i + corner) & 63).T)]
    return out * 2 - 1


# Shapes. Each gives the distance of points to its skin.


class Limb:
    """A tube along points of (x, y, z, radius)."""

    def __init__(self, points, n):
        points = np.asarray(points, float)
        t = np.linspace(0, len(points) - 1, n)
        i = np.clip(np.floor(t).astype(int), 0, len(points) - 2)
        f = (t - i)[:, None]
        b, c = points[i], points[i + 1]
        a = np.where((i < 1)[:, None], 2 * b - c, points[np.maximum(i - 1, 0)])
        d = np.where((i + 2 >= len(points))[:, None], 2 * c - b, points[np.minimum(i + 2, len(points) - 1)])
        line = 0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f**2 + (3 * b - a - 3 * c + d) * f**3)
        self.middle, self.radius = line[:, :3], line[:, 3]
        self.along = np.r_[0, np.cumsum(np.linalg.norm(np.diff(self.middle, axis=0), axis=1))]
        self.length = self.along[-1]
        self.direction = unit(np.gradient(self.middle, axis=0))

    def near(self, p):
        """The distance to the skin, and how far along that is."""
        best, where = np.full(len(p), 1e9), np.zeros(len(p))
        for k in range(len(self.middle) - 1):
            a, ab = self.middle[k], self.middle[k + 1] - self.middle[k]
            t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
            d = np.linalg.norm(p - a - t[:, None] * ab, axis=1)
            d = d - (self.radius[k] * (1 - t) + self.radius[k + 1] * t)
            closer = d < best
            best = np.where(closer, d, best)
            where = np.where(closer, self.along[k] + t * (self.along[k + 1] - self.along[k]), where)
        return best, where

    def at(self, where, values):
        return np.stack([np.interp(where, self.along, values[:, i]) for i in range(values.shape[1])], 1)

    def toes(self, n=4):
        """The end of a paw: small balls side by side."""
        end, t, r = self.middle[-1], self.direction[-1], self.radius[-1]
        side = unit(np.cross([0, 0, 1.0], t))
        axes = np.stack([t, side, np.cross(t, side)], 1)
        for v in np.linspace(-1, 1, n):
            middle = end + t * r * (0.62 - 0.20 * v * v) + side * v * r * 0.74 - [0, 0, 0.012]
            yield middle, r * np.array([0.44, 0.33, 0.42]), axes


def ball(p, middle, radii, axes=None):
    q = p - np.asarray(middle)
    if axes is not None:
        q = q @ axes
    k0 = np.linalg.norm(q / radii, axis=1)
    return k0 * (k0 - 1) / np.maximum(np.linalg.norm(q / np.square(radii), axis=1), 1e-6)


def turned(x, y):
    return x * math.cos(TURN) - y * math.sin(TURN), x * math.sin(TURN) + y * math.cos(TURN)


back = Limb(
    [(-0.92, -0.66, 0.44, 0.36), (-1.17, -0.34, 0.48, 0.46), (-1.20, 0.10, 0.51, 0.52), (-0.98, 0.50, 0.52, 0.545)]
    + [(-0.54, 0.77, 0.53, 0.545), (0.02, 0.86, 0.53, 0.525), (0.58, 0.76, 0.52, 0.515), (1.00, 0.42, 0.50, 0.53)]
    + [(1.16, -0.04, 0.46, 0.52), (1.10, -0.46, 0.36, 0.36)],
    64,
)
# Goes on where the back ends, and lies free on the desk from there.
tail = Limb(
    [
        (*turned(x, y), z, r)
        for x, y, z, r in [(0.86, -0.84, 0.46, 0.33), (0.54, -1.20, 0.43, 0.30), (0.26, -1.50, 0.31, 0.235)]
        + [(0.115, -1.88, 0.18, 0.175), (0.24, -2.27, 0.15, 0.153), (0.56, -2.55, 0.15, 0.147)]
        + [(0.92, -2.65, 0.15, 0.144), (1.26, -2.62, 0.15, 0.141), (1.54, -2.50, 0.15, 0.134)]
        + [(1.70, -2.37, 0.15, 0.112)]
    ],
    70,
)
fore = [
    Limb(
        [(-1.15, -0.70, 0.24, 0.22), (-1.00, -1.16, 0.19, 0.19), (-0.62, -1.40, 0.165, 0.160)]
        + [(-0.20, -1.39, 0.15, 0.150), (0.10, -1.24, 0.140, 0.150)],
        30,
    ),
    Limb([(-0.60, -0.62, 0.20, 0.17), (-0.16, -0.82, 0.16, 0.15), (0.16, -0.93, 0.145, 0.145)], 16),
]
hind = Limb(
    [(0.86, -0.74, 0.22, 0.25), (0.78, -1.05, 0.17, 0.175), (0.60, -1.17, 0.150, 0.150), (0.40, -1.13, 0.140, 0.145)],
    24,
)
TOES = {limb: list(limb.toes()) for limb in [*fore, hind]}
HAUNCH = (0.82, -0.36, 0.55)
HAUNCH_AXES = np.array(
    [[math.cos(0.419), -math.sin(0.419), 0], [math.sin(0.419), math.cos(0.419), 0], [0, 0, 1.0]]
)

# The head has its own coordinates: forward, left, up.
HEAD, HEAD_SIZE = np.array([-0.62, -1.00, 0.62]), 1.12
_yaw, _pitch, _roll = [math.radians(a) for a in (-24, -30, -6)]
_forward = np.array([math.cos(_yaw) * math.cos(_pitch), math.sin(_yaw) * math.cos(_pitch), -math.sin(_pitch)])
_up = np.array([math.cos(_yaw) * math.sin(_pitch), math.sin(_yaw) * math.sin(_pitch), math.cos(_pitch)])
_up = _up * math.cos(_roll) + np.cross(_up, _forward) * math.sin(_roll)
HEAD_AXES = np.stack([_forward, np.cross(_up, _forward), _up], 1)


def on_head(p):
    return (p - HEAD) @ HEAD_AXES / HEAD_SIZE


def off_head(q):
    return np.asarray(q) * HEAD_SIZE @ HEAD_AXES.T + HEAD


def head(q):
    d = ball(q, (0, 0, 0), (0.425, 0.415, 0.345))
    for s in (1, -1):
        d = union(d, ball(q, (0.13, s * 0.225, -0.09), (0.225, 0.20, 0.19)), 0.10)
    d = union(d, ball(q, (0.29, 0, 0.02), (0.24, 0.105, 0.12)), 0.09)
    d = union(d, ball(q, (0.40, 0, -0.10), (0.17, 0.165, 0.13)), 0.07)
    for s in (1, -1):
        d = union(d, ball(q, (0.46, s * 0.078, -0.115), (0.10, 0.095, 0.085)), 0.03)
    d = union(d, ball(q, (0.40, 0, -0.21), (0.11, 0.10, 0.07)), 0.05)
    for s in (1, -1):  # the eyes under their lids
        d = union(d, ball(q, (0.225, s * 0.20, 0.06), (0.105, 0.095, 0.08)), 0.05)
    return d


BACK, THIGH, TAIL, FACE, FORELEG, HINDLEG, BELLY, CHEST = range(8)


def cat(p):
    """The distance to the skin, and to that of each part."""
    d_back = back.near(p)[0]
    d_shoulder = ball(p, (-1.06, -0.28, 0.54), (0.38, 0.50, 0.44))
    d_thigh = ball(p, HAUNCH, (0.63, 0.50, 0.50), HAUNCH_AXES)
    d_belly = ball(p, (-0.05, 0.04, 0.16), (0.92, 0.80, 0.36))
    d_chest = ball(p, (-0.18, -1.02, 0.09), (0.90, 0.40, 0.25))
    d_tail, along_tail = tail.near(p)
    d_head = head(on_head(p)) * HEAD_SIZE

    def leg(limb):
        d = limb.near(p)[0]
        for toe in TOES[limb]:
            d = union(d, ball(p, *toe), 0.016)
        return d

    d_fore, d_hind = [leg(limb) for limb in fore], leg(hind)
    d = union(union(union(d_back, d_shoulder, 0.14), d_thigh, 0.075), d_belly, 0.16)
    d = union(d, d_hind, 0.06)
    d = union(d, union(union(*d_fore, 0.03), d_chest, 0.05), 0.05)
    d = union(d, d_head, 0.07)
    d = union(d, d_tail, 0.05 + 0.20 * step(1.0, 0.25, along_tail))
    parts = [np.minimum(d_back, d_shoulder - 0.02), d_thigh, d_tail, d_head]
    return d, np.stack([*parts, np.minimum(*d_fore), d_hind, d_belly + 0.05, d_chest], 1)


def normals(p, e=0.012):
    return unit(np.stack([cat(p + a)[0] - cat(p - a)[0] for a in np.eye(3) * e], 1))


# Colours, in linear light.


def colour(text):
    c = np.array([int(text[i : i + 2], 16) / 255 for i in (1, 3, 5)])
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


BASE, LIGHT, DARK, CREAM = [colour(c) for c in ("#b39269", "#e0c79a", "#2b221b", "#efdfc0")]
RED, BLACK = colour("#a9794e"), colour("#17110d")


def on_face(q):
    """Moves points of the head back until they lie on its skin."""
    x = np.full(len(q), 0.75)
    for _ in range(90):
        x -= np.clip(head(np.c_[x, q[:, 1:]]), -0.05, 0.05) * 0.7
    return np.c_[x, q[:, 1:]]


def lid(s):
    t = np.linspace(0, 1, 15)[:, None]
    a, b, c = [np.array(p) for p in ([0, s * 0.098, 0.018], [0, s * 0.205, -0.035], [0, s * 0.300, 0.092])]
    return on_face((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t**2 * c)


LIDS = [lid(1), lid(-1)]
NOSE = off_head([[0.585, 0, -0.045]])[0]


def coat(p, normal):
    """What grows at points of the skin: its colour, direction, length, and the
    part of the cat that they belong to."""
    distances = cat(p)[1]
    part = (distances + 0.02 * noise(p, 9)[:, None] * [1, 1, 0, 1, 0, 0, 1, 0]).argmin(1)
    n = len(p)
    direction, length = np.zeros((n, 3)), np.full(n, 0.165)
    dark, pale, red = np.zeros(n), np.zeros(n), np.zeros(n)
    broad, blotch, fine = noise(p, 1.7), noise(p, 4.5, 7.0), noise(p, 12.0, 3.0)

    # Back and flanks: stripes from the line on the back down to the belly, some
    # broken, some forked. The line lies near the outer edge, as on a cat on its side.
    along = back.near(p)[1]
    middle, forward = back.at(along, back.middle), unit(back.at(along, back.direction))
    outward = unit(middle * [1, 1, 0] + [0.02, 0.02, 0])
    top = unit(outward * 1.02 + [0, 0, 0.9])
    top = unit(top - (top * forward).sum(1, keepdims=True) * forward)
    side, w = np.cross(forward, top), p - middle
    angle = np.arctan2((w * side).sum(1), (w * top).sum(1))
    down = np.abs(angle)
    inner = angle * np.sign(-(side * outward).sum(1)) > 0
    phase = along / 0.262 + 0.62 * broad + 0.20 * np.sin(1.7 * down + 0.6) + 0.14 * noise(p, 2.7, 51.0)
    stripe = np.sin(2 * np.pi * phase) + 0.50 * blotch - 0.06 - 0.62 * np.clip(down - 1.05, 0, 2)
    stripe += 0.42 * np.sin(4 * np.pi * phase + 1.2 + 3 * broad) * step(0.35, 1.0, down)
    stripe -= 0.95 * step(0.10, 0.55, noise(p, 3.4, 90.0)) * step(0.30, 0.70, down) + np.where(inner, 0, 0.55)
    stripe = step(-0.05, 0.42, stripe) * (step(0.10, 0.26, down) * 0.96 + 0.04)
    stripe = np.maximum(stripe, step(0.24, 0.08, down + 0.07 * blotch + 0.05 * fine) * (0.86 + 0.14 * blotch))
    round_ = unit(np.cross(forward, unit(w)))
    round_ *= np.sign((round_ * side).sum(1, keepdims=True) * angle[:, None] + 1e-9)
    lean = np.clip(down / 1.3, 0, 1)[:, None] * math.radians(34)
    combed = forward * np.cos(lean) + round_ * np.sin(lean)
    m = part == BACK
    dark[m], direction[m], pale[m] = stripe[m], combed[m], 0.75 * step(1.15, 2.1, down)[m]
    m = part == BELLY
    dark[m], direction[m], pale[m], length[m] = 0.45 * stripe[m], combed[m], 0.62, 0.16
    m = part == CHEST
    direction[m], pale[m], length[m] = unit(0.2 * forward + [0.75, -0.55, 0])[m], 0.92, 0.17

    q = (p - np.array(HAUNCH)) @ HAUNCH_AXES
    phase = (q[:, 0] * 0.75 - q[:, 1] * 0.55) / 0.225 + 0.22 * broad + 0.9 * q[:, 1] ** 2
    m = part == THIGH
    dark[m] = 0.92 * step(0, 0.45, np.sin(2 * np.pi * phase) + 0.4 * blotch - 0.05)[m]
    direction[m] = unit(np.array([-0.42, -0.78, -0.25]) + 0.55 * forward * step(-0.1, 0.5, q[:, 0])[:, None])[m]

    along = tail.near(p)[1]
    rings = np.sin(2 * np.pi * (along / 0.355 + 0.03 * broad) - 0.4) + 0.22 * blotch + 0.12
    rings = step(-0.05, 0.30, rings) * step(0.75, 1.15, along)
    rings = np.maximum(rings, step(tail.length - 0.52, tail.length - 0.44, along))
    above = unit(p - tail.at(along, tail.middle))[:, 2]
    rings = np.maximum(rings, 0.55 * step(0.62, 0.95, above) * (0.7 + 0.3 * blotch))
    m = part == TAIL
    dark[m], direction[m], pale[m] = rings[m], unit(tail.at(along, tail.direction))[m], 0.25 * (1 - rings)[m]
    length[m] = 0.175 * (1 - 0.25 * step(tail.length - 0.25, tail.length, along))[m]

    q = on_head(p)
    x, y, z = q.T
    m = part == FACE
    direction[m] = unit(p - NOSE + [0, 0, 0.05])[m]
    length[m] = (0.045 + 0.115 * step(0.42, -0.30, x))[m]
    marks, light, reddish = face(q, blotch, fine)
    dark[m], pale[m], red[m] = marks[m], light[m], reddish[m]

    first = fore[0].near(p)[0] <= fore[1].near(p)[0]
    for limb, m in ((fore[0], first), (fore[1], ~first)):
        along, m = limb.near(p)[1], (part == FORELEG) & m
        direction[m] = unit(limb.at(along, limb.direction))[m]
        rings = step(0.45, 0.8, np.sin(2 * np.pi * along / 0.24 + 0.5 * broad) + 0.2 * blotch)
        dark[m] = 0.85 * (rings * step(limb.length - 0.25, limb.length - 0.55, along))[m]
        pale[m] = (0.35 + 0.4 * step(limb.length - 0.5, limb.length - 0.1, along))[m]
        length[m] = (0.10 - 0.055 * step(limb.length - 0.35, limb.length, along))[m]
    along, m = hind.near(p)[1], part == HINDLEG
    direction[m] = unit(hind.at(along, hind.direction))[m]
    rings = step(0.4, 0.8, np.sin(2 * np.pi * along / 0.24) + 0.2 * blotch)
    dark[m] = 0.8 * (rings * step(hind.length - 0.2, hind.length - 0.45, along))[m]
    pale[m], length[m] = 0.45, (0.10 - 0.05 * step(hind.length - 0.35, hind.length, along))[m]

    # Combed by nobody: hair next to each other goes about the same way.
    direction += 0.22 * np.stack([noise(p, 5.0, s) for s in (11.0, 23.0, 37.0)], 1)
    direction += 0.10 * np.stack([noise(p, 14.0, s) for s in (1.0, 2.0, 5.0)], 1)
    direction = unit(direction - (direction * normal).sum(1, keepdims=True) * normal)

    def mix(a, b, much):
        return a * (1 - much[:, None]) + b * much[:, None]

    fur = mix(np.tile(BASE, (n, 1)), LIGHT, 0.38 * rng.random(n))
    fur = mix(fur, RED, 0.30 * step(0.2, 0.9, broad))
    fur = mix(mix(fur, RED, red), CREAM, pale)
    edge = (dark > 0.03) & (dark < 0.985)
    much = np.clip(dark * (1 - 0.55 * pale) + (rng.random(n) - 0.5) * 0.62 * edge, 0, 1)
    much = np.where(rng.random(n) < 0.045, np.minimum(much, 0.35), much)
    fur = mix(fur, DARK * (1 + 0.9 * (rng.random((n, 1)) > 0.93)), much)
    fur[(rng.random(n) < 0.035) & (dark < 0.5)] = CREAM * 0.95
    return fur, direction, length, part


def face(q, blotch, fine):
    """The marks of the head, where it is pale, and where it is red. The marks
    are lines through points of (sideways, up), the same on both sides."""
    x, y, z = q.T
    sideways = np.abs(y)

    def line(*points):
        a, b = np.array(points[:-1]), np.array(points[1:])
        at = np.stack([sideways + 0.010 * fine, z + 0.010 * blotch], 1)[:, None]
        t = np.clip(((at - a) * (b - a)).sum(2) / ((b - a) ** 2).sum(1), 0, 1)
        return np.linalg.norm(at - a - t[..., None] * (b - a), axis=2).min(1)

    m = line((0.232, 0.100), (0.196, 0.175), (0.158, 0.262), (0.088, 0.215), (0.010, 0.105)) - 0.006
    m = np.minimum(m, line((0.158, 0.262), (0.146, 0.31), (0.158, 0.37)) + 0.004)
    m = np.minimum(m, line((0.070, 0.285), (0.085, 0.37)) + 0.005)
    m = np.minimum(m, line((0, 0.225), (0, 0.40)) + 0.006)
    marks = step(0.026, 0.011, m) * step(-0.06, 0.02, x)
    bent = np.abs(y * (1 + 0.10 * step(0.0, 0.30, x)) + 0.012 * blotch)
    crown = np.maximum.reduce([step(0.030, 0.012, np.abs(bent - at)) for at in (0.0, 0.085, 0.158)])
    crown *= step(0.06, -0.02, x) * step(-0.5, -0.36, x) * step(-0.02, 0.09, z)
    marks = np.maximum(marks, np.maximum(crown, step(-0.12, -0.34, x) * (0.35 + 0.3 * blotch)))
    cheeks = np.minimum(
        line((0.295, 0.085), (0.36, 0.105), (0.45, 0.10)), line((0.255, -0.045), (0.34, -0.055), (0.45, -0.02)) + 0.003
    )
    marks = np.maximum(marks, step(0.026, 0.010, cheeks) * step(0.30, 0.24, x))
    light = np.zeros(len(q))
    for points in LIDS:
        d = np.linalg.norm(q[:, None] - points[None, ::2], axis=2).min(1)
        light = np.maximum(light, step(0.085, 0.045, d) * 0.75)
        marks = np.maximum(marks * step(0.03, 0.075, d), step(0.034, 0.016, d))
    muzzle = step(0.33, 0.43, x + 0.35 * np.clip(-z - 0.02, 0, 0.2))
    light = np.maximum.reduce([light, 0.95 * muzzle, 0.8 * step(-0.16, -0.26, z)])
    red = 0.8 * step(0.09, 0.03, sideways) * step(0.20, 0.32, x) * step(0.50, 0.42, x)
    return marks * (1 - 0.85 * muzzle), light, red


# The scene.

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def mesh(name, vertices, faces, material, smooth=True):
    data = bpy.data.meshes.new(name)
    data.from_pydata([tuple(v) for v in vertices], [], [tuple(int(i) for i in f) for f in faces])
    data.validate()
    if smooth:
        data.shade_smooth()
    data.materials.append(material)
    thing = bpy.data.objects.new(name, data)
    scene.collection.objects.link(thing)
    return thing


def flat(name, c, rough=0.5):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*c, 1)
    shader.inputs["Roughness"].default_value = rough
    return material


def hairy(name, rough):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    out, tint, mix = [tree.nodes.new("ShaderNode" + n) for n in ("OutputMaterial", "Attribute", "MixShader")]
    tint.attribute_name, mix.inputs[0].default_value = "tint", 0.45
    hair, matt = tree.nodes.new("ShaderNodeBsdfHairPrincipled"), tree.nodes.new("ShaderNodeBsdfDiffuse")
    hair.parametrization = "COLOR"
    for name, value in (("Roughness", rough), ("Radial Roughness", 0.45), ("Random Roughness", 0.3)):
        hair.inputs[name].default_value = value
    for shader, slot in ((hair, 1), (matt, 2)):
        tree.links.new(tint.outputs["Color"], shader.inputs["Color"])
        tree.links.new(shader.outputs[0], mix.inputs[slot])
    tree.links.new(mix.outputs[0], out.inputs["Surface"])
    return material


def curves(name, points, radius, c, material):
    """Hairs: `points` for each, thick as `radius`, in one colour or one for each point."""
    n, k, _ = points.shape
    data = bpy.data.hair_curves.new(name)
    data.add_curves([k] * n)
    data.attributes["position"].data.foreach_set("vector", points.astype(np.float32).ravel())
    thick = data.attributes.get("radius") or data.attributes.new("radius", "FLOAT", "POINT")
    thick.data.foreach_set("value", np.broadcast_to(radius, (n, k)).astype(np.float32).ravel())
    c = np.broadcast_to(c if np.ndim(c) == 3 else np.reshape(c, (-1, 1, 3)), (n, k, 3))
    tint = data.attributes.new("tint", "FLOAT_COLOR", "POINT")
    tint.data.foreach_set("color", np.concatenate([c, np.ones((n, k, 1))], 2).astype(np.float32).ravel())
    data.materials.append(material)
    scene.collection.objects.link(bpy.data.objects.new(name, data))


def skin():
    """The surface of the cat, as corners and faces of four."""
    h = 0.028
    low, high = np.array([-2.1, -2.6, -0.25]), np.array([3.4, 1.65, 1.35])
    n = ((high - low) / h).astype(int) + 1
    y, z = np.meshgrid(low[1] + h * np.arange(n[1]), low[2] + h * np.arange(n[2]), indexing="ij")
    field = np.empty(n, np.float32)
    for i in range(n[0]):
        p = np.c_[np.full(y.size, low[0] + h * i), y.ravel(), z.ravel()]
        field[i] = cat(p)[0].reshape(n[1:])
    grid = openvdb.FloatGrid()
    grid.background = 1.0
    grid.copyFromArray(field)
    corners, _, faces = grid.convertToPolygons(isovalue=0.0)
    return np.asarray(corners, float) * h + low, np.asarray(faces)


def ear(s, fur):
    base, tip = np.array([-0.105, s * 0.265, 0.20]), unit(np.array([-0.34, s * 0.52, 0.70]))
    front = np.array([0.80, s * 0.18, 0.28])
    front = unit(front - (front @ tip) * tip)
    side = np.cross(tip, front)
    n, k = 26, 17
    u, w = np.meshgrid(np.linspace(0, 1, n), np.linspace(-1, 1, k), indexing="ij")
    wide = 0.235 * (1 - u**1.35) ** 0.78 + 0.008
    cup = -0.115 * (1 - w * w) * (1 - 0.55 * u) + 0.05 * u * u + 0.02 * u
    shell = base + tip * (u * 0.50 - 0.05)[..., None] + side * (w * wide)[..., None] + front * cup[..., None]
    at = np.arange(n * k).reshape(n, k)
    faces = np.stack([at[:-1, :-1], at[:-1, 1:], at[1:, 1:], at[1:, :-1]], -1).reshape(-1, 4)
    half = front * 0.009
    mesh("ear", off_head(shell.reshape(-1, 3) - half), faces, flat("ear", colour("#7b6750") * 0.45, 0.9))
    mesh("inner ear", off_head(shell.reshape(-1, 3) + half), faces, flat("inner ear", colour("#a87a69"), 0.8))

    # Short and dense outside, dark with a light spot.
    m = 5200
    i, j = rng.random(m) ** 0.9 * (n - 1.001), rng.random(m) * (k - 1.001)
    i0, j0 = i.astype(int), j.astype(int)
    a, b = (i - i0)[:, None], (j - j0)[:, None]
    root = (shell[i0, j0] * (1 - b) + shell[i0, j0 + 1] * b) * (1 - a)
    root += (shell[i0 + 1, j0] * (1 - b) + shell[i0 + 1, j0 + 1] * b) * a
    u, w = i / (n - 1), j / (k - 1) * 2 - 1
    way = unit(tip + side * (w * 0.35)[:, None] + 0.18 * rng.normal(size=(m, 3)))
    t, long = np.linspace(0, 1, 4)[None, :, None], (0.055 + 0.03 * rng.random(m))[:, None, None]
    points = root[:, None] - half + way[:, None] * long * t - front * (long * t * (1.2 - t) * 0.30)
    spot = step(0.30, 0.12, np.hypot(w * 0.9, (u - 0.38) * 1.5))[:, None]
    rim = 0.35 * np.maximum(step(0.72, 0.95, np.abs(w)), step(0.86, 0.97, u))[:, None]
    c = (DARK * 1.25 * (1 - spot) + LIGHT * 0.9 * spot) * (1 - rim) + BASE * rim
    c = c * (0.8 + 0.45 * rng.random((m, 1)))
    curves("ear fur", off_head(points.reshape(-1, 3)).reshape(points.shape), [0.0042, 0.0038, 0.0028, 0.0010], c, fur)

    # Long and pale inside.
    m = 300
    w = np.where(rng.random(m) < 0.68, 1, -1) * s * np.sign(side[0] + 1e-9) * (0.55 + 0.45 * rng.random(m))
    i = (rng.random(m) ** 1.2 * 0.66 * (n - 1.001)).astype(int)
    root = shell[i, ((np.clip(w, -1, 1) + 1) / 2 * (k - 1.001)).astype(int)]
    way = unit(tip * 0.85 - side * (w * 0.75)[:, None] + front * 0.40 + 0.22 * rng.normal(size=(m, 3)))
    long = (0.08 + 0.11 * rng.random(m))[:, None, None]
    points = root[:, None] + half + way[:, None] * long * np.linspace(0, 1, 5)[None, :, None]
    thick = [0.0026, 0.0024, 0.002, 0.0015, 0.0005]
    c = CREAM * 0.95 * (0.75 + 0.3 * rng.random((m, 1)))
    curves("ear tufts", off_head(points.reshape(-1, 3)).reshape(points.shape), thick, c, fur)


def features():
    nose = flat("nose", colour("#8a5a4c"), 0.7)
    turn, round_ = np.linspace(0, np.pi, 13), np.linspace(0, 2 * np.pi, 24, endpoint=False)
    ball_ = np.array([[math.cos(a), math.sin(a) * math.cos(b), math.sin(a) * math.sin(b)] for a in turn for b in round_])
    faces = [
        (i * 24 + j, i * 24 + (j + 1) % 24, (i + 1) * 24 + (j + 1) % 24, (i + 1) * 24 + j)
        for i in range(12)
        for j in range(24)
    ]
    for x, z, radii in ((0.556, -0.024, (0.018, 0.034, 0.013)), (0.558, -0.038, (0.016, 0.021, 0.016))):
        mesh("nose", off_head(ball_ * radii + [x, 0, z]), faces, nose)
    mesh("nose", off_head(ball_ * (0.012, 0.010, 0.012) + [0.560, 0, -0.050]), faces, nose)

    for points in LIDS:
        t = np.linspace(0.10, 0.90, len(points))
        curves("lid", off_head(points + [0.012, 0, 0])[None], 0.0125 * np.sin(np.pi * t) ** 0.6, BLACK, hairy("lid", 0.5))
    t = np.linspace(0, 1, 9)
    mouth = [np.array([[0.572, 0, -0.062], [0.570, 0, -0.085], [0.562, 0, -0.108]])]
    for s in (1, -1):
        mouth.append(np.stack([0.562 - 0.10 * t**1.6, s * 0.105 * t, -0.108 - 0.040 * np.sin(np.pi * t * 0.9)], 1))
    for points in mouth:
        curves("mouth", off_head(points)[None], 0.0085, colour("#2a1c17"), hairy("mouth", 0.6))

    whiskers, t = [], np.linspace(0, 1, 14)[:, None]
    for s in (1, -1):
        for i in range(10):
            row, at = divmod(i, 4)
            root = np.array([0.47 - 0.022 * at, s * (0.085 + 0.022 * at), -0.085 - 0.026 * row])
            a = math.radians(48 + 13 * row + 9 * at + rng.normal() * 4)
            long = 0.46 + 0.30 * rng.random()
            way = unit(np.array([math.cos(a) * 0.75, s * math.sin(a), 0.30 - 0.26 * row + rng.normal() * 0.06]))
            whiskers.append(off_head(root + way * long * t + np.array([-0.34, 0, -0.20]) * t**2.2 * long))
    curves("whiskers", np.array(whiskers), np.linspace(0.0040, 0.0006, 14), colour("#f7f2e8"), hairy("whisker", 0.2))


corners, faces = skin()
under = bpy.data.materials.new("skin")
under.use_nodes = True
tint = under.node_tree.nodes.new("ShaderNodeVertexColor")
tint.layer_name = "tint"
under.node_tree.links.new(tint.outputs["Color"], under.node_tree.nodes["Principled BSDF"].inputs["Base Color"])
under.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
body = mesh("skin", corners, faces, under)
tint = body.data.color_attributes.new("tint", "FLOAT_COLOR", "POINT")
c = coat(corners, normals(corners))[0] * 0.42
tint.data.foreach_set("color", np.c_[c, np.ones(len(c))].astype(np.float32).ravel())

fur = hairy("fur", 0.32)
for s in (1, -1):
    ear(s, fur)
features()

# Hairs start evenly all over what can be seen, closer on the head.
a, b, c, d = [corners[faces[:, i]] for i in range(4)]
cross, middle = np.cross(c - a, d - b), (a + b + c + d) / 4
facing = unit(cross) * np.sign(cross[middle[:, 2].argmax(), 2])
weight = np.linalg.norm(cross, axis=1) * (facing[:, 2] > -0.35) * (middle[:, 2] > -0.02)
weight = weight * np.where(np.linalg.norm(on_head(middle), axis=1) < 0.62, 1.9, 1.0)
at = rng.choice(len(faces), HAIRS, p=weight / weight.sum())
u, v = rng.random((2, HAIRS, 1))
roots = (a[at] * (1 - u) + b[at] * u) * (1 - v) + (d[at] * (1 - u) + c[at] * u) * v
q = on_head(roots)
roots = roots[~((np.abs(q[:, 1]) < 0.030) & (np.abs(q[:, 0] - 0.56) < 0.03) & (np.abs(q[:, 2] + 0.032) < 0.024))]
normal = normals(roots)
c, direction, length, part = coat(roots, normal)
n = len(roots)
guard = rng.random(n) < 0.10  # a few stand out longer
length = length * (0.72 + 0.5 * rng.random(n)) * np.where(guard, 1.28, 1)
tilt = np.radians(np.where(part == FACE, 15, 20) + 9 * rng.random(n) + np.where(guard, 7, 0))[:, None, None]
t, long = np.linspace(0, 1, 6)[None, :, None], length[:, None, None]
bend = 0.30 * rng.normal(size=(n, 1, 1))
points = roots[:, None] - normal[:, None] * 0.01 + direction[:, None] * np.cos(tilt) * long * t
points = points + normal[:, None] * np.sin(tilt) * long * (t - 0.42 * t * t)
points = points + np.cross(normal, direction)[:, None] * long * bend * t * t * 0.55
points[..., 2] = np.maximum(points[..., 2], 0.004)
# As thick as it takes for so many to cover the skin.
thick = 0.0024 * math.sqrt(380_000 / HAIRS) * (0.7 + 0.6 * rng.random((n, 1))) * np.where(part == FACE, 0.80, 1.0)[:, None]
# Dark at the root, a pale band, a dark tip.
band = np.array([0.55, 0.72, 0.92, 1.08, 1.12, 0.95])[None, :, None]
curves("fur", points, thick * [1, 1, 0.95, 0.82, 0.58, 0.16], np.clip(c[:, None] * band, 0, 1), fur)

desk = mesh("desk", [(-9, -9, 0), (9, -9, 0), (9, 9, 0), (-9, 9, 0)], [(0, 1, 2, 3)], flat("desk", (0.8,) * 3, 1.0), False)
camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
camera.data.type, camera.data.ortho_scale = "ORTHO", WIDE
camera.location, camera.rotation_euler = (*turned(*MIDDLE), 8), (0, 0, TURN)
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.angle, sun.data.color = math.radians(2.2), (1.0, 0.93, 0.82)
bearing, height = math.radians(4) - TURN, math.radians(54)
to_sun = Vector((math.sin(bearing) * math.cos(height), math.cos(bearing) * math.cos(height), math.sin(height)))
sun.rotation_euler = to_sun.to_track_quat("Z", "Y").to_euler()
for thing in (camera, sun):
    scene.collection.objects.link(thing)
scene.camera = camera
scene.world = bpy.data.worlds.new("sky")
scene.world.use_nodes = True
sky = scene.world.node_tree.nodes["Background"]
sky.inputs[0].default_value = (0.86, 0.93, 1.0, 1)

scene.render.engine = "CYCLES"
cycles = bpy.context.preferences.addons["cycles"].preferences
cycles.compute_device_type = "METAL"
cycles.get_devices()
for device in cycles.devices:
    device.use = device.type == "METAL"
scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "GPU", SAMPLES, True
scene.cycles.max_bounces = 6
scene.cycles_curves.shape = "RIBBONS"
scene.render.film_transparent = True
scene.render.resolution_x = scene.render.resolution_y = SIZE
scene.view_settings.view_transform = "Standard"


def render(sun_light, sky_light):
    """The picture under these lights, linear, from the top row down."""
    sun.data.energy, sky.inputs[1].default_value = sun_light, sky_light
    settings = scene.render.image_settings
    settings.file_format, settings.color_mode, settings.color_depth = "OPEN_EXR", "RGBA", "16"
    scene.render.filepath = f"{FOLDER}/pass.exr"
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(scene.render.filepath, check_existing=False)
    image.colorspace_settings.name = "Linear Rec.709"
    pixels = np.empty(SIZE * SIZE * 4, np.float32)
    image.pixels.foreach_get(pixels)
    return pixels.reshape(SIZE, SIZE, 4)[::-1].copy()


desk.visible_camera = False
by_sun, by_sky = render(3.4, 0), render(0, 1)
for thing in scene.objects:
    thing.visible_camera = thing == desk
desk_by_sun, desk_by_sky = render(3.4, 0)[..., 1], render(0, 1)[..., 1]
solid = np.clip((by_sun[..., 3] + by_sky[..., 3]) / 2, 0, 1)


def shade(light):
    """The part of the light that the cat keeps from the desk, none at the edges."""
    rim = np.median(np.concatenate([light[:8].ravel(), light[:, :8].ravel()]))
    i = np.arange(SIZE)
    edge = np.minimum(i, i[::-1])
    return np.clip(1 - light / rim, 0, 1) * step(0, 56, np.minimum.outer(edge, edge))


def save(name, light, richer, ink, much, near_ink, near_much):
    grey = (light * [0.2126, 0.7152, 0.0722]).sum(-1, keepdims=True)
    light = np.clip(np.maximum(grey + (light - grey) * richer, 0) / np.maximum(solid[..., None], 1e-3), 0, 1)
    c = np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-6) ** (1 / 2.4) - 0.055)
    far, near = shade(desk_by_sun) * much, shade(desk_by_sky) ** 1.15 * near_much
    shadow = 1 - (1 - far) * (1 - near)
    s = np.array(ink) / 255 * (far * (1 - near))[..., None] + np.array(near_ink) / 255 * near[..., None]
    s = s / np.maximum(shadow, 1e-4)[..., None]
    alpha = solid + shadow * (1 - solid)
    c = (c * solid[..., None] + s * (shadow * (1 - solid))[..., None]) / np.maximum(alpha, 1e-4)[..., None]
    image = bpy.data.images.new(name, SIZE, SIZE, alpha=True)
    image.colorspace_settings.name, image.alpha_mode = "Non-Color", "CHANNEL_PACKED"
    image.pixels.foreach_set(np.dstack([c, alpha])[::-1].astype(np.float32).ravel())
    image.filepath_raw, image.file_format = f"{FOLDER}/{name}.png", "PNG"
    image.save()


by_sun, by_sky = by_sun[..., :3], by_sky[..., :3]
day = by_sun * 1.10 + by_sky * [0.62, 0.58, 0.55]
night = by_sun * [0.42, 0.46, 0.53] + by_sky * [0.22, 0.26, 0.32]
save("cat", day, 1.10, (84, 116, 154), 0.24, (47, 71, 102), 0.42)
save("cat-night", night, 1.02, (4, 8, 15), 0.50, (2, 5, 10), 0.62)
