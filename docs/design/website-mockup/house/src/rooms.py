"""Interiors and props: utility nook + water heater, kitchen, living room, loft bedroom + ceiling fan, car."""
import bpy, bmesh, math, random
from mathutils import Vector, Matrix
from lib import *
import lib
from house import R, Acc, T, F0, C0, F1, EZ, RX, RZ, MX0, MX1, MY0, MY1, roof_z, GY0

rnd = random.Random(11)
YB = MY1 - T          # inner face of the back wall
CURT = {}
L = {}                # lights registry: name -> light object


def lamp(name, loc, watts, color='#FFC58A', radius=0.05, spot=None):
    ld = D.lights.new(name, 'SPOT' if spot else 'POINT')
    ld.energy = watts
    ld.color = srgb(color)[:3]
    ld.shadow_soft_size = radius
    if spot:
        ld.spot_size = math.radians(spot); ld.spot_blend = 0.6
    o = D.objects.new(name, ld)
    o.location = loc
    link(o)
    L[name] = (o, watts)
    return o


def cushion(name, a, b, mat, r=0.06):
    return box(name, a, b, mat, r)


# ------------------------------------------------------------------ utility
def utility(M):
    cx, cy = 0.68, 3.35
    z = F0
    lathe('wh_pan', [(0, 0), (0.36, 0), (0.37, 0.05), (0.35, 0.05), (0.34, 0.012), (0, 0.012)], (cx, cy, z), M['galv'], 40)
    for k in range(3):
        a = k * 2.094 + 0.5
        cyl('wh_foot', (cx + 0.2 * math.cos(a), cy + 0.2 * math.sin(a), z + 0.012), 0.03, 0.07, M['steel_d'])
    tank = [(0, 0.08), (0.27, 0.08), (0.285, 0.1), (0.285, 1.50), (0.27, 1.56), (0.2, 1.6), (0, 1.615)]
    lathe('wh_tank', tank, (cx, cy, z), M['enamel'], 56)
    for zz in (0.42, 1.38):
        lathe('wh_band', [(0.286, 0), (0.29, 0.004), (0.29, 0.016), (0.286, 0.02)], (cx, cy, z + zz), M['galv'], 56)
    # burner door + sight glass (the glow)
    box('wh_door', (cx - 0.11, cy - 0.30, z + 0.14), (cx + 0.11, cy - 0.27, z + 0.33), M['steel_d'], 0.01)
    R['wh_glow'] = emit('wh_glow', '#FF8A3C', 0.0)
    box('wh_sight', (cx - 0.07, cy - 0.305, z + 0.19), (cx + 0.07, cy - 0.298, z + 0.24), R['wh_glow'], 0.004)
    # gas valve + brass dial + pilot light
    box('wh_valve', (cx + 0.14, cy - 0.31, z + 0.36), (cx + 0.26, cy - 0.22, z + 0.48), M['steel'], 0.01)
    cyl('wh_dial', (cx + 0.2, cy - 0.33, z + 0.42), 0.035, 0.022, M['brass'], axis='y')
    R['wh_led'] = emit('wh_led', '#58E08A', 0.0)
    cyl('wh_ledo', (cx + 0.2, cy - 0.312, z + 0.50), 0.012, 0.01, R['wh_led'], axis='y', bev=0.003)
    tube('wh_gas', [(cx + 0.26, cy - 0.26, z + 0.42), (cx + 0.5, cy - 0.26, z + 0.42), (cx + 0.5, cy - 0.26, z + 0.05), (cx + 0.5, YB - 0.05, z + 0.05)], 0.014, pbr('gaspipe', '#D7B94A', 0.4), smooth=False)
    # flue + draft hood
    lathe('wh_hood', [(0.07, 0.0), (0.14, 0.02), (0.14, 0.04), (0.065, 0.11), (0.065, 0.14)], (cx, cy, z + 1.66), M['galv'], 32)
    for k in range(3):
        a = k * 2.094
        cyl('wh_hoodleg', (cx + 0.1 * math.cos(a), cy + 0.1 * math.sin(a), z + 1.6), 0.006, 0.07, M['galv'], bev=0)
    tube('wh_flue', [(cx, cy, z + 1.78), (cx, cy, z + 2.2), (cx, cy + 0.15, z + 2.45), (cx, cy + 0.3, C0 + 0.02)], 0.065, M['galv'], smooth=False)
    # copper hot/cold lines up to the ceiling and a shutoff valve
    for i, dx in enumerate((-0.14, 0.14)):
        tube(f'wh_pipe{i}', [(cx + dx, cy, z + 1.58), (cx + dx, cy, z + 2.0), (cx + dx, YB - 0.06, z + 2.0), (cx + dx, YB - 0.06, C0)], 0.014, M['copper'], smooth=False)
        cyl(f'wh_nut{i}', (cx + dx, cy, z + 1.6), 0.024, 0.05, M['brass'], segs=6, bev=0.003)
    box('wh_shut', (cx - 0.2, cy - 0.012, z + 1.86), (cx - 0.08, cy + 0.012, z + 1.875), pbr('valve_red', '#B8402E', 0.4), 0.004)
    # relief valve + discharge pipe: the drip
    cyl('wh_tp', (cx + 0.285, cy - 0.06, z + 1.36), 0.022, 0.07, M['brass'], axis='x')
    tube('wh_tpdrain', [(cx + 0.36, cy - 0.06, z + 1.38), (cx + 0.36, cy - 0.06, z + 0.6), (cx + 0.36, cy - 0.06, z + 0.2)], 0.012, M['copper'], smooth=False)
    R['wh_drip_from'] = (cx + 0.36, cy - 0.06, z + 0.2)
    wm = pbr('drop', '#BFD3D6', 0.02, alpha=0.75, coat=1.0, spec=1.0)
    R['wh_drops'] = [lathe(f'wh_drop{i}', [(0, -0.028), (0.019, -0.021), (0.025, -0.004), (0.016, 0.021), (0.0, 0.052)], (0, 0, 0), wm, 14) for i in range(2)]
    for d in R['wh_drops']:
        d.location = (cx + 0.36, cy - 0.06, z + 0.18)
    # puddle: organic outline, slight meniscus
    pts = []
    for i in range(48):
        a = i * 2 * math.pi / 48
        r = 1 + 0.22 * math.sin(2 * a + 1.0) + 0.13 * math.sin(3 * a + 0.3) + 0.07 * math.sin(5 * a)
        pts.append((0.5 * r * math.cos(a) * 1.25, 1.0 * r * math.sin(a)))
    verts = [(0, 0, 0.006)] + [(x * 0.92, y * 0.92, 0.006) for x, y in pts] + [(x, y, 0.0) for x, y in pts]
    faces = [(0, 1 + i, 1 + (i + 1) % 48) for i in range(48)] + [(1 + i, 49 + i, 49 + (i + 1) % 48, 1 + (i + 1) % 48) for i in range(48)]
    pud = mesh_obj('wh_puddle', verts, faces, M['water'], 0, pivot=(0, 0, 0))
    pud.location = (cx + 0.32, cy - 2.2, z + 0.001)
    pud.visible_shadow = False
    # the leak made legible: a wet run down the tank from the relief valve, and a trickle across the tiles to the puddle
    sv, sf = [], []
    path = [(cx + 0.36, cy - 0.10), (cx + 0.39, cy - 0.35), (cx + 0.33, cy - 0.6), (cx + 0.37, cy - 0.85), (cx + 0.32, cy - 1.1), (cx + 0.38, cy - 2.0), (cx + 0.3, cy - 2.9), (cx + 0.34, cy - 3.345)]
    for i in range(41):
        t = i / 40 * (len(path) - 1); k = min(int(t), len(path) - 2); f = t - k
        px = path[k][0] + (path[k + 1][0] - path[k][0]) * f + 0.012 * math.sin(i * 0.9); py = path[k][1] + (path[k + 1][1] - path[k][1]) * f
        w = 0.035 + 0.02 * math.sin(i * 0.55) ** 2
        sv += [(px - w, py, z + 0.002), (px + w, py, z + 0.002), (px, py, z + 0.006)]
    for i in range(40):
        a = i * 3
        sf += [(a, a + 3, a + 5, a + 2), (a + 2, a + 5, a + 4, a + 1)]
    R['wh_run'] = mesh_obj('wh_run', sv, sf, M['water'], 0)
    R['wh_run'].visible_shadow = False
    fall = [box('wh_fall', (cx + 0.2, MY0 - 0.012, 0.0), (cx + 0.5, MY0 - 0.002, z), M['water'], 0.004),
            lathe('wh_pool', [(0, 0), (0.42, 0), (0.4, 0.008), (0, 0.01)], (cx + 0.36, MY0 - 0.3, 0.012), M['water'], 28)]
    fall[1].scale = (1, 0.6, 1); fall[1].location = (0, (MY0 - 0.3) * 0.4, 0)
    R['wh_fall'] = fall
    R['wh_wet'] = box('wh_wet', (cx + 0.268, cy - 0.10, z + 0.12), (cx + 0.292, cy - 0.02, z + 1.36), pbr('wet', '#8FA3A6', 0.03, alpha=0.5, coat=1.0, spec=1.0), 0.01)
    R['wh_puddle'] = pud
    lamp('wh_light', (cx, cy - 0.5, z + 0.24), 0.0, '#FF8A3C', 0.04)
    # washer
    wx0, wy0 = 1.08, YB - 0.66
    box('washer', (wx0, wy0, z), (wx0 + 0.62, YB - 0.02, z + 0.86), M['enamel'], 0.02)
    lathe('washer_ring', [(0.17, 0.0), (0.22, 0.0), (0.22, 0.03), (0.2, 0.04), (0.17, 0.02)], (wx0 + 0.31, wy0 - 0.04, z + 0.42), M['steel'], 40, axis='y', ring=True)
    cyl('washer_glass', (wx0 + 0.31, wy0 - 0.012, z + 0.42), 0.17, 0.02, M['glass_d'], axis='y')
    box('washer_panel', (wx0 + 0.02, wy0 - 0.006, z + 0.72), (wx0 + 0.6, wy0, z + 0.83), M['steel'], 0.004)
    cyl('washer_knob', (wx0 + 0.47, wy0 - 0.03, z + 0.775), 0.035, 0.028, M['steel'], axis='y')
    # shelf with folded towels, jars
    box('u_shelf', (0.95, YB - 0.34, z + 1.42), (1.74, YB, z + 1.455), M['oak_x'], 0.006)
    for xx in (0.98, 1.68):
        box('u_bracket', (xx, YB - 0.3, z + 1.3), (xx + 0.025, YB, z + 1.42), M['black'], 0.004)
    for i, (c, h) in enumerate((('linen', 0.05), ('sagecloth', 0.05), ('linen', 0.05), ('ochre', 0.05))):
        cushion(f'u_towel{i}', (1.0, YB - 0.3, z + 1.455 + i * 0.052), (1.3, YB - 0.04, z + 1.455 + i * 0.052 + h), M[c], 0.02)
    for i, x in enumerate((1.42, 1.56, 1.67)):
        lathe(f'u_jar{i}', [(0, 0), (0.05, 0), (0.055, 0.02), (0.055, 0.16), (0.03, 0.2), (0.03, 0.24), (0, 0.24)], (x, YB - 0.16, z + 1.455), (M['ceramic'], M['sagecloth'], M['terracotta'])[i], 20)
    # laundry basket + mop bucket
    lathe('u_basket', [(0, 0), (0.19, 0), (0.24, 0.36), (0.25, 0.36), (0.25, 0.39), (0.22, 0.39), (0.18, 0.02), (0, 0.02)], (1.42, 2.95, z), pbr('wicker', '#B58E5C', 0.75, noise=0.2, nscale=60, bump=0.8, bscale=90), 28)
    blob('u_laundry', (1.42, 2.95, z + 0.36), 0.2, M['linen'], seed=3, sub=3, rough=0.25, squash=(1, 1, 0.55))
    lathe('u_bucket', [(0, 0), (0.12, 0), (0.15, 0.26), (0.155, 0.26), (0.155, 0.275), (0.14, 0.275), (0.11, 0.012), (0, 0.012)], (0.42, 1.1, z), M['galv'], 28)
    tube('u_mop', [(0.42, 1.1, z + 0.05), (MX0 + T + 0.016, 1.3, z + 1.5)], 0.014, M['oak_z'], smooth=False)
    # electrical panel on left wall
    box('u_panel', (MX0 + T, 1.9, z + 1.25), (MX0 + T + 0.07, 2.3, z + 1.85), M['galv'], 0.008)
    box('u_paneldoor', (MX0 + T + 0.07, 1.93, z + 1.28), (MX0 + T + 0.08, 2.27, z + 1.82), M['galv'], 0.006)
    # bare bulb
    cyl('u_bulbbase', (0.95, 2.4, C0 - 0.05), 0.05, 0.05, M['ceramic'])
    lathe('u_bulb', [(0, -0.09), (0.03, -0.085), (0.042, -0.06), (0.035, -0.03), (0.018, 0.0)], (0.95, 2.4, C0 - 0.05), emit('u_bulb_e', '#FFE0B0', 6.0), 16)
    lamp('u_lamp', (0.95, 2.4, C0 - 0.22), 45.0, '#FFDDB0', 0.05)


