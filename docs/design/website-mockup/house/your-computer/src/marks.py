"""The Laftly joint, built into the home as parts of it (ornament, inlay, paving, a print), never as a label.
Exact list and positions: ../MARKS.md (private; not for the website). Nothing here touches the van, the figure or their tools."""
import math, re
from lib import *
import house
from house import R, GY0, MX1, MY1, T, F0, F1, PX1, PY0, LOT_Y

PATH = ("M1 119.6A78.7 78.7 0 0 1 42.64 50.17L125.25 6.07A50 50 0 0 1 198.8 50.17L198.8 158.42A8 8 0 0 1 194.46 165.53L106.32 210.82"
        "A15.7 15.7 0 0 0 97.8 224.78L97.8 285.83A11.6 11.6 0 0 0 104.86 296.5L159.44 319.71A4.2 4.2 0 0 1 162 323.58L162 373.37"
        "A25.5 25.5 0 0 1 126.48 396.82L41.37 360.45A66.5 66.5 0 0 1 1 299.3Z"
        "M133 248.18A5 5 0 0 1 136 243.59L371.85 140.96A53 53 0 0 1 446 189.56L446 225.32A41.5 41.5 0 0 1 422.76 262.59L198.88 372.29"
        "A2 2 0 0 1 196 370.49L196 300.25A11 11 0 0 0 189.33 290.14L136.03 267.3A5 5 0 0 1 133 262.7Z")
LOG = []          # (name, world centre) for the private contact sheet


def _arc(p0, r, sweep, p1, n=5):
    (x0, y0), (x1, y1) = p0, p1
    dx, dy = (x1 - x0) / 2, (y1 - y0) / 2
    d = math.hypot(dx, dy)
    r = max(r, d)
    h = math.sqrt(max(r * r - d * d, 0.0))
    mx, my = (x0 + x1) / 2, (y0 + y1) / 2
    s = 1 if sweep else -1                     # large-arc flag is 0 everywhere in this path
    cx, cy = mx - s * h * dy / d, my + s * h * dx / d
    a0, a1 = math.atan2(y0 - cy, x0 - cx), math.atan2(y1 - cy, x1 - cx)
    if sweep and a1 < a0: a1 += 2 * math.pi
    if not sweep and a1 > a0: a1 -= 2 * math.pi
    return [(cx + r * math.cos(a0 + (a1 - a0) * i / n), cy + r * math.sin(a0 + (a1 - a0) * i / n)) for i in range(1, n + 1)]


def outlines():
    polys, cur = [], []
    for cmd, args in re.findall(r'([MLAZ])([^MLAZ]*)', PATH):
        v = [float(x) for x in args.split()] if args.strip() else []
        if cmd == 'M': cur = [(v[0], v[1])]
        elif cmd == 'L': cur.append((v[0], v[1]))
        elif cmd == 'A': cur += _arc(cur[-1], v[0], int(v[4]), (v[5], v[6]))
        elif cmd == 'Z': polys.append(cur); cur = []
    return polys


def mark(name, centre, width, plane, mat, depth=0.006, par=None):
    """plane 'xz': stands in the xz plane facing -y; 'yz': faces +x; 'xy': lies flat facing up. `centre` is the middle of the mark."""
    cx, cy, cz = centre
    k = width / 446.0
    objs = []
    for i, poly in enumerate(outlines()):
        uv = [((sx - 223.0) * k, (199.5 - sy) * k) for sx, sy in poly]
        if plane == 'xz':
            o = prism(f'{name}.{i}', [(cx + u, cz + v) for u, v in uv], cy - depth, cy, mat, 'y', 0)
        elif plane == 'yz':
            o = prism(f'{name}.{i}', [(cy + u, cz + v) for u, v in uv], cx, cx + depth, mat, 'x', 0)
        else:
            o = prism(f'{name}.{i}', [(cx + u, cy + v) for u, v in uv], cz, cz + depth, mat, 'z', 0)
        objs.append(o)
    if par is not None:
        parent(objs, par)
    LOG.append((name, centre))
    return objs


def build(M):
    brass = M['brass']
    # 1 garage: carved oak ornament over the door
    mark('m_garage', (-2.5, GY0 - 0.032, 2.40), 0.34, 'xz', M['oak_x'], 0.022)
    mark('m_garage_pier', (-4.5, GY0 - 0.032, 1.22), 0.32, 'xz', M['oak_x'], 0.022)
    # 2 mailbox: brass relief on its street-right side
    mark('m_mailbox', (-0.199, -6.67, 1.125), 0.19, 'yz', brass, 0.004)
    # 3 threshold paving at the living room's open edge, cut to the joint
    mark('m_paving', (6.22, -0.52, 0.0), 1.05, 'xy', M['stone'], 0.1)
    # 4 maker's inlays in the oak base: two on the front edge, one on the right edge
    mark('m_base_front_r', (7.6, PY0 + 0.001, -0.31), 0.42, 'xz', brass, 0.005)
    mark('m_base_front_l', (-3.6, PY0 + 0.001, -0.31), 0.42, 'xz', brass, 0.005)
    mark('m_base_right', (PX1 - 0.001, 0.4, -0.31), 0.42, 'yz', brass, 0.005)
    # 5 oak ornament on the side wall above the dial
    mark('m_sidewall', (MX1 + 0.034, 1.12, 2.74), 0.36, 'yz', M['oak_y'], 0.02)
    # 6 loft: the framed print, and a brass inlay in the headboard
    mark('m_print_loft', (7.5, MY1 - T - 0.013, F1 + 1.07), 0.36, 'xz', pbr('art#245849', '#245849', 0.8), 0.004)
    mark('m_headboard', (4.3, MY1 - T - 0.081, F1 + 1.08), 0.3, 'xz', brass, 0.004)
    mark('m_utility', (house.MX0 + T + 0.001, 2.95, F0 + 1.62), 0.3, 'yz', M['oak_y'], 0.018)
    # 7 kitchen island: brass inlay in the middle panel
    mark('m_island', (3.6, 1.509, F0 + 0.5), 0.26, 'xz', M['green'], 0.007)       # tone on tone: a carved panel, not a badge
    # 8 living room: the middle picture over the sofa
    mark('m_print_living', (6.85, MY1 - T - 0.013, F0 + 1.675), 0.38, 'xz', pbr('art#C58E3C', '#C58E3C', 0.8), 0.004)
    # 9 gate: a latch board across the pickets with a small brass joint (swings and sags with the gate)
    fy = LOT_Y + 0.45
    gb = box('m_gate_board', (5.69, fy - 0.034, 0.44), (6.51, fy - 0.02, 0.6), M['trim'], 0.004)
    parent([gb], R['gate'])
    mark('m_gate', (6.1, fy - 0.034, 0.52), 0.15, 'xz', brass, 0.004, par=R['gate'])