# ------------------------------------------------------------------ kitchen
def kitchen(M):
    z = F0
    # fridge
    box('fridge', (1.93, YB - 0.72, z + 0.02), (2.68, YB - 0.02, z + 1.82), M['steel'], 0.02)
    box('fridge_gap', (1.93, YB - 0.725, z + 0.69), (2.68, YB - 0.71, z + 0.70), M['black'], 0)
    for (z0, z1) in ((0.16, 0.6), (0.8, 1.6)):
        tube('fridge_h', [(2.61, YB - 0.74, z + z0), (2.61, YB - 0.78, z + z0 + 0.04), (2.61, YB - 0.78, z + z1 - 0.04), (2.61, YB - 0.74, z + z1)], 0.012, M['steel'])
    # lower cabinets (evergreen), brass pulls
    x0, x1 = 2.74, 4.98
    box('k_plinth', (x0, YB - 0.56, z), (x1, YB, z + 0.1), M['black'], 0.0)
    box('k_carcass', (x0, YB - 0.6, z + 0.1), (x1, YB, z + 0.88), M['green_d'], 0.004)
    doors = [(2.76, 3.18), (3.2, 3.62), (3.64, 4.06)]
    for i, (a, b) in enumerate(doors):
        box(f'k_door{i}', (a + 0.008, YB - 0.622, z + 0.12), (b - 0.008, YB - 0.6, z + 0.87), M['green'], 0.006)
        frame_rect(f'k_doorf{i}', a + 0.07, z + 0.19, b - 0.07, z + 0.8, YB - 0.622, 0.05, 0.008, M['green'], bev=0.003)
        cyl(f'k_pull{i}', ((a + b) / 2, YB - 0.652, z + 0.76), 0.014, 0.03, M['brass'], axis='y')
    # range
    rx0, rx1 = 4.1, 4.86
    box('range', (rx0, YB - 0.64, z + 0.02), (rx1, YB - 0.01, z + 0.9), M['steel'], 0.012)
    box('range_glass', (rx0 + 0.08, YB - 0.647, z + 0.25), (rx1 - 0.08, YB - 0.64, z + 0.62), M['glass_d'], 0.004)
    tube('range_bar', [(rx0 + 0.06, YB - 0.66, z + 0.7), (rx0 + 0.06, YB - 0.7, z + 0.7), (rx1 - 0.06, YB - 0.7, z + 0.7), (rx1 - 0.06, YB - 0.66, z + 0.7)], 0.011, M['steel'], smooth=False)
    for i in range(4):
        cyl(f'range_knob{i}', (rx0 + 0.14 + i * 0.16, YB - 0.668, z + 0.81), 0.022, 0.025, M['brass'], axis='y')
    box('range_top', (rx0, YB - 0.64, z + 0.9), (rx1, YB - 0.01, z + 0.915), M['black'], 0.004)
    for i, (dx, dy) in enumerate(((0.2, 0.18), (0.56, 0.18), (0.2, 0.46), (0.56, 0.46))):
        lathe(f'burner{i}', [(0.05, 0), (0.085, 0), (0.085, 0.012), (0.05, 0.012)], (rx0 + dx, YB - 0.64 + dy, z + 0.915), M['steel_d'], 20, ring=True)
    # kettle on the hob
    lathe('kettle', [(0, 0), (0.085, 0), (0.095, 0.03), (0.09, 0.1), (0.055, 0.15), (0.02, 0.16), (0.02, 0.18), (0, 0.185)], (rx0 + 0.56, YB - 0.18, z + 0.927), M['brass'], 28)
    tube('kettle_h', [(rx0 + 0.49, YB - 0.18, z + 1.06), (rx0 + 0.5, YB - 0.18, z + 1.16), (rx0 + 0.62, YB - 0.18, z + 1.16), (rx0 + 0.63, YB - 0.18, z + 1.06)], 0.008, M['black'])
    # hood
    prism('hood', [(YB - 0.5, 1.72), (YB, 1.72), (YB, 2.3), (YB - 0.32, 2.3), (YB - 0.5, 1.8)], rx0 - 0.03, rx1 + 0.03, M['plaster'], 'x', 0.008)
    box('hood_band', (rx0 - 0.04, YB - 0.51, z + 1.56), (rx1 + 0.04, YB, z + 1.6), M['brass'], 0.004)
    box('hood_stack', (rx0 + 0.18, YB - 0.3, 2.3), (rx1 - 0.18, YB, C0), M['plaster'], 0.006)
    # countertop (pale stone) incl. over cabinets; sink + brass faucet
    stone = pbr('quartz', '#F1EEE7', 0.3, noise=0.03, nscale=12, coat=0.3)
    box('k_counter', (x0 - 0.01, YB - 0.64, z + 0.88), (rx0, YB, z + 0.92), stone, 0.008)
    box('k_counter2', (rx1, YB - 0.64, z + 0.88), (x1, YB, z + 0.92), stone, 0.008)
    box('k_sink', (3.12, YB - 0.5, z + 0.905), (3.68, YB - 0.14, z + 0.924), M['steel'], 0.004)
    box('k_sinkin', (3.15, YB - 0.47, z + 0.91), (3.65, YB - 0.17, z + 0.926), M['steel_d'], 0.0)
    tube('k_faucet', [(3.4, YB - 0.09, z + 0.92), (3.4, YB - 0.09, z + 1.2), (3.4, YB - 0.16, z + 1.27), (3.4, YB - 0.26, z + 1.22), (3.4, YB - 0.27, z + 1.14)], 0.012, M['brass'])
    cyl('k_tap', (3.5, YB - 0.09, z + 0.92), 0.012, 0.06, M['brass'])
    # backsplash tiles
    box('k_splash', (x0, YB - 0.012, z + 0.92), (x1, YB, z + 1.22), M['tile'], 0.0)
    box('k_splash2', (rx0 - 0.03, YB - 0.012, z + 1.22), (rx1 + 0.03, YB, z + 1.6), M['tile'], 0.0)
    # counter things
    lathe('k_crock', [(0, 0), (0.06, 0), (0.07, 0.15), (0.065, 0.16), (0.055, 0.15), (0.05, 0.01), (0, 0.01)], (3.95, YB - 0.2, z + 0.92), M['ceramic'], 20)
    for i in range(4):
        tube(f'k_spoon{i}', [(3.95 + 0.02 * (i - 1.5), YB - 0.2, z + 0.95), (3.95 + 0.05 * (i - 1.5), YB - 0.2 + 0.02 * (i % 2), z + 1.2 + 0.02 * i)], 0.007, M['oak_z'], smooth=False)
    box('k_board', (2.82, YB - 0.06, z + 0.92), (3.06, YB - 0.03, z + 1.26), M['walnut_z'], 0.01).rotation_euler = (0, 0, 0)
    lathe('k_plant_pot', [(0, 0), (0.05, 0), (0.065, 0.1), (0, 0.1)], (4.93 - 0.02, YB - 0.2, z + 0.92), M['terracotta'], 16)
    blob('k_plant', (4.91, YB - 0.2, z + 1.1), 0.1, M['leaf'], seed=9, sub=3, rough=0.4, detail=4)
    # open oak shelves on the left partition, with crockery
    for zz in (1.42, 1.78):
        box('k_shelf', (1.87, 0.9, z + zz), (2.12, 2.5, z + zz + 0.035), M['oak_y'], 0.006)
        for yy in (1.0, 2.38):
            box('k_shelfb', (1.87, yy, z + zz - 0.09), (1.885, yy + 0.02, z + zz), M['black'], 0.003)
            box('k_shelfb2', (1.87, yy, z + zz - 0.012), (2.07, yy + 0.02, z + zz), M['black'], 0.003)
    ys = 1.0
    for i in range(5):
        r = rnd.uniform(0.07, 0.1)
        lathe(f'k_bowl{i}', [(0, 0), (r * 0.5, 0), (r, r * 0.6), (r * 0.94, r * 0.6), (r * 0.45, 0.012), (0, 0.012)], (2.0, ys + r + 0.03, z + 1.455), M['ceramic'] if i % 2 else pbr('glaze', '#8FA79A', 0.3, coat=0.4), 24)
        ys += 2 * r + 0.08
    for i in range(6):
        cyl(f'k_plate{i}', (2.0, 1.15, z + 1.815 + i * 0.014), 0.11, 0.011, M['ceramic'], bev=0.004)
    for i in range(3):
        lathe(f'k_canister{i}', [(0, 0), (0.06, 0), (0.06, 0.16 + i * 0.04), (0.05, 0.17 + i * 0.04), (0.05, 0.19 + i * 0.04), (0, 0.19 + i * 0.04)], (2.0, 1.6 + i * 0.2, z + 1.815), (M['ceramic'], M['oak_z'], M['brass'])[i], 20)
    # island: evergreen base, oak top
    ix0, ix1, iy0, iy1 = 2.75, 4.45, 1.45, 2.2
    box('isl_base', (ix0 + 0.06, iy0 + 0.06, z + 0.08), (ix1 - 0.06, iy1 - 0.02, z + 0.88), M['green'], 0.006)
    box('isl_kick', (ix0 + 0.1, iy0 + 0.1, z), (ix1 - 0.1, iy1 - 0.06, z + 0.08), M['black'], 0)
    for i in range(3):
        a = ix0 + 0.1 + i * 0.52
        frame_rect(f'isl_panel{i}', a, z + 0.18, a + 0.44, z + 0.8, iy0 + 0.06, 0.03, 0.008, M['green'], bev=0.003)
    box('isl_top', (ix0, iy0 - 0.22, z + 0.88), (ix1, iy1 + 0.02, z + 0.935), M['oak_x'], 0.012)
    # stools
    for i, sx in enumerate((3.2, 4.0)):
        cyl(f'stool_seat{i}', (sx, 1.05, z + 0.64), 0.17, 0.035, M['oak_x'], bev=0.012)
        for k in range(4):
            a = k * math.pi / 2 + math.pi / 4
            tube(f'stool_leg{i}{k}', [(sx + 0.11 * math.cos(a), 1.05 + 0.11 * math.sin(a), z + 0.64), (sx + 0.19 * math.cos(a), 1.05 + 0.19 * math.sin(a), z)], 0.012, M['black'], smooth=False)
        tube(f'stool_ring{i}', [(sx + 0.165 * math.cos(a), 1.05 + 0.165 * math.sin(a), z + 0.2) for a in [j * math.pi / 8 for j in range(16)]], 0.008, M['brass'], cyclic=True)
    # island top: fruit bowl, board, vase with branches
    lathe('fruitbowl', [(0, 0), (0.07, 0), (0.17, 0.08), (0.16, 0.085), (0.065, 0.015), (0, 0.015)], (3.2, 1.75, z + 0.935), M['oak_x'], 28)
    for i, (dx, dy, c) in enumerate(((0, 0, '#D9A441'), (0.07, 0.03, '#C9552E'), (-0.06, 0.04, '#D9A441'), (0.01, -0.07, '#8DAA55'), (0.03, 0.02, '#C9552E'))):
        blob(f'fruit{i}', (3.2 + dx, 1.75 + dy, z + 0.99 + (0.05 if i == 4 else 0)), 0.045, pbr('fruit' + c, c, 0.45), seed=i, sub=2, rough=0.05)
    lathe('vase', [(0, 0), (0.05, 0), (0.08, 0.1), (0.06, 0.22), (0.035, 0.27), (0.04, 0.3), (0.03, 0.3), (0.025, 0.27), (0, 0.02)], (4.05, 1.8, z + 0.935), pbr('vase', '#E9E2D3', 0.4), 24)
    for i in range(5):
        a = i * 1.3
        ex, ey, ez = 4.05 + 0.25 * math.cos(a), 1.8 + 0.2 * math.sin(a), z + 1.55 + 0.1 * (i % 3)
        tube(f'branch{i}', [(4.05, 1.8, z + 1.2), (4.05 + 0.05 * math.cos(a), 1.8 + 0.05 * math.sin(a), z + 1.38), (ex, ey, ez)], 0.005, M['bark'])
        for k in range(3):
            blob(f'branchleaf{i}{k}', (ex - 0.06 * k * math.cos(a), ey - 0.05 * k * math.sin(a), ez - 0.06 * k + 0.02), 0.05, M['leaf'], seed=i * 3 + k, sub=2, rough=0.3)
    # pendants
    R['pend_shade'] = []
    for i, px in enumerate((3.15, 4.05)):
        tube(f'pend_cord{i}', [(px, 1.75, C0), (px, 1.75, z + 1.92)], 0.006, M['black'], smooth=False)
        lathe(f'pend{i}', [(0.02, 0.2), (0.03, 0.19), (0.06, 0.14), (0.15, 0.02), (0.16, 0.0), (0.155, 0.0), (0.055, 0.13), (0.02, 0.17)], (px, 1.75, z + 1.72), M['brass'], 36)
        lathe(f'pend_bulb{i}', [(0, 0.0), (0.03, 0.01), (0.04, 0.04), (0.02, 0.09), (0, 0.1)], (px, 1.75, z + 1.75), emit('pend_e', '#FFD9A8', 12.0), 14)
        lamp(f'pend_l{i}', (px, 1.75, z + 1.70), 22.0, '#FFD3A0', 0.05)
        cyl(f'pend_rose{i}', (px, 1.75, C0 - 0.025), 0.05, 0.025, M['brass'])


# ------------------------------------------------------------------ living room
def living(M):
    z = F0
    # rug
    box('rug', (5.55, 0.9, z), (8.0, 2.95, z + 0.018), M['rug'], 0.008)
    box('rug_border', (5.5, 0.85, z), (8.05, 3.0, z + 0.012), M['rug2'], 0.006)
    # sofa
    sx0, sx1, sy0 = 5.75, 7.75, YB - 0.92
    box('sofa_base', (sx0, sy0, z + 0.12), (sx1, YB - 0.04, z + 0.3), M['oat'], 0.04)
    for k in range(4):
        cyl(f'sofa_leg{k}', (sx0 + 0.1 + (k % 2) * (sx1 - sx0 - 0.2), sy0 + 0.1 + (k // 2) * 0.7, z), 0.025, 0.12, M['oak_z'], r2=0.035)
    for k in range(2):
        a = sx0 + 0.17 + k * 0.84
        cushion(f'sofa_seat{k}', (a, sy0 - 0.02, z + 0.3), (a + 0.82, YB - 0.28, z + 0.47), M['oat'], 0.06)
        cushion(f'sofa_back{k}', (a, YB - 0.33, z + 0.42), (a + 0.82, YB - 0.08, z + 0.86), M['oat'], 0.08).rotation_euler = (0, 0, 0)
    for k, a in enumerate((sx0, sx1 - 0.17)):
        cushion(f'sofa_arm{k}', (a, sy0, z + 0.2), (a + 0.17, YB - 0.06, z + 0.62), M['oat'], 0.06)
    for k, (x, c, rz) in enumerate(((sx0 + 0.36, 'sagecloth', 0.2), (sx1 - 0.4, 'rust', -0.25), (sx1 - 0.62, 'linen', -0.1))):
        o = cushion(f'pillow{k}', (x - 0.2, YB - 0.42, z + 0.47), (x + 0.2, YB - 0.3, z + 0.86), M[c], 0.06, ) if False else box(f'pillow{k}', (x - 0.2, YB - 0.42, z + 0.47), (x + 0.2, YB - 0.3, z + 0.85), M[c], 0.055, pivot=(x, YB - 0.36, z + 0.47))
        o.rotation_euler = (-0.25, 0, rz)
    cushion('throw', (sx0 + 0.9, sy0 - 0.05, z + 0.3), (sx0 + 1.25, YB - 0.3, z + 0.49), M['ochre'], 0.03)
    cushion('throw2', (sx0 + 0.9, sy0 - 0.06, z + 0.1), (sx0 + 1.25, sy0 - 0.02, z + 0.45), M['ochre'], 0.015)
    # art above sofa: three frames with abstract colour fields (no text)
    for k, (a, b, c1, c2) in enumerate(((6.0, 6.5, '#245849', '#D8CDB8'), (6.6, 7.1, '#C58E3C', '#E9E2D3'), (7.2, 7.6, '#A9573A', '#D8CDB8'))):
        frame_rect(f'art{k}', a, z + 1.35, b, z + 2.0, YB, 0.025, 0.03, M['oak_z'])
        box(f'art_mat{k}', (a, YB - 0.012, z + 1.35), (b, YB, z + 2.0), M['paper'], 0)
        if k == 1:
            continue
        box(f'art_a{k}', (a + 0.08, YB - 0.016, z + 1.45), (b - 0.08, YB - 0.01, z + 1.72 + 0.05 * k), pbr('art' + c1, c1, 0.8), 0)
        cyl(f'art_b{k}', ((a + b) / 2 + 0.03, YB - 0.021, z + 1.78), 0.09, 0.008, pbr('art' + c2, c2, 0.8), axis='y', bev=0)
    # coffee table: round oak, walnut legs
    cx, cy = 6.75, 2.0
    cyl('ct_top', (cx, cy, z + 0.36), 0.5, 0.04, M['oak_x'], segs=56, bev=0.012)
    for k in range(3):
        a = k * 2.094 + 0.3
        tube(f'ct_leg{k}', [(cx + 0.28 * math.cos(a), cy + 0.28 * math.sin(a), z + 0.36), (cx + 0.38 * math.cos(a), cy + 0.38 * math.sin(a), z)], 0.02, M['walnut_z'], smooth=False)
    for i, (c, w) in enumerate((('#245849', 0.3), ('#E9E2D3', 0.27), ('#A9573A', 0.24))):
        o = box(f'ct_book{i}', (cx - 0.3, cy - 0.1, z + 0.4 + i * 0.032), (cx - 0.3 + w, cy + 0.12, z + 0.43 + i * 0.032), pbr('book' + c, c, 0.7), 0.004, pivot=(cx - 0.15, cy, z + 0.4))
        o.rotation_euler = (0, 0, 0.3 - 0.12 * i)
    lathe('ct_bowl', [(0, 0), (0.05, 0), (0.12, 0.06), (0.115, 0.065), (0.045, 0.012), (0, 0.012)], (cx + 0.18, cy + 0.12, z + 0.4), M['brass'], 24)
    lathe('ct_cup', [(0, 0), (0.035, 0), (0.04, 0.07), (0.036, 0.07), (0.03, 0.01), (0, 0.01)], (cx + 0.15, cy - 0.22, z + 0.4), M['ceramic'], 16)
    # armchair (leather) at right-front, turned toward the sofa
    ax, ay = 7.75, 1.25
    e = empty('armchair', (ax, ay, z))
    parts = [cushion('ac_seat', (ax - 0.36, ay - 0.36, z + 0.2), (ax + 0.36, ay + 0.3, z + 0.44), M['leather'], 0.06),
             cushion('ac_backc', (ax - 0.36, ay + 0.22, z + 0.3), (ax + 0.36, ay + 0.42, z + 0.9), M['leather'], 0.07),
             cushion('ac_arm1', (ax - 0.46, ay - 0.36, z + 0.2), (ax - 0.34, ay + 0.42, z + 0.6), M['leather'], 0.05),
             cushion('ac_arm2', (ax + 0.34, ay - 0.36, z + 0.2), (ax + 0.46, ay + 0.42, z + 0.6), M['leather'], 0.05)]
    for k in range(4):
        parts.append(cyl(f'ac_leg{k}', (ax - 0.38 + (k % 2) * 0.76, ay - 0.3 + (k // 2) * 0.66, z), 0.022, 0.2, M['walnut_z'], r2=0.03))
    parent(parts, e)
    e.rotation_euler = (0, 0, math.radians(-118))
    # floor lamp (brass arc) by the sofa's left end -- the lamp that will not come on
    lx, ly = 5.45, YB - 0.45
    cyl('fl_base', (lx, ly, z), 0.16, 0.025, M['brass'], bev=0.008)
    tube('fl_stem', [(lx, ly, z + 0.02), (lx, ly, z + 1.2), (lx + 0.03, ly - 0.05, z + 1.55), (lx + 0.2, ly - 0.2, z + 1.72), (lx + 0.38, ly - 0.32, z + 1.66)], 0.012, M['brass'])
    R['shade_fl'] = shade('shade_fl', '#EFE3CC', 0.0)
    lathe('fl_shade', [(0.07, 0.2), (0.2, 0.0), (0.195, 0.0), (0.065, 0.195)], (lx + 0.38, ly - 0.32, z + 1.42), R['shade_fl'], 36)
    R['bulb_fl'] = emit('bulb_fl', '#FFD9A8', 0.0)
    lathe('fl_bulb', [(0, 0.0), (0.03, 0.01), (0.04, 0.05), (0.02, 0.1), (0, 0.11)], (lx + 0.38, ly - 0.32, z + 1.46), R['bulb_fl'], 14)
    lamp('fl_l', (lx + 0.38, ly - 0.32, z + 1.43), 0.0, '#FFC88E', 0.06)
    # cord to the outlet on the back wall
    tube('fl_cord', [(lx, ly + 0.05, z + 0.02), (lx - 0.08, ly + 0.25, z + 0.01), (lx - 0.05, YB - 0.04, z + 0.02), (lx - 0.05, YB - 0.03, z + 0.32)], 0.006, M['black'])
    box('outlet', (lx - 0.1, YB - 0.012, z + 0.26), (lx - 0.0, YB, z + 0.4), M['white'], 0.004)
    box('outlet_plug', (lx - 0.07, YB - 0.04, z + 0.3), (lx - 0.03, YB - 0.012, z + 0.34), M['black'], 0.006)
    # side table + table lamp at right end of the sofa
    tx, ty = 8.08, YB - 0.4
    cyl('st_top', (tx, ty, z + 0.5), 0.24, 0.03, M['walnut_x'], bev=0.01)
    cyl('st_stem', (tx, ty, z + 0.02), 0.025, 0.48, M['brass'])
    cyl('st_base', (tx, ty, z), 0.17, 0.02, M['brass'], bev=0.008)
    lathe('tl_base', [(0, 0), (0.07, 0), (0.1, 0.08), (0.075, 0.2), (0.03, 0.27), (0.015, 0.3), (0.015, 0.36), (0, 0.36)], (tx, ty, z + 0.53), pbr('glaze_g', '#245849', 0.25, coat=0.6), 28)
    R['shade_tl'] = shade('shade_tl', '#EFE3CC', 0.0)
    lathe('tl_shade', [(0.1, 0.22), (0.17, 0.0), (0.165, 0.0), (0.095, 0.215)], (tx, ty, z + 0.86), R['shade_tl'], 36)
    lamp('tl_l', (tx, ty, z + 0.95), 0.0, '#FFC88E', 0.06)
    # bookcase on the left partition
    bx = 5.12
    box('bc_back', (bx, 0.55, z), (bx + 0.02, 2.05, z + 1.9), M['oak_z'], 0.004)
    for yy in (0.55, 2.03):
        box('bc_side', (bx, yy, z), (bx + 0.3, yy + 0.025, z + 1.9), M['oak_z'], 0.005)
    for k in range(6):
        zz = z + 0.02 + k * 0.372
        box('bc_shelf', (bx, 0.55, zz), (bx + 0.3, 2.05, zz + 0.025), M['oak_y'], 0.005)
        if k == 5: break
        y = 0.6
        cols = ['#245849', '#E9E2D3', '#A9573A', '#C58E3C', '#3D5A66', '#D8CDB8', '#6B4A36', '#8FA79A', '#2B2B2B']
        while y < 1.95:
            if rnd.random() < 0.12:
                y += rnd.uniform(0.1, 0.25)
                continue
            w = rnd.uniform(0.022, 0.05); h = rnd.uniform(0.2, 0.31); d = rnd.uniform(0.17, 0.24)
            if y + w > 1.99: break
            c = rnd.choice(cols)
            box('bc_book', (bx + 0.03, y, zz + 0.025), (bx + 0.03 + d, y + w, zz + 0.025 + h), pbr('book' + c, c, 0.7), 0.004)
            y += w + 0.003
    lathe('bc_pot', [(0, 0), (0.06, 0), (0.08, 0.12), (0, 0.12)], (bx + 0.16, 1.0, z + 1.9), M['ceramic'], 16)
    blob('bc_plant', (bx + 0.16, 1.0, z + 2.12), 0.14, M['leaf'], seed=21, sub=3, rough=0.45, detail=4)
    # fiddle-leaf plant by the window
    px, py = 8.05, 0.55
    lathe('fp_pot', [(0, 0), (0.15, 0), (0.2, 0.36), (0.21, 0.36), (0.21, 0.4), (0, 0.4)], (px, py, z), pbr('pot_w', '#E6E0D4', 0.6, bump=0.2, bscale=60), 24)
    tube('fp_stem', [(px, py, z + 0.35), (px + 0.02, py, z + 0.9), (px - 0.03, py + 0.02, z + 1.5)], 0.016, M['bark'])
    for k in range(14):
        a = k * 2.4; h = z + 0.75 + k * 0.065
        o = blob(f'fp_leaf{k}', (px + 0.17 * math.cos(a), py + 0.17 * math.sin(a), h), 0.15, M['leaf2' if k % 2 else 'leaf'], seed=50 + k, sub=2, rough=0.12, squash=(1, 0.6, 0.12))
        o.rotation_euler = (0.5 * math.sin(a), -0.5 * math.cos(a) - 0.3, a)
    # curtain rod + linen curtains on the right-wall window
    tube('lv_rod', [(MX1 - T - 0.06, 1.65, z + 2.38), (MX1 - T - 0.06, 3.55, z + 2.38)], 0.012, M['brass'], smooth=False)
    for k, (a, b) in enumerate(((1.68, 1.9), (3.3, 3.52))):
        curtain(f'lv_curt{k}', 'x', MX1 - T - 0.06, a, b, z + 0.05, z + 2.38, M['linen'], folds=3)


def curtain(name, axis, pos, u0, u1, z0, z1, mat, folds=5, amp=0.035, segs=40, rows=12):
    """Pleated curtain hanging from a rod. Returns object; vertices kept regular for animation."""
    verts, faces = [], []
    for r in range(rows + 1):
        zz = z1 - (z1 - z0) * r / rows
        for s in range(segs + 1):
            t = s / segs
            u = u0 + (u1 - u0) * t
            d = amp * math.sin(t * folds * 2 * math.pi) * (0.6 + 0.4 * r / rows)
            verts.append((u, pos + d, zz) if axis == 'y' else (pos + d, u, zz))
    for r in range(rows):
        for s in range(segs):
            a = r * (segs + 1) + s
            faces.append((a, a + 1, a + segs + 2, a + segs + 1))
    o = mesh_obj(name, verts, faces, mat, 0)
    CURT[o.name] = (axis, pos, u0, u1, z0, z1, folds, amp, segs, rows)
    return o


def curtain_pose(o, wind=0.0, phase=0.0):
    """wind 0..1 billows the lower part of the curtain into the room (toward -y), travelling wave by phase."""
    axis, pos, u0, u1, z0, z1, folds, amp, segs, rows = CURT[o.name]
    i = 0
    me = o.data
    for r in range(rows + 1):
        fr = r / rows
        zz = z1 - (z1 - z0) * fr
        for s in range(segs + 1):
            t = s / segs
            u = u0 + (u1 - u0) * t
            d = amp * math.sin(t * folds * 2 * math.pi) * (0.6 + 0.4 * fr)
            bil = wind * (fr ** 1.6) * (0.16 + 0.07 * math.sin(phase + t * 3.0 + fr * 2.5) + 0.04 * math.sin(2 * phase + t * 7.0))
            lift = wind * (fr ** 2) * 0.05 * (1 + math.sin(phase + t * 2.0))
            me.vertices[i].co = (u, pos + d - bil, zz + lift) if axis == 'y' else (pos + d - bil, u, zz + lift)
            i += 1
    me.update()


# ------------------------------------------------------------------ loft bedroom
def bedroom(M):
    z = F1
    box('bed_rug', (2.9, 0.7, z), (5.7, 2.6, z + 0.018), M['rug2'], 0.008)
    bx0, bx1, by0 = 3.4, 5.2, 1.75
    box('bed_head', (bx0 - 0.05, YB - 0.08, z + 0.15), (bx1 + 0.05, YB - 0.01, z + 1.25), M['oak_z'], 0.02)
    box('bed_frame', (bx0 - 0.04, by0 - 0.04, z + 0.18), (bx1 + 0.04, YB - 0.06, z + 0.34), M['oak_x'], 0.012)
    for k in range(4):
        box(f'bed_leg{k}', (bx0 + (k % 2) * (bx1 - bx0 - 0.07), by0 + (k // 2) * 2.0, z), (bx0 + 0.07 + (k % 2) * (bx1 - bx0 - 0.07), by0 + 0.07 + (k // 2) * 2.0, z + 0.18), M['oak_z'], 0.006)
    cushion('bed_matt', (bx0, by0, z + 0.34), (bx1, YB - 0.09, z + 0.56), M['white'], 0.05)
    cushion('bed_duvet', (bx0 - 0.03, by0 - 0.03, z + 0.5), (bx1 + 0.03, YB - 0.75, z + 0.66), M['linen'], 0.06)
    cushion('bed_fold', (bx0 - 0.03, YB - 0.95, z + 0.6), (bx1 + 0.03, YB - 0.7, z + 0.7), M['white'], 0.04)
    cushion('bed_throw', (bx0 - 0.05, by0 + 0.15, z + 0.63), (bx1 + 0.05, by0 + 0.7, z + 0.69), M['ochre'], 0.025)
    cushion('bed_throw_l', (bx0 - 0.055, by0 + 0.15, z + 0.3), (bx0 - 0.03, by0 + 0.7, z + 0.66), M['ochre'], 0.012)
    for k, x in enumerate((bx0 + 0.08, bx0 + 0.94)):
        o = box(f'bed_pillow{k}', (x, YB - 0.6, z + 0.56), (x + 0.78, YB - 0.2, z + 0.74), M['white'], 0.07, pivot=(x + 0.39, YB - 0.2, z + 0.56))
        o.rotation_euler = (0.5, 0, 0)
    o = box('bed_pillow_s', (4.05, YB - 0.72, z + 0.6), (4.55, YB - 0.5, z + 0.85), M['sagecloth'], 0.06, pivot=(4.3, YB - 0.5, z + 0.6))
    o.rotation_euler = (0.45, 0, 0)
    box('bench', (bx0 + 0.15, by0 - 0.5, z + 0.4), (bx1 - 0.15, by0 - 0.12, z + 0.45), M['oak_x'], 0.012)
    for k in range(4):
        tube(f'bench_leg{k}', [(bx0 + 0.25 + (k % 2) * 1.3, by0 - 0.44 + (k // 2) * 0.26, z + 0.4), (bx0 + 0.2 + (k % 2) * 1.4, by0 - 0.46 + (k // 2) * 0.3, z)], 0.014, M['black'], smooth=False)
    cushion('bench_blanket', (bx0 + 0.9, by0 - 0.48, z + 0.45), (bx0 + 1.4, by0 - 0.14, z + 0.55), M['rust'], 0.03)
    # nightstands + lamps
    R['shade_bed'] = shade('shade_bed', '#EFE3CC', 2.5)
    for k, nx in enumerate((bx0 - 0.5, bx1 + 0.5)):
        box(f'ns{k}', (nx - 0.24, YB - 0.42, z + 0.12), (nx + 0.24, YB - 0.02, z + 0.55), M['oak_x'], 0.012)
        box(f'ns_dr{k}', (nx - 0.21, YB - 0.432, z + 0.33), (nx + 0.21, YB - 0.42, z + 0.52), M['oak_x'], 0.006)
        cyl(f'ns_knob{k}', (nx, YB - 0.454, z + 0.425), 0.014, 0.022, M['brass'], axis='y')
        for j in range(4):
            cyl(f'ns_leg{k}{j}', (nx - 0.2 + (j % 2) * 0.4, YB - 0.38 + (j // 2) * 0.32, z), 0.015, 0.12, M['oak_z'])
        lathe(f'nl_base{k}', [(0, 0), (0.06, 0), (0.07, 0.02), (0.02, 0.05), (0.015, 0.26), (0, 0.26)], (nx, YB - 0.22, z + 0.55), M['brass'], 24)
        lathe(f'nl_shade{k}', [(0.08, 0.17), (0.13, 0.0), (0.125, 0.0), (0.075, 0.165)], (nx, YB - 0.22, z + 0.76), R['shade_bed'], 32)
        lamp(f'nl_l{k}', (nx, YB - 0.22, z + 0.84), 9.0, '#FFC88E', 0.05)
    # curtains on the two back windows: rod + sheer panels (these stir when the fan runs)
    R['curtains'] = []
    for k, (a, b) in enumerate(((1.85, 2.75), (5.85, 6.75))):
        tube(f'bd_rod{k}', [(a - 0.18, YB - 0.07, 5.47), (b + 0.18, YB - 0.07, 5.47)], 0.011, M['brass'], smooth=False)
        for j, (u0, u1) in enumerate(((a - 0.14, a + 0.3), (b - 0.3, b + 0.14))):
            c = curtain(f'bd_curt{k}{j}', 'y', YB - 0.07, u0, u1, z + 0.08, 5.47, M['sheer'], folds=3, amp=0.03)
            R['curtains'].append(c)
    # dresser under the left slope, mirror, plant
    box('dresser', (MX0 + T + 0.03, 1.2, z + 0.1), (MX0 + T + 0.5, 2.7, z + 0.82), M['oak_y'], 0.012)
    for k in range(3):
        box(f'dr_drawer{k}', (MX0 + T + 0.5, 1.23, z + 0.13 + k * 0.23), (MX0 + T + 0.512, 2.67, z + 0.34 + k * 0.23), M['oak_y'], 0.006)
        for yy in (1.6, 2.3):
            cyl(f'dr_knob{k}{yy}', (MX0 + T + 0.512, yy, z + 0.235 + k * 0.23), 0.014, 0.02, M['brass'], axis='x')
    for k in range(4):
        cyl(f'dr_leg{k}', (MX0 + T + 0.08 + (k % 2) * 0.37, 1.26 + (k // 2) * 1.38, z), 0.016, 0.1, M['oak_z'])
    lathe('dr_vase', [(0, 0), (0.06, 0), (0.09, 0.12), (0.05, 0.24), (0.04, 0.3), (0, 0.3)], (MX0 + T + 0.27, 1.55, z + 0.82), M['terracotta'], 24)
    blob('dr_plant', (MX0 + T + 0.27, 1.55, z + 1.28), 0.2, M['leaf'], seed=33, sub=3, rough=0.5, detail=4)
    for i, c in enumerate(('#245849', '#E9E2D3', '#C58E3C')):
        box(f'dr_book{i}', (MX0 + T + 0.12, 2.1, z + 0.82 + i * 0.03), (MX0 + T + 0.38, 2.5, z + 0.848 + i * 0.03), pbr('book' + c, c, 0.7), 0.004)
    # reading chair + small desk under the right slope
    dx = MX1 - T
    box('desk_top', (dx - 0.62, 1.0, z + 0.72), (dx - 0.03, 2.3, z + 0.76), M['oak_y'], 0.01)
    for k in range(4):
        tube(f'desk_leg{k}', [(dx - 0.56 + (k % 2) * 0.48, 1.06 + (k // 2) * 1.18, z + 0.72), (dx - 0.58 + (k % 2) * 0.52, 1.04 + (k // 2) * 1.22, z)], 0.015, M['black'], smooth=False)
    lathe('desk_lamp', [(0, 0), (0.07, 0), (0.07, 0.015), (0.012, 0.03), (0.012, 0.3), (0, 0.3)], (dx - 0.2, 2.1, z + 0.76), M['brass'], 20)
    lathe('desk_lampsh', [(0.03, 0.1), (0.09, 0.0), (0.085, 0.0), (0.025, 0.095)], (dx - 0.2, 2.1, z + 1.03), M['green'], 24)
    for i, c in enumerate(('#A9573A', '#E9E2D3')):
        box(f'desk_book{i}', (dx - 0.5, 1.2, z + 0.76 + i * 0.03), (dx - 0.22, 1.6, z + 0.788 + i * 0.03), pbr('book' + c, c, 0.7), 0.004)
    cyl('chair_seat', (dx - 0.95, 1.6, z + 0.44), 0.2, 0.035, M['oak_x'], bev=0.012)
    for k in range(4):
        a = k * math.pi / 2 + 0.78
        tube(f'chair_leg{k}', [(dx - 0.95 + 0.14 * math.cos(a), 1.6 + 0.14 * math.sin(a), z + 0.44), (dx - 0.95 + 0.2 * math.cos(a), 1.6 + 0.2 * math.sin(a), z)], 0.013, M['oak_z'], smooth=False)
    tube('chair_back', [(dx - 1.1, 1.45, z + 0.46), (dx - 1.18, 1.45, z + 0.85), (dx - 1.18, 1.75, z + 0.85), (dx - 1.1, 1.75, z + 0.46)], 0.013, M['oak_z'])
    # round mirror on the back wall, left of the left window
    lathe('mirror_f', [(0.26, 0), (0.29, 0), (0.29, 0.025), (0.26, 0.025)], (1.0, YB - 0.025, z + 1.15), M['oak_z'], 48, axis='y', ring=True)
    cyl('mirror_g', (1.0, YB - 0.012, z + 1.15), 0.262, 0.01, M['linen'], axis='y', bev=0)
    # framed print right of right window
    frame_rect('bd_art', 7.25, z + 0.75, 7.75, z + 1.4, YB, 0.025, 0.03, M['oak_z'])
    box('bd_art_m', (7.25, YB - 0.012, z + 0.75), (7.75, YB, z + 1.4), M['paper'], 0)
    ceiling_fan(M)


def ceiling_fan(M):
    fx, fy, ztop = RX, 1.55, RZ - 0.3
    zf = 5.72
    piv = empty('fan_pivot', (fx, fy, ztop)); R['fan_pivot'] = piv          # wobble pivot at the ridge beam
    parts = [lathe('fan_canopy', [(0, 0), (0.07, 0), (0.07, -0.02), (0.03, -0.08), (0, -0.08)], (fx, fy, ztop), M['brass'], 24),
             cyl('fan_rod', (fx, fy, zf + 0.1), 0.014, ztop - zf - 0.15, M['brass'], bev=0),
             lathe('fan_motor', [(0, 0.12), (0.05, 0.12), (0.11, 0.08), (0.125, 0.02), (0.11, -0.03), (0.06, -0.06), (0, -0.06)], (fx, fy, zf), pbr('fan_white', '#F2EEE6', 0.35, coat=0.3), 36)]
    R['fan_glow'] = shade('fan_globe', '#F3EDE0', 1.5)
    parts.append(lathe('fan_globe', [(0.06, -0.05), (0.085, -0.09), (0.08, -0.14), (0.04, -0.175), (0, -0.18)], (fx, fy, zf), R['fan_glow'], 28))
    rot = empty('fan_rotor', (fx, fy, zf)); R['fan_rotor'] = rot
    blades = []
    for k in range(5):
        a = k * 2 * math.pi / 5
        outline = [(0.13, -0.04), (0.3, -0.075), (0.78, -0.085), (0.85, -0.05), (0.87, 0.0), (0.85, 0.05), (0.78, 0.085), (0.3, 0.075), (0.13, 0.04)]
        bl = mesh_obj(f'fan_blade{k}', [(x, y, 0.0) for x, y in outline], [tuple(range(len(outline)))], M['oak_x'], 0, smooth=False, pivot=(0, 0, 0))
        sm = bl.modifiers.new('s', 'SOLIDIFY'); sm.thickness = 0.012; sm.offset = 0
        bv = bl.modifiers.new('b', 'BEVEL'); bv.width = 0.004; bv.segments = 2
        bl.location = (fx, fy, zf + 0.03); bl.rotation_euler = (math.radians(12), 0, a)
        arm = box(f'fan_arm{k}', (0.08, -0.02, -0.006), (0.3, 0.02, 0.004), M['brass'], 0.003, pivot=(0, 0, 0))
        arm.location = (fx, fy, zf + 0.022); arm.rotation_euler = (math.radians(12), 0, a)
        blades += [bl, arm]
    parent(blades, rot)
    parent(parts + [rot], piv)
    lamp('fan_l', (fx, fy, zf - 0.26), 14.0, '#FFD9B0', 0.08)
    parent([L['fan_l'][0]], piv)


def fan_pose(angle, tilt=0.0, tilt_dir=0.0):
    R['fan_rotor'].rotation_euler = (0, 0, angle)
    R['fan_pivot'].rotation_euler = (tilt * math.cos(tilt_dir), tilt * math.sin(tilt_dir), 0)


# ------------------------------------------------------------------ car (generic, unbranded estate car)
def car(M, loc=(-2.5, -4.9, 0.05), heading=math.pi / 2):
    """Built nose toward +x in local space, then rotated so it faces the garage (+y)."""
    paint = pbr('carpaint', '#245849', 0.28, coat=1.0, metal=0.25)
    st = [  # s, half-width, z bottom, z top
        (-2.15, 0.62, 0.42, 0.62), (-2.08, 0.80, 0.30, 0.86), (-1.6, 0.86, 0.24, 0.93), (-0.5, 0.88, 0.22, 0.95),
        (0.6, 0.88, 0.22, 0.94), (1.35, 0.86, 0.24, 0.90), (1.95, 0.80, 0.28, 0.80), (2.15, 0.64, 0.40, 0.64)]
    verts, faces = [], []
    for s, w, zb, zt in st:
        verts += [(s, -w * 0.82, zb), (s, w * 0.82, zb), (s, w, zb + 0.14), (s, w, zt - 0.12), (s, w * 0.9, zt), (s, -w * 0.9, zt), (s, -w, zt - 0.12), (s, -w, zb + 0.14)]
    n = 8
    for i in range(len(st) - 1):
        for k in range(n):
            a, b = i * n + k, i * n + (k + 1) % n
            faces.append((a, b, b + n, a + n))
    faces.append(tuple(range(n - 1, -1, -1))); faces.append(tuple(range((len(st) - 1) * n, len(st) * n)))
    body = mesh_obj('car_body', verts, faces, paint, 0, pivot=(0, 0, 0))
    bm = bmesh.new(); bm.from_mesh(body.data); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(body.data); bm.free()
    sub = body.modifiers.new('sub', 'SUBSURF'); sub.levels = 2; sub.render_levels = 3
    # wheel-arch cuts
    wheels_at = [(-1.32, 1), (1.34, 1), (-1.32, -1), (1.34, -1)]
    for i, wx in enumerate((-1.32, 1.34)):
        c = cyl(f'car_archcut{i}', (wx, -1.2, 0.34), 0.4, 2.4, None, axis='y', pivot=(0, 0, 0), bev=0)
        c.hide_render = True; c.hide_viewport = True
        md = body.modifiers.new(f'arch{i}', 'BOOLEAN'); md.object = c; md.operation = 'DIFFERENCE'; md.solver = 'EXACT'
        R.setdefault('car_cutters', []).append(c)
    # greenhouse: one lofted cabin; glass on the sides, paint on roof and pillars
    gst = [(-2.04, 0.74, 0.98), (-1.9, 0.78, 1.36), (-1.78, 0.79, 1.40), (-0.66, 0.80, 1.45), (-0.56, 0.80, 1.45),
           (0.16, 0.79, 1.43), (0.3, 0.78, 1.41), (1.02, 0.74, 0.97)]
    zb = 0.86
    verts, faces, mats = [], [], []
    for s, w, zt in gst:
        verts += [(s, -w, zb), (s, w, zb), (s, w * 0.985, zb + 0.1), (s, w * 0.86, zt - 0.06), (s, w * 0.66, zt), (s, -w * 0.66, zt), (s, -w * 0.86, zt - 0.06), (s, -w * 0.985, zb + 0.1)]
    n = 8
    for i in range(len(gst) - 1):
        pillar = i in (1, 3, 5)
        for k in range(n):
            a, b = i * n + k, i * n + (k + 1) % n
            faces.append((a, b, b + n, a + n))
            roof = k in (3, 4, 5) and 1 <= i <= 5
            mats.append(1 if (pillar or roof or k in (1, 7) or k == 0) else 0)
    faces.append(tuple(range(n - 1, -1, -1))); mats.append(0)
    faces.append(tuple(range((len(gst) - 1) * n, len(gst) * n))); mats.append(0)
    gh = mesh_obj('car_cabin', verts, faces, M['glass_d'], 0, pivot=(0, 0, 0))
    gh.data.materials.append(paint)
    for p, mi in zip(gh.data.polygons, mats):
        p.material_index = mi
    bm = bmesh.new(); bm.from_mesh(gh.data); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(gh.data); bm.free()
    s2 = gh.modifiers.new('sub', 'SUBSURF'); s2.levels = 2; s2.render_levels = 3
    parts = [body, gh]
    for sgn in (-1, 1):
        parts.append(tube('car_belt', [(-2.0, sgn * 0.84, 0.93), (-0.5, sgn * 0.89, 0.96), (1.0, sgn * 0.87, 0.94)], 0.012, M['steel']))
        ln = pbr('car_line', '#0F2A22', 0.6)
        for (sa, za, sb, zb_) in ((0.98, 0.36, 0.98, 0.93), (-0.08, 0.36, -0.08, 0.93), (-1.0, 0.5, -1.0, 0.93), (-0.08, 0.36, 0.98, 0.36)):
            parts.append(tube('car_seam', [(sa, sgn * 0.874, za), ((sa + sb) / 2, sgn * 0.881, (za + zb_) / 2), (sb, sgn * 0.874, zb_)], 0.006, ln, res=4))
        parts.append(box('car_handle', (-0.35, sgn * 0.885 - 0.01, 0.8), (-0.2, sgn * 0.885 + 0.01, 0.825), M['steel'], 0.006))
        parts.append(box('car_handle', (0.45, sgn * 0.885 - 0.01, 0.8), (0.6, sgn * 0.885 + 0.01, 0.825), M['steel'], 0.006))
        parts.append(lathe('car_mirror', [(0, 0), (0.05, 0.01), (0.06, 0.05), (0.04, 0.09), (0, 0.1)], (0.95, sgn * 0.93, 0.98), paint, 12, axis='x'))
    # wheels
    tyre = [(0.17, -0.1), (0.3, -0.105), (0.335, -0.08), (0.345, 0.0), (0.335, 0.08), (0.3, 0.105), (0.17, 0.1)]
    for i, (wx, sgn) in enumerate(wheels_at):
        parts.append(lathe(f'car_tyre{i}', tyre, (wx, sgn * 0.76, 0.345), M['rubber'], 36, axis='y', pivot=(0, 0, 0)))
        parts.append(lathe(f'car_hub{i}', [(0, 0.1 * sgn), (0.06, 0.11 * sgn), (0.16, 0.095 * sgn), (0.2, 0.085 * sgn), (0.2, 0.05 * sgn)], (wx, sgn * 0.76, 0.345), M['steel'], 28, axis='y', pivot=(0, 0, 0)))
    # bumpers, lights, plates-free
    for s, nm in ((2.16, 'f'), (-2.16, 'r')):
        parts.append(tube(f'car_bumper{nm}', [(s - 0.12 * (1 if s > 0 else -1), -0.84, 0.42), (s, -0.7, 0.42), (s + 0.02 * (1 if s > 0 else -1), 0, 0.42), (s, 0.7, 0.42), (s - 0.12 * (1 if s > 0 else -1), 0.84, 0.42)], 0.045, M['steel']))
    R['car_head'] = emit('car_head', '#FFF1D6', 0.0)
    R['car_tail'] = emit('car_tail', '#FF2A1A', 0.0)
    for sgn in (-1, 1):
        parts.append(lathe('car_headl', [(0, 0.03), (0.07, 0.02), (0.085, 0.0), (0.09, -0.03)], (2.08, sgn * 0.56, 0.66), R['car_head'], 20, axis='x', pivot=(0, 0, 0)))
        parts.append(lathe('car_headr', [(0.085, 0.0), (0.1, 0.0), (0.1, -0.04), (0.085, -0.04)], (2.08, sgn * 0.56, 0.66), M['steel'], 20, axis='x', pivot=(0, 0, 0)))
        parts.append(box('car_taill', (-2.14, sgn * 0.62 - 0.1, 0.62), (-2.09, sgn * 0.62 + 0.1, 0.76), R['car_tail'], 0.012))
    parts.append(box('car_grille', (2.1, -0.36, 0.5), (2.16, 0.36, 0.72), M['black'], 0.02))
    for k in range(5):
        parts.append(box('car_grillbar', (2.15, -0.34, 0.52 + k * 0.04), (2.168, 0.34, 0.535 + k * 0.04), M['steel'], 0.003))
    parts.append(box('car_under', (-1.9, -0.7, 0.2), (1.9, 0.7, 0.3), M['black'], 0.02))
    e = empty('car', (0, 0, 0))
    for p in parts + R['car_cutters']:
        p.parent = e
    e.location = loc
    e.rotation_euler = (0, 0, heading)
    R['car'] = e
    hl = lamp('car_hl', (2.3, 0, 0.66), 0.0, '#FFF1D6', 0.1, spot=70)
    hl.rotation_euler = (math.radians(84), 0, -math.pi / 2)
    hl.parent = e
    tl = lamp('car_tl', (-2.35, 0, 0.6), 0.0, '#FF3A22', 0.15)
    tl.parent = e


def car_pose(s):
    """Car's path from the kerb into the garage. s=0 waiting at the kerb (nose west), s=1 parked inside. -> (x, y, heading)"""
    Rr, x0, ys = 2.2, -0.3, -8.72
    segs = [9.3, Rr * math.pi / 2, 7.5]                      # straight along the kerb, right turn, up the drive
    d = s * sum(segs)
    if d <= segs[0]:
        return (9.0 - d, ys, math.pi)
    d -= segs[0]
    if d <= segs[1]:
        a = d / Rr
        return (x0 - Rr * math.sin(a), ys + Rr * (1 - math.cos(a)), math.pi - a)
    d -= segs[1]
    return (x0 - Rr, ys + Rr + d, math.pi / 2)


def seam(parts, name, a, b, mat):
    parts.append(box(name, a, b, mat, 0))


def van(M):
    """Plain panel van: no lettering, no badge. Shut-lines, glass, mirrors, handles, arches, rack and ladder. Nose toward +x."""
    paint = pbr('vanpaint', '#EEE8DC', 0.3, coat=0.8)
    dark = pbr('van_dark', '#2A2B2C', 0.6); line = pbr('van_line', '#3B3A37', 0.7)
    st = [(-2.5, 0.90, 0.46, 1.90), (-2.44, 0.96, 0.36, 2.02), (-1.0, 0.96, 0.34, 2.05), (0.5, 0.96, 0.34, 2.04), (0.8, 0.96, 0.34, 1.99),
          (1.5, 0.95, 0.34, 1.16), (2.2, 0.92, 0.36, 1.04), (2.42, 0.90, 0.38, 0.97), (2.5, 0.78, 0.5, 0.86)]
    verts, faces, mats = [], [], []
    for s, w, zb, zt in st:
        verts += [(s, -w * 0.88, zb), (s, w * 0.88, zb), (s, w, zb + 0.12), (s, w, zt - 0.18), (s, w * 0.93, zt), (s, -w * 0.93, zt), (s, -w, zt - 0.18), (s, -w, zb + 0.12)]
    n = 8
    for i in range(len(st) - 1):
        for k in range(n):
            a, b = i * n + k, i * n + (k + 1) % n
            faces.append((a, b, b + n, a + n))
            mats.append(1 if (i == 4 and k == 4) else 0)                # windscreen
    faces.append(tuple(range(n - 1, -1, -1))); mats.append(0)
    faces.append(tuple(range((len(st) - 1) * n, len(st) * n))); mats.append(0)
    body = mesh_obj('van_body', verts, faces, paint, 0, pivot=(0, 0, 0))
    body.data.materials.append(M['glass_d'])
    for p, mi in zip(body.data.polygons, mats):
        p.material_index = mi
    bm = bmesh.new(); bm.from_mesh(body.data); bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    cl = bm.edges.layers.float.get('crease_edge') or bm.edges.layers.float.new('crease_edge')
    for e_ in bm.edges:
        e_[cl] = 0.55
    bm.to_mesh(body.data); bm.free()
    sub = body.modifiers.new('sub', 'SUBSURF'); sub.levels = 2; sub.render_levels = 3
    cut = []
    WX = (-1.5, 1.62)
    for i, wx in enumerate(WX):
        c = cyl(f'van_archcut{i}', (wx, -1.3, 0.37), 0.45, 2.6, None, axis='y', pivot=(0, 0, 0), bev=0)
        c.hide_render = True; c.hide_viewport = True
        md = body.modifiers.new(f'arch{i}', 'BOOLEAN'); md.object = c; md.operation = 'DIFFERENCE'; md.solver = 'EXACT'
        cut.append(c)
    parts = [body, box('van_inner', (-2.2, -0.8, 0.3), (2.2, 0.8, 0.9), M['black'], 0)]
    tyre = [(0.19, -0.11), (0.31, -0.115), (0.355, -0.09), (0.37, -0.03), (0.37, 0.03), (0.355, 0.09), (0.31, 0.115), (0.19, 0.11)]
    for i, (wx, sgn) in enumerate(((WX[0], 1), (WX[1], 1), (WX[0], -1), (WX[1], -1))):
        parts.append(lathe(f'van_tyre{i}', tyre, (wx, sgn * 0.82, 0.37), M['rubber'], 40, axis='y', pivot=(0, 0, 0)))
        parts.append(lathe(f'van_rim{i}', [(0, 0.085 * sgn), (0.05, 0.1 * sgn), (0.07, 0.07 * sgn), (0.17, 0.075 * sgn), (0.2, 0.1 * sgn), (0.215, 0.1 * sgn), (0.215, 0.04 * sgn)], (wx, sgn * 0.82, 0.37), M['steel'], 32, axis='y', pivot=(0, 0, 0)))
        pass
    for sgn in (-1, 1):
        y = sgn * 0.963
        # glass: cab door window (follows the screen rake) and a fixed quarter light
        parts.append(prism('van_win', [(0.22, 1.26), (1.34, 1.26), (0.98, 1.80), (0.22, 1.80)], y - 0.006, y + 0.006, M['glass_d'], 'y', 0.004))
        parts += frame_rect('van_winf', 0.0, 0.0, 0.0, 0.0, 0, 0, 0, dark)[:0]
        # shut-lines: cab door, sliding door, sill
        for (a, b) in (((0.14, y - 0.004, 0.5), (0.155, y + 0.004, 1.9)), ((1.38, y - 0.004, 0.5), (1.395, y + 0.004, 1.22)),
                       ((-1.32, y - 0.004, 0.5), (-1.305, y + 0.004, 1.92)), ((-1.32, y - 0.004, 1.905), (0.155, y + 0.004, 1.92)),
                       ((-2.3, y - 0.004, 0.495), (1.6, y + 0.004, 0.51))):
            seam(parts, 'van_seam', a, b, line)
        parts.append(box('van_rub', (-2.35, y - 0.012, 0.86), (2.0, y + 0.012, 0.93), dark, 0.008))
        parts.append(box('van_stripe', (-2.35, y - 0.006, 1.0), (1.5, y + 0.006, 1.035), M['brass'], 0))
        parts.append(box('van_handle', (0.2, y - 0.014, 1.1), (0.33, y + 0.014, 1.135), dark, 0.006))
        parts.append(box('van_handle2', (-0.02, y - 0.014, 1.1), (0.1, y + 0.014, 1.135), dark, 0.006))
        parts.append(tube('van_mstalk', [(1.3, sgn * 0.96, 1.3), (1.38, sgn * 1.1, 1.36)], 0.014, dark, smooth=False))
        parts.append(box('van_mirror', (1.34, sgn * 1.13 - 0.05, 1.26), (1.4, sgn * 1.13 + 0.05, 1.5), dark, 0.015))
        parts.append(lathe('van_headl', [(0, 0.03), (0.085, 0.02), (0.1, 0.0), (0.105, -0.03)], (2.44, sgn * 0.62, 0.8), emit('van_head', '#FFF1D6', 1.5), 20, axis='x', pivot=(0, 0, 0)))
        parts.append(lathe('van_headr', [(0.1, 0.0), (0.118, 0.0), (0.118, -0.04), (0.1, -0.04)], (2.44, sgn * 0.62, 0.8), M['steel'], 20, axis='x', pivot=(0, 0, 0), ring=True))
        parts.append(box('van_ind', (2.42, sgn * 0.62 - 0.07, 0.62), (2.46, sgn * 0.62 + 0.07, 0.67), pbr('amber', '#E08A2C', 0.3), 0.008))
        parts.append(box('van_taill', (-2.515, sgn * 0.8 - 0.05, 0.95), (-2.47, sgn * 0.8 + 0.05, 1.35), emit('van_tail', '#C8281A', 0.5), 0.01))
        parts.append(box('van_rackrail', (-2.2, sgn * 0.8 - 0.015, 2.16), (0.6, sgn * 0.8 + 0.015, 2.19), dark, 0.006))
        for s_ in (-2.0, -0.8, 0.4):
            parts.append(box('van_rackleg', (s_ - 0.015, sgn * 0.8 - 0.015, 2.03), (s_ + 0.015, sgn * 0.8 + 0.015, 2.17), dark, 0.004))
    for s_ in (-2.0, -0.8, 0.4):
        parts.append(box('van_rackbar', (s_ - 0.02, -0.82, 2.17), (s_ + 0.02, 0.82, 2.2), dark, 0.006))
    parts.append(box('van_bumper_f', (2.44, -0.9, 0.34), (2.58, 0.9, 0.52), dark, 0.03))
    parts.append(box('van_bumper_r', (-2.6, -0.9, 0.36), (-2.48, 0.9, 0.52), dark, 0.03))
    parts.append(box('van_grille', (2.46, -0.42, 0.6), (2.515, 0.42, 0.9), M['black'], 0.02))
    for k in range(4):
        parts.append(box('van_grillbar', (2.51, -0.4, 0.64 + k * 0.065), (2.525, 0.4, 0.66 + k * 0.065), M['steel_d'], 0.003))
    for (a, b) in (((-2.508, -0.004, 0.55), (-2.498, 0.004, 1.92)), ((-2.508, -0.86, 0.55), (-2.498, -0.85, 1.9)), ((-2.508, 0.85, 0.55), (-2.498, 0.86, 1.9))):
        seam(parts, 'van_rearseam', a, b, line)
    for sgn in (-1, 1):
        parts.append(box('van_rearwin', (-2.512, sgn * 0.43 - 0.3, 1.3), (-2.5, sgn * 0.43 + 0.3, 1.75), M['glass_d'], 0.006))
        parts.append(box('van_rearh', (-2.52, sgn * 0.08 - 0.02, 1.05), (-2.5, sgn * 0.08 + 0.02, 1.2), dark, 0.005))
    # ladder on the rack
    for sgn in (-1, 1):
        parts.append(box('van_ladder', (-2.3, sgn * 0.24 - 0.022, 2.2), (0.8, sgn * 0.24 + 0.022, 2.28), M['galv'], 0.006))
    for i in range(11):
        parts.append(box('van_rung', (-2.2 + i * 0.29, -0.24, 2.225), (-2.17 + i * 0.29, 0.24, 2.255), M['galv'], 0.004))
    e = empty('van', (0, 0, 0))
    for p in parts + cut:
        p.parent = e
    R['van'] = e
    e.rotation_euler = (0, 0, math.pi)
    e.location = (-3.4, -8.72, 0.012)


def figure(M):
    """A tradesperson as a painted scale figure (the kind that stands in an architect's model): rounded forms, dot eyes,
    cap, rolled sleeves, tool belt, knee pads, boots. Built facing +y at the origin; then turned and placed at the door."""
    skin = pbr('fig_skin', '#C6916B', 0.55); shirt = pbr('fig_shirt', '#6C8292', 0.8, bump=0.25, bscale=500)
    trous = pbr('fig_trous', '#39424E', 0.85, bump=0.25, bscale=500); boot = pbr('fig_boot', '#5A3F2A', 0.55)
    belt = pbr('fig_belt', '#7A5230', 0.55); hair = pbr('fig_hair', '#3A2A1E', 0.8)
    P = []
    for sx in (-0.105, 0.105):
        b_ = lathe('fig_boot', [(0, 0), (0.07, 0), (0.078, 0.03), (0.07, 0.1), (0.06, 0.17), (0, 0.17)], (0, 0, 0), boot, 16, pivot=(0, 0, 0))
        b_.scale = (1, 1.55, 1); b_.location = (sx, 0.035, 0); P.append(b_)
        s_ = box('fig_sole', (sx - 0.075, -0.075, 0.0), (sx + 0.075, 0.15, 0.022), M['black'], 0.01); P.append(s_)
        P.append(tube('fig_leg', [(sx, 0, 0.15), (sx * 1.02, 0.02, 0.5), (sx * 0.9, 0, 0.92)], 0.075, trous))
        P.append(box('fig_knee', (sx - 0.062, 0.04, 0.44), (sx + 0.062, 0.1, 0.58), M['black'], 0.025))
    t_ = lathe('fig_torso', [(0, 0.86), (0.16, 0.87), (0.19, 0.97), (0.195, 1.27), (0.175, 1.41), (0.09, 1.48), (0, 1.49)], (0, 0, 0), shirt, 28, pivot=(0, 0, 0))
    t_.scale = (1, 0.7, 1); P.append(t_)
    b2 = lathe('fig_belt', [(0.19, 0.91), (0.205, 0.91), (0.205, 0.975), (0.19, 0.975)], (0, 0, 0), belt, 28, pivot=(0, 0, 0), ring=True); b2.scale = (1, 0.72, 1); P.append(b2)
    P += [box('fig_pouch', (0.13, -0.17, 0.76), (0.25, -0.05, 0.95), belt, 0.02), box('fig_pouch2', (-0.25, -0.12, 0.78), (-0.15, 0.02, 0.95), belt, 0.02),
          tube('fig_hammer', [(0.2, -0.18, 0.72), (0.2, -0.18, 1.0)], 0.012, M['oak_z'], smooth=False), box('fig_hammerh', (0.16, -0.2, 0.99), (0.26, -0.16, 1.03), M['steel_d'], 0.006),
          box('fig_buckle', (-0.03, 0.128, 0.92), (0.03, 0.146, 0.965), M['brass'], 0.004),
          box('fig_pocket', (0.05, 0.118, 1.2), (0.14, 0.135, 1.31), shirt, 0.008),
          lathe('fig_collar', [(0.062, 1.47), (0.1, 1.45), (0.105, 1.475), (0.066, 1.51)], (0, 0, 0), shirt, 20, pivot=(0, 0, 0), ring=True),
          cyl('fig_neck', (0, 0, 1.45), 0.05, 0.1, skin, bev=0)]
    hd = blob('fig_head', (0, 0.005, 1.635), 0.116, skin, seed=1, sub=3, rough=0.0, squash=(0.94, 1.0, 1.06)); P.append(hd)
    for sx in (-0.042, 0.042):
        P.append(blob('fig_eye', (sx, 0.107, 1.65), 0.012, M['black'], seed=1, sub=2, rough=0.0))
        P.append(blob('fig_ear', (sx * 2.65, 0.0, 1.635), 0.026, skin, seed=1, sub=2, rough=0.0, squash=(0.5, 1, 1.2)))
    P.append(blob('fig_nose', (0, 0.118, 1.622), 0.017, skin, seed=1, sub=2, rough=0.0))
    P.append(blob('fig_hair', (0, -0.02, 1.62), 0.117, hair, seed=1, sub=3, rough=0.0, squash=(0.97, 0.95, 0.9)))
    P.append(lathe('fig_cap', [(0.124, 1.665), (0.122, 1.71), (0.095, 1.757), (0.04, 1.778), (0, 1.78)], (0, 0.005, 0), M['green'], 24, pivot=(0, 0, 0)))
    P.append(box('fig_brim', (-0.09, 0.07, 1.667), (0.09, 0.215, 1.683), M['green'], 0.008))
    # left arm: sleeve to the elbow, bare forearm, holding a rag
    P += [tube('fig_arm_l', [(-0.21, 0, 1.39), (-0.26, 0.0, 1.25), (-0.275, 0.02, 1.14)], 0.056, shirt),
          tube('fig_fore_l', [(-0.275, 0.02, 1.15), (-0.27, 0.08, 1.0), (-0.25, 0.13, 0.9)], 0.044, skin),
          blob('fig_hand_l', (-0.25, 0.14, 0.86), 0.05, skin, seed=2, sub=2, rough=0.0)]
    arm = empty('fig_arm_piv', (0.21, 0, 1.39)); R['fig_arm'] = arm
    ap = [tube('fig_arm_r', [(0.21, 0, 1.39), (0.26, 0.08, 1.48), (0.27, 0.17, 1.56)], 0.056, shirt),
          tube('fig_fore_r', [(0.27, 0.17, 1.55), (0.26, 0.27, 1.7), (0.24, 0.35, 1.82)], 0.044, skin),
          blob('fig_hand_r', (0.24, 0.37, 1.86), 0.05, skin, seed=3, sub=2, rough=0.0),
          tube('fig_spanner', [(0.24, 0.38, 1.8), (0.24, 0.41, 2.06)], 0.012, M['steel'], smooth=False),
          box('fig_spannerh', (0.215, 0.39, 2.05), (0.265, 0.43, 2.1), M['steel'], 0.006)]
    parent(ap, arm)
    e = empty('figure', (0, 0, 0))
    for p in P + [arm]:
        if p.parent is None:
            p.parent = e
    R['figure'] = e
    e.rotation_euler = (0, 0, math.radians(-38))
    e.location = (-1.42, -2.72, 0.05)
    # kit that arrives first: open toolbox on the drive and a stepladder under the low corner of the door
    kit = empty('kit', (0, 0, 0)); R['kit'] = kit
    red = pbr('tb_red', '#A6402E', 0.45, coat=0.3); yel = pbr('ladder_y', '#D9A63A', 0.5)
    tb = [box('tb_body', (-0.95, -3.75, 0.05), (-0.45, -3.5, 0.27), red, 0.015), box('tb_tray', (-0.94, -3.74, 0.27), (-0.46, -3.51, 0.3), M['steel_d'], 0.008),
          box('tb_lid', (-0.95, -3.5, 0.05), (-0.45, -3.47, 0.3), red, 0.012),
          tube('tb_handle', [(-0.85, -3.62, 0.3), (-0.85, -3.62, 0.39), (-0.55, -3.62, 0.39), (-0.55, -3.62, 0.3)], 0.012, M['black'], smooth=False),
          tube('tb_wrench', [(-0.35, -3.7, 0.06), (-0.1, -3.55, 0.06)], 0.014, M['steel'], smooth=False),
          tube('tb_driver', [(-1.1, -3.4, 0.06), (-1.3, -3.52, 0.06)], 0.012, M['ochre'], smooth=False)]
    lx, ly = -2.15, -2.75
    for sx in (-0.24, 0.24):
        tb.append(tube('sl_front', [(lx + sx * 1.15, ly - 0.42, 0.05), (lx + sx * 0.8, ly, 1.3)], 0.02, yel, smooth=False))
        tb.append(tube('sl_back', [(lx + sx * 1.15, ly + 0.42, 0.05), (lx + sx * 0.8, ly, 1.3)], 0.016, M['galv'], smooth=False))
        tb.append(tube('sl_brace', [(lx + sx * 1.02, ly - 0.2, 0.62), (lx + sx * 1.02, ly + 0.2, 0.62)], 0.008, M['galv'], smooth=False))
    for k in range(3):
        f = (k + 1) / 4.0
        w = 0.24 * (1.15 - 0.35 * f)
        tb.append(box('sl_step', (lx - w, ly - 0.42 * (1 - f) - 0.06, 0.05 + 1.25 * f - 0.012), (lx + w, ly - 0.42 * (1 - f) + 0.06, 0.05 + 1.25 * f + 0.012), M['galv'], 0.006))
    tb.append(box('sl_top', (lx - 0.21, ly - 0.09, 1.3), (lx + 0.21, ly + 0.09, 1.34), yel, 0.01))
    for p in tb:
        p.parent = kit


def _regroup(objs, name, pivot, par):
    """Put objects that are children of `par` (identity parent inverse) under a new empty at `pivot` (par-local)."""
    e = D.objects.new(name, None); link(e)
    e.parent = par; e.location = pivot
    for o in objs:
        o.parent = e
        o.matrix_parent_inverse = Matrix.Translation(Vector(pivot)).inverted()
    return e


def rig(M):
    """Wheels that turn (with visible hub holes), a head that can look up, legs that can stride."""
    R['wheels'] = []
    dark = pbr('hubhole', '#1E1F20', 0.6)
    for veh, tyre, hub, rad, yoff in (('car', 'car_tyre', 'car_hub', 0.345, 0.104), ('van', 'van_tyre', 'van_rim', 0.37, 0.079)):
        par = R[veh]
        for i in range(4):
            t_ = D.objects[f'{tyre}{i}']; h_ = D.objects[f'{hub}{i}']
            bb = [Vector(c) for c in t_.bound_box]
            c = sum(bb, Vector()) / 8.0
            sgn = 1 if c.y > 0 else -1
            holes = []
            for k in range(5):
                a = k * 2 * math.pi / 5
                o = cyl(f'{veh}_hole{i}{k}', (c.x + 0.115 * math.cos(a), c.y + sgn * yoff - (0.006 if sgn < 0 else 0), c.z + 0.115 * math.sin(a)), 0.03, 0.006, dark, axis='y', pivot=(0, 0, 0), bev=0, segs=10)
                o.parent = par
                holes.append(o)
            e = _regroup([t_, h_] + holes, f'{veh}_wheel{i}', tuple(c), par)
            e['rad'] = rad
            R['wheels'].append((veh, e, rad))
    fig = R['figure']
    head = [o for o in fig.children if o.name.split('.')[0] in ('fig_head', 'fig_eye', 'fig_ear', 'fig_nose', 'fig_hair', 'fig_cap', 'fig_brim')]
    R['fig_head'] = _regroup(head, 'fig_headpiv', (0, 0, 1.5), fig)
    R['fig_legs'] = []
    for side, suf in ((-1, ''), (1, '.001')):
        legs = [D.objects[n + suf] for n in ('fig_boot', 'fig_sole', 'fig_leg', 'fig_knee')]
        R['fig_legs'].append(_regroup(legs, 'fig_legpiv' + suf, (side * 0.095, 0, 0.92), fig))
    # blank number plates and wipers: small things that stop the car and van reading as toys
    for veh, xs, z, w in (('car', (2.17, -2.17), 0.45, 0.2), ('van', (2.585, -2.605), 0.44, 0.22)):
        for x in xs:
            o = box(f'{veh}_plate', (x - 0.006, -w, z - 0.06), (x + 0.006, w, z + 0.06), M['paper'], 0.004); o.parent = R[veh]
    for veh, pts in (('car', [((0.98, -0.25, 0.975), (0.72, -0.5, 1.12)), ((0.98, 0.3, 0.975), (0.72, 0.05, 1.12))]),
                     ('van', [((1.5, -0.3, 1.2), (1.22, -0.62, 1.5)), ((1.5, 0.35, 1.2), (1.22, 0.03, 1.5))])):
        for a, b in pts:
            o = tube(f'{veh}_wiper', [a, b], 0.008, M['black'], res=4, smooth=False); o.parent = R[veh]


def extras_stills(M):
    """Things that exist only for certain stills (never in the story): the mess for the cleaning pair, the blank card."""
    z = F0 + 0.935
    mess = []
    for i in range(7):
        mess.append(cyl(f'ms_plate{i}', (3.0 + 0.004 * i, 1.55 + 0.006 * i, z + i * 0.016), 0.11 - 0.004 * (i % 3), 0.012, M['ceramic'], bev=0.004))
    mess.append(lathe('ms_pan', [(0, 0), (0.14, 0), (0.16, 0.05), (0.15, 0.05), (0.135, 0.012), (0, 0.012)], (3.55, 1.95, z), M['steel_d'], 24))
    mess.append(tube('ms_panh', [(3.7, 1.95, z + 0.04), (3.95, 2.05, z + 0.05)], 0.012, M['black'], smooth=False))
    for i, (x, y) in enumerate(((3.35, 1.38), (3.5, 1.5), (4.3, 2.0), (2.9, 1.95))):
        mess.append(lathe(f'ms_mug{i}', [(0, 0), (0.035, 0), (0.04, 0.085), (0.035, 0.085), (0.03, 0.01), (0, 0.01)], (x, y, z), (M['ceramic'], M['sagecloth'], M['rust'], M['ceramic'])[i], 14))
    # kitchen bin, overflowing
    mess.append(lathe('ms_bin', [(0, 0), (0.17, 0), (0.19, 0.55), (0.2, 0.55), (0.2, 0.58), (0.18, 0.58), (0.16, 0.02), (0, 0.02)], (2.5, 0.95, F0), M['steel'], 28))
    for k, (dx, dy, dz, c) in enumerate(((0, 0, 0.6, 'paper'), (0.08, 0.05, 0.66, 'linen'), (-0.07, 0.02, 0.68, 'paper'), (0.02, -0.07, 0.72, 'ochre'), (0.3, -0.15, 0.05, 'paper'), (-0.28, -0.2, 0.05, 'paper'))):
        mess.append(blob(f'ms_trash{k}', (2.5 + dx, 0.95 + dy, F0 + dz), 0.075, M[c], seed=20 + k, sub=2, rough=0.35))
    # open pizza box on the floor with what is left of the pizza
    cb = pbr('cardboard', '#B08A5A', 0.85, noise=0.1, nscale=40)
    mess.append(box('ms_pbox', (3.85, 0.55, F0), (4.35, 1.05, F0 + 0.04), cb, 0.004))
    lid = box('ms_plid', (3.85, 1.05, F0), (4.35, 1.09, F0 + 0.5), cb, 0.004, pivot=(4.1, 1.05, F0)); lid.rotation_euler = (-0.35, 0, 0); mess.append(lid)
    mess.append(cyl('ms_pizza2', (4.1, 0.8, F0 + 0.04), 0.2, 0.012, pbr('pizza', '#D9A441', 0.7, noise=0.25, nscale=60), bev=0.004))
    for k, (dx, dy) in enumerate(((0.07, 0.05), (-0.08, 0.02), (0.0, -0.09))):
        mess.append(cyl(f'ms_pep{k}', (4.1 + dx, 0.8 + dy, F0 + 0.052), 0.035, 0.004, pbr('pep', '#A9402E', 0.6), bev=0))
    # muddy footprints across the boards
    mud = pbr('mud', '#6B4A2E', 0.6, alpha=0.85)
    for k in range(7):
        o = cyl(f'ms_foot{k}', (0, 0, 0), 0.055, 0.003, mud, bev=0, segs=14, pivot=(0, 0, 0))
        o.scale = (1, 2.1, 1); o.location = (2.95 + k * 0.27, 0.42 + 0.1 * (k % 2) + 0.03 * k, F0 + 0.001); o.rotation_euler = (0, 0, -1.25); mess.append(o)
    # toy blocks
    for k, (x, y, c) in enumerate(((3.25, 0.95, '#C9552E'), (3.42, 0.85, '#E2B23E'), (3.3, 0.78, '#3D5A66'), (3.6, 1.0, '#5E7A6A'))):
        o = box(f'ms_block{k}', (x - 0.05, y - 0.05, F0), (x + 0.05, y + 0.05, F0 + 0.1), pbr('blk' + c, c, 0.5), 0.008, pivot=(x, y, F0)); o.rotation_euler = (0, 0, 0.5 * k); mess.append(o)
    # tipped mug and its coffee on the island
    tm_ = lathe('ms_tipmug', [(0, 0), (0.035, 0), (0.04, 0.085), (0.035, 0.085), (0.03, 0.01), (0, 0.01)], (0, 0, 0), M['ceramic'], 14, pivot=(0, 0, 0))
    tm_.location = (3.75, 1.42, z + 0.04); tm_.rotation_euler = (0, 1.57, 0.4); mess.append(tm_)
    sp = lathe('ms_spill', [(0, 0.004), (0.13, 0.003), (0.16, 0.0)], (0, 0, 0), pbr('spill', '#5A3A20', 0.06, alpha=0.85, coat=1.0), 24, pivot=(0, 0, 0))
    sp.scale = (1.5, 0.8, 1); sp.location = (3.95, 1.38, z + 0.001); mess.append(sp)
    R['mess'] = mess
    card = [box('pc_card', (3.55, 1.3, z), (3.87, 1.52, z + 0.004), pbr('card', '#FBF8F1', 0.7), 0.001),
            tube('pc_pen', [(3.95, 1.32, z + 0.008), (4.08, 1.47, z + 0.008)], 0.007, M['brass'], smooth=False),
            lathe('pc_mug', [(0, 0), (0.038, 0), (0.043, 0.09), (0.038, 0.09), (0.033, 0.01), (0, 0.01)], (3.38, 1.52, z), M['sagecloth'], 16)]
    card[0].rotation_euler = (0, 0, 0.0)
    R['card'] = card


def build(M):
    van(M)
    figure(M)
    utility(M)
    kitchen(M)
    living(M)
    bedroom(M)
    car(M)
    rig(M)
    extras_stills(M)
