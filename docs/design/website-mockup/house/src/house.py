"""Shell and grounds of the miniature: plinth, lawn, garage, cut-away main house, roofs, siding,
fence + gate, AC unit, trees. Everything that moves is registered in R (name -> object)."""
import bpy, bmesh, math, random
from mathutils import Vector, Matrix
from lib import *
import lib

R = {}            # animatable handles
rnd = random.Random(7)

# ---- key dimensions
T = 0.15                       # wall thickness
GX0, GX1, GY0, GY1, GH = -5.0, 0.0, -2.0, 4.2, 2.6          # garage
G_RY, G_RZ = 1.1, 3.85         # garage ridge (runs along x)
MX0, MX1, MY0, MY1 = 0.0, 8.6, 0.0, 4.2                      # main house, cut at y=0
F0, C0, F1, EZ = 0.15, 2.85, 3.15, 4.3                       # ground floor, ceiling, upper floor, eave
RX, RZ = 4.3, 7.3              # main ridge (runs along y)
SLOPE = (RZ - EZ) / RX         # rise per metre
PX0, PX1, PY0, PY1 = -6.1, 10.7, -10.1, 5.4                  # plinth / lot (street along the front)
LOT_Y = -7.3                   # front edge of the lawn; kerb and street beyond


SPRINKLERS = ((3.9, -3.3), (8.7, -4.3), (-5.2, -4.6))       # pop-up heads on the lawn


def roof_z(x):
    return EZ + (RX - abs(x - RX)) * SLOPE


class Acc:
    """Accumulate many hexahedra into one mesh (siding, shingles, pickets, slats)."""
    def __init__(s):
        s.v, s.f = [], []

    def hexa(s, p):
        n = len(s.v)
        s.v += [tuple(q) for q in p]
        s.f += [(n, n + 3, n + 2, n + 1), (n + 4, n + 5, n + 6, n + 7), (n, n + 1, n + 5, n + 4),
                (n + 1, n + 2, n + 6, n + 5), (n + 2, n + 3, n + 7, n + 6), (n + 3, n, n + 4, n + 7)]

    def box(s, a, b):
        x0, y0, z0 = a; x1, y1, z1 = b
        s.hexa([(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0), (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)])

    def build(s, name, mat, bev=0.0, smooth=False):
        o = mesh_obj(name, s.v, s.f, mat, bev, smooth=smooth or bool(bev))
        bm = bmesh.new(); bm.from_mesh(o.data); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(o.data); bm.free()
        return o


def materials():
    M = {}
    M['plaster'] = pbr('plaster', '#F1ECE2', 0.9, noise=0.04, nscale=8, bump=0.08, bscale=350)
    M['cut'] = pbr('cut', '#FBF8F2', 0.85)
    M['siding'] = pbr('siding', '#75867B', 0.6, noise=0.07, nscale=3, bump=0.06, bscale=500)
    M['trim'] = pbr('trim', '#F6F2EA', 0.5, bump=0.03)
    M['oak_floor'] = wood('oak_floor', '#B98A55', '#D9B27C', 'x', 1.0, 0.38, plank=(1.4, 0.13), coat=0.15)
    M['oak_floor2'] = wood('oak_floor2', '#C79E6B', '#E2C292', 'x', 1.0, 0.42, plank=(1.2, 0.11), coat=0.1)
    for ax in 'xyz':
        M['oak_' + ax] = wood('oak_' + ax, '#B58650', '#D6AD76', ax, 1.6, 0.42, coat=0.1)
        M['walnut_' + ax] = wood('walnut_' + ax, '#5A3B26', '#80583A', ax, 1.6, 0.4, coat=0.15)
    M['concrete'] = pbr('concrete', '#BDB8AE', 0.85, noise=0.10, nscale=14, bump=0.25, bscale=120)
    M['concrete_d'] = pbr('concrete_d', '#A9A49B', 0.9, noise=0.12, nscale=10, bump=0.3, bscale=90)
    M['steel'] = pbr('steel', '#C9CBCC', 0.28, metal=1.0, noise=0.03, nscale=40)
    M['steel_d'] = pbr('steel_d', '#6E7275', 0.4, metal=1.0)
    M['galv'] = pbr('galv', '#B9BDBD', 0.45, metal=0.9, noise=0.12, nscale=25)
    M['brass'] = pbr('brass', '#C8A24E', 0.25, metal=1.0, noise=0.04, nscale=30)
    M['copper'] = pbr('copper', '#C27A4E', 0.3, metal=1.0, noise=0.08, nscale=20)
    M['enamel'] = pbr('enamel', '#F3F1EC', 0.22, coat=0.6)
    M['green'] = pbr('green', '#245849', 0.42, coat=0.2, noise=0.03)
    M['shutter'] = pbr('shutter', '#F4F0E6', 0.5)
    M['green_d'] = pbr('green_d', '#1C4438', 0.5)
    M['black'] = pbr('black', '#1B1B1C', 0.55)
    M['rubber'] = pbr('rubber', '#1F1F20', 0.8, bump=0.1, bscale=80)
    M['white'] = pbr('white', '#F4F1EA', 0.55)
    M['linen'] = pbr('linen', '#E6DDCB', 0.9, sheen=0.6, noise=0.05, nscale=50, bump=0.25, bscale=700)
    M['oat'] = pbr('oat', '#CFC2AB', 0.92, sheen=0.6, noise=0.06, nscale=40, bump=0.3, bscale=600)
    M['ochre'] = pbr('ochre', '#C58E3C', 0.9, sheen=0.5, bump=0.3, bscale=600)
    M['rust'] = pbr('rust', '#A9573A', 0.9, sheen=0.5, bump=0.3, bscale=600)
    M['sagecloth'] = pbr('sagecloth', '#5E7A6A', 0.9, sheen=0.5, bump=0.3, bscale=600)
    M['leather'] = pbr('leather', '#9A5F38', 0.5, noise=0.08, nscale=25, bump=0.15, bscale=250)
    M['rug'] = pbr('rug', '#DDD2BD', 0.95, sheen=0.8, noise=0.10, nscale=6, bump=0.5, bscale=450)
    M['rug2'] = pbr('rug2', '#B9C2B4', 0.95, sheen=0.8, noise=0.10, nscale=6, bump=0.5, bscale=450)
    M['sheer'] = pbr('sheer', '#FBF8F1', 0.9, sheen=0.4, alpha=0.82)
    M['glass'] = glass()
    M['glass_d'] = pbr('glass_d', '#10181A', 0.05, coat=1.0, spec=1.0)
    M['tile'] = bricks('tile', '#F4F1E9', '#EDE9DF', '#CFC9BC', 0.15, 0.075, 0.004, 0.25, rot=(math.pi / 2, 0, 0), bump=0.3)
    M['floortile'] = bricks('floortile', '#C9C6BE', '#BEBBB2', '#8F8C85', 0.3, 0.3, 0.006, 0.45, bump=0.3)
    M['brick'] = bricks('brick', '#A4553B', '#8C4630', '#CFC6B8', 0.21, 0.07, 0.012, 0.85, rot=(math.pi / 2, 0, 0), bump=0.8)
    M['brick_x'] = bricks('brick_x', '#A4553B', '#8C4630', '#CFC6B8', 0.21, 0.07, 0.012, 0.85, rot=(math.pi / 2, 0, math.pi / 2), bump=0.8)
    M['stone'] = pbr('stone', '#B9B2A4', 0.8, noise=0.15, nscale=9, bump=0.4, bscale=60)
    M['soil'] = pbr('soil', '#4A3B2C', 0.95, noise=0.2, nscale=30, bump=0.5, bscale=120)
    M['ceramic'] = pbr('ceramic', '#EFE9DD', 0.3, coat=0.3)
    M['terracotta'] = pbr('terracotta', '#B86B48', 0.8, noise=0.08, nscale=20)
    M['bark'] = pbr('bark', '#5B4634', 0.9, noise=0.3, nscale=18, bump=0.8, bscale=40)
    M['water'] = pbr('water', '#4F7078', 0.01, alpha=0.62, coat=1.0, spec=1.0)
    M['paper'] = pbr('paper', '#EFE8D8', 0.8)
    # shingles: per-tab random tone
    m, nt, out = new_mat('shingle')
    geo = lib._n(nt, 'ShaderNodeNewGeometry')
    ramp = lib._n(nt, 'ShaderNodeMix', {'Factor': geo.outputs['Random Per Island'], 'A': srgb('#4A443F'), 'B': srgb('#6B635B')}, data_type='RGBA')
    nz = lib._n(nt, 'ShaderNodeTexNoise', {'Vector': lib._coords(nt), 'Scale': 160.0, 'Detail': 2.0})
    mx = lib._n(nt, 'ShaderNodeMix', {'Factor': 0.35, 'A': ramp.outputs['Result'], 'B': nz.outputs['Color']}, data_type='RGBA', blend_type='SOFT_LIGHT')
    b = lib._n(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': mx.outputs['Result'], 'Roughness': 0.88})
    nt.links.new(lib._bump(nt, nz.outputs['Fac'], 0.5, 0.004), b.inputs['Normal'])
    nt.links.new(b.outputs[0], out.inputs['Surface'])
    M['shingle'] = m
    # foliage + grass
    for nm, c1, c2 in (('leaf', '#3F6A3A', '#6E9550'), ('leaf2', '#2F5A3C', '#547F4A'), ('hedge', '#335C3B', '#5B8548')):
        m, nt, out = new_mat(nm)
        nz = lib._n(nt, 'ShaderNodeTexNoise', {'Vector': lib._coords(nt), 'Scale': 22.0, 'Detail': 5.0, 'Roughness': 0.7})
        vor = lib._n(nt, 'ShaderNodeTexVoronoi', {'Vector': lib._coords(nt), 'Scale': 38.0})
        mx = lib._n(nt, 'ShaderNodeMix', {'Factor': nz.outputs['Fac'], 'A': srgb(c1), 'B': srgb(c2)}, data_type='RGBA')
        b = lib._n(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': mx.outputs['Result'], 'Roughness': 0.7, 'Sheen Weight': 0.5,
                                                   'Subsurface Weight': 0.0})
        nt.links.new(lib._bump(nt, vor.outputs['Distance'], 1.0, 0.05), b.inputs['Normal'])
        nt.links.new(b.outputs[0], out.inputs['Surface'])
        M[nm] = m
    M['leafdark'] = pbr('leafdark', '#22381F', 0.9)
    for nm, c1, c2 in (('leafcard', '#3E6B34', '#86A552'), ('leafcard2', '#2F5A32', '#5E8A45')):
        m, nt, out = new_mat(nm)
        geo = lib._n(nt, 'ShaderNodeNewGeometry')
        mx = lib._n(nt, 'ShaderNodeMix', {'Factor': geo.outputs['Random Per Island'], 'A': srgb(c1), 'B': srgb(c2)}, data_type='RGBA')
        b = lib._n(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': mx.outputs['Result'], 'Roughness': 0.55, 'Sheen Weight': 0.3})
        tl = lib._n(nt, 'ShaderNodeBsdfTranslucent', {'Color': mx.outputs['Result']})
        ms = lib._n(nt, 'ShaderNodeMixShader', {0: 0.3, 1: b.outputs[0], 2: tl.outputs[0]})
        nt.links.new(ms.outputs[0], out.inputs['Surface'])
        M[nm] = m
    m, nt, out = new_mat('grass')
    hi = lib._n(nt, 'ShaderNodeHairInfo')
    oi = lib._n(nt, 'ShaderNodeTexNoise', {'Vector': lib._coords(nt), 'Scale': 0.9, 'Detail': 3.0})
    mx = lib._n(nt, 'ShaderNodeMix', {'Factor': hi.outputs['Random'], 'A': srgb('#4E7A3A'), 'B': srgb('#8DAA55')}, data_type='RGBA')
    mx2 = lib._n(nt, 'ShaderNodeMix', {'Factor': oi.outputs['Fac'], 'A': mx.outputs['Result'], 'B': srgb('#6C9447')}, data_type='RGBA')
    dk = lib._n(nt, 'ShaderNodeMix', {'Factor': hi.outputs['Intercept'], 'A': srgb('#2E4A26'), 'B': mx2.outputs['Result']}, data_type='RGBA')
    tv = lib._n(nt, 'ShaderNodeValue'); tv.outputs[0].default_value = 0.0; m['tired'] = tv.name
    pat = lib._n(nt, 'ShaderNodeTexNoise', {'Vector': lib._coords(nt), 'Scale': 0.55, 'Detail': 4.0, 'Roughness': 0.65})
    pm = lib._n(nt, 'ShaderNodeMapRange', {'Value': pat.outputs['Fac'], 'From Min': 0.22, 'From Max': 0.5})
    tm = lib._n(nt, 'ShaderNodeMath', {0: pm.outputs[0], 1: tv.outputs[0]}, operation='MULTIPLY')
    straw = lib._n(nt, 'ShaderNodeMix', {'Factor': hi.outputs['Random'], 'A': srgb('#9C9252'), 'B': srgb('#C2B06E')}, data_type='RGBA')
    # watered radius: grass within green_r of a sprinkler head is green again. Default -5 leaves the factor at exactly 1 (no effect).
    gr = lib._n(nt, 'ShaderNodeValue'); gr.outputs[0].default_value = -5.0; m['green_r'] = gr.name
    tcg = lib._n(nt, 'ShaderNodeTexCoord')
    dmin = None
    for (sx_, sy_) in SPRINKLERS:
        dd = lib._n(nt, 'ShaderNodeVectorMath', {0: tcg.outputs['Object'], 1: (sx_, sy_, 0.0)}, operation='DISTANCE')
        if dmin is None:
            dmin = dd.outputs['Value']
        else:
            dmin = lib._n(nt, 'ShaderNodeMath', {0: dmin, 1: dd.outputs['Value']}, operation='MINIMUM').outputs[0]
    lo_ = lib._n(nt, 'ShaderNodeMath', {0: gr.outputs[0], 1: 0.8}, operation='SUBTRACT')
    gf = lib._n(nt, 'ShaderNodeMapRange', {'Value': dmin, 'From Min': lo_.outputs[0], 'From Max': gr.outputs[0]})
    tm = lib._n(nt, 'ShaderNodeMath', {0: tm.outputs[0], 1: gf.outputs[0]}, operation='MULTIPLY')
    fin = lib._n(nt, 'ShaderNodeMix', {'Factor': tm.outputs[0], 'A': dk.outputs['Result'], 'B': straw.outputs['Result']}, data_type='RGBA')
    sx_ = lib._n(nt, 'ShaderNodeSeparateXYZ', {0: tcg.outputs['Object']})
    sw = lib._n(nt, 'ShaderNodeMath', {0: sx_.outputs['X'], 1: 3.6}, operation='MULTIPLY')
    sn = lib._n(nt, 'ShaderNodeMath', {0: sw.outputs[0]}, operation='SINE')
    st_ = lib._n(nt, 'ShaderNodeMapRange', {'Value': sn.outputs[0], 'From Min': -0.25, 'From Max': 0.25, 'To Min': 0.88, 'To Max': 1.12})
    hl = lib._n(nt, 'ShaderNodeMath', {0: 1.0, 1: tm.outputs[0]}, operation='SUBTRACT')
    amp = lib._n(nt, 'ShaderNodeMix', {'Factor': hl.outputs[0], 'A': 1.0, 'B': st_.outputs[0]}, data_type='FLOAT')
    fin2 = lib._n(nt, 'ShaderNodeVectorMath', {0: fin.outputs['Result'], 'Scale': amp.outputs['Result']}, operation='SCALE')
    b = lib._n(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': fin2.outputs['Vector'], 'Roughness': 0.6, 'Sheen Weight': 0.3})
    nt.links.new(b.outputs[0], out.inputs['Surface'])
    M['grass'] = m
    return M


# ------------------------------------------------------------------ pieces
def wall(name, a, b, mat, holes=(), bev=0.006):
    o = box(name, a, b, mat, 0)
    for i, (ha, hb) in enumerate(holes):
        c = box(f'{name}.cut{i}', ha, hb, None, 0)
        c.hide_render = True; c.hide_viewport = True; c.display_type = 'WIRE'
        md = o.modifiers.new(f'cut{i}', 'BOOLEAN'); md.object = c; md.operation = 'DIFFERENCE'; md.solver = 'EXACT'
    lib._finish(o, None, bev)
    return o


def siding(name, axis, pos, sign, u0, u1, z0, z1, mat, holes=(), course=0.125):
    """Lap siding on a wall plane. axis 'x': plane x=pos facing sign, u runs along y. axis 'y': plane y=pos, u along x."""
    acc = Acc()
    z = z0
    while z < z1 - 1e-4:
        zt = min(z + course, z1)
        spans = [(u0, u1)]
        for (h0, h1, hz0, hz1) in holes:
            if hz0 < zt - 0.01 and hz1 > z + 0.01:
                ns = []
                for a, b in spans:
                    if h1 <= a or h0 >= b:
                        ns.append((a, b))
                    else:
                        if h0 > a: ns.append((a, h0))
                        if h1 < b: ns.append((h1, b))
                spans = ns
        for a, b in spans:
            t0, t1 = 0.030 * sign, 0.010 * sign
            if axis == 'x':
                acc.hexa([(pos, a, z), (pos + t0, a, z), (pos + t0, b, z), (pos, b, z),
                          (pos, a, zt + 0.01), (pos + t1, a, zt + 0.01), (pos + t1, b, zt + 0.01), (pos, b, zt + 0.01)])
            else:
                acc.hexa([(a, pos, z), (b, pos, z), (b, pos + t0, z), (a, pos + t0, z),
                          (a, pos, zt + 0.01), (b, pos, zt + 0.01), (b, pos + t1, zt + 0.01), (a, pos + t1, zt + 0.01)])
        z += course
    return acc.build(name, mat, 0.003)


# Fixed seeds. They used to come from hash(name), which Python randomises per process, so every restart of a render
# laid the tabs differently. These four are the values of the process that rendered the first story frames (read from
# its memory on Dec 22), so those frames and every later one share one roof.
SHINGLE_SEED = {'g_sh_f': 171, 'g_sh_b': 843, 'm_sh_l': 479, 'm_sh_r': 917}


def shingles(name, e, r, l0, l1, axis, mat, exp=0.15, tab=0.32):
    """Shingle courses on a slope from eave point e=(u,z) to ridge r=(u,z) in the cross-section plane,
    extruded along `axis` ('x' or 'y') from l0 to l1."""
    acc = Acc()
    eu, ez = e; ru, rz = r
    L = math.hypot(ru - eu, rz - ez)
    du, dz = (ru - eu) / L, (rz - ez) / L
    nu, nz = -dz, du
    if nz < 0: nu, nz = -nu, -nz
    n = int(L / exp)
    rr = random.Random(SHINGLE_SEED[name])
    for i in range(n + 1):
        s0 = i * exp
        s1 = min(s0 + exp * 1.55, L)
        off = (i % 2) * tab * 0.5 + rr.uniform(-0.03, 0.03)
        t = l0 - off
        while t < l1:
            a, b = max(t + 0.004, l0), min(t + tab - 0.004, l1)
            t += tab
            if b - a < 0.02: continue
            lift = rr.uniform(0.0, 0.006)

            def P(s, h, l):
                u = eu + du * s + nu * h; z = ez + dz * s + nz * h
                return (l, u, z) if axis == 'x' else (u, l, z)
            acc.hexa([P(s0, 0.018 + lift, a), P(s0, 0.018 + lift, b), P(s1, 0.002, b), P(s1, 0.002, a),
                      P(s0, 0.034 + lift, a), P(s0, 0.034 + lift, b), P(s1, 0.014, b), P(s1, 0.014, a)])
    return acc.build(name, mat)


def window(name, axis, pos, u0, u1, z0, z1, M, depth=T, sign=1, grid=(2, 2), sill=True):
    """Window in a wall plane; frame + muntins + glass. sign = outward direction of the exterior face."""
    w = 0.06
    mid = pos
    def B(nm, ua, ub, za, zb, da, db, mat, bev=0.004):
        if axis == 'y':
            return box(nm, (ua, mid + da, za), (ub, mid + db, zb), mat, bev)
        return box(nm, (mid + da, ua, za), (mid + db, ua + (ub - ua), zb), mat, bev)
    d0, d1 = -depth / 2 - 0.025, depth / 2 + 0.025
    B(name + '.t', u0 - w, u1 + w, z1 - 0.02, z1 + w, d0, d1, M['trim'])
    B(name + '.b', u0 - w, u1 + w, z0 - w, z0 + 0.02, d0, d1, M['trim'])
    B(name + '.l', u0 - w, u0 + 0.02, z0, z1, d0, d1, M['trim'])
    B(name + '.r', u1 - 0.02, u1 + w, z0, z1, d0, d1, M['trim'])
    if sill:
        B(name + '.sill', u0 - w - 0.04, u1 + w + 0.04, z0 - w - 0.03, z0 - w + 0.01, d0 - 0.05, d1 + 0.05, M['trim'])
    gx, gz = grid
    for i in range(1, gx):
        u = u0 + (u1 - u0) * i / gx
        B(f'{name}.mv{i}', u - 0.014, u + 0.014, z0, z1, -0.02, 0.02, M['trim'], 0.003)
    for i in range(1, gz):
        z = z0 + (z1 - z0) * i / gz
        B(f'{name}.mh{i}', u0, u1, z - 0.014, z + 0.014, -0.02, 0.02, M['trim'], 0.003)
    B(name + '.g', u0, u1, z0, z1, -0.004, 0.004, M['glass'], 0)


def grounds(M):
    # plinth: oak slab with rounded corners
    rr, n = 0.5, 8
    poly = []
    for cx, cy, a0 in ((PX1 - rr, PY1 - rr, 0), (PX0 + rr, PY1 - rr, 90), (PX0 + rr, PY0 + rr, 180), (PX1 - rr, PY0 + rr, 270)):
        for i in range(n + 1):
            a = math.radians(a0 + 90 * i / n)
            poly.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
    prism('plinth', poly, -0.6, -0.02, wood('oak_plinth', '#A97C4A', '#D2A870', 'x', 0.35, 0.36, coat=0.3), 'z', 0.04)
    prism('plinth_top', [(x * 0.995 + 0.012, y * 0.995) for x, y in poly], -0.05, 0.0, M['soil'], 'z', 0.01)
    # driveway + apron + path
    box('driveway', (-4.25, LOT_Y - 0.02, 0.0), (-0.75, GY0, 0.05), M['concrete'], 0.012)
    # street: asphalt between rounded plinth edge and a concrete kerb; dropped kerb at the drive
    asphalt = pbr('asphalt', '#55565A', 0.85, noise=0.18, nscale=45, bump=0.5, bscale=160)
    rr_ = 0.5
    prism('street', [(PX0 + 0.06, PY0 + rr_), (PX0 + rr_, PY0 + 0.06), (PX1 - rr_, PY0 + 0.06), (PX1 - 0.06, PY0 + rr_), (PX1 - 0.06, LOT_Y - 0.12), (PX0 + 0.06, LOT_Y - 0.12)], -0.03, 0.012, asphalt, 'z', 0.01)
    for (a, b) in ((PX0 + 0.06, -4.45), (-0.55, PX1 - 0.06)):
        box('kerb', (a, LOT_Y - 0.14, 0.0), (b, LOT_Y + 0.02, 0.1), M['concrete'], 0.02)
    box('kerb_drop', (-4.45, LOT_Y - 0.14, 0.0), (-0.55, LOT_Y + 0.02, 0.035), M['concrete'], 0.012)
    for y in (-3.9, -5.8):
        box('drive_joint', (-4.25, y - 0.012, 0.045), (-0.75, y + 0.012, 0.053), M['concrete_d'], 0)
    for i, (x, y, w, d, a) in enumerate([(6.1, -6.1, .7, .5, 4), (6.05, -5.3, .75, .5, -6), (6.2, -4.5, .7, .5, 5), (6.1, -3.7, .72, .52, -3),
                                         (6.25, -2.9, .7, .5, 6), (6.15, -2.1, .74, .5, -4), (6.2, -1.3, .7, .5, 2), (6.2, -0.5, .8, .5, 0)]):
        o = box(f'step{i}', (x - w / 2, y - d / 2, 0.0), (x + w / 2, y + d / 2, 0.045), M['stone'], 0.02, pivot=(x, y, 0))
        o.rotation_euler = (0, 0, math.radians(a))
    # lawn: grid of faces avoiding house, driveway
    def blocked(x, y):
        if GX0 - 0.05 < x < GX1 and GY0 - 0.05 < y < GY1 + 0.05: return True
        if MX0 - 0.05 < x < MX1 + 0.05 and MY0 - 0.25 < y < MY1 + 0.05: return True
        if -4.3 < x < -0.7 and y < GY0: return True
        if 8.7 < x < 9.9 and 0.1 < y < 1.35: return True
        return False
    st = 0.25
    verts, faces, idx = [], [], {}
    nx, ny = int((PX1 - PX0 - 0.3) / st), int((PY1 - PY0 - 0.3) / st)
    def vid(i, j):
        if (i, j) not in idx:
            idx[(i, j)] = len(verts); verts.append((PX0 + 0.15 + i * st, PY0 + 0.15 + j * st, 0.0))
        return idx[(i, j)]
    for i in range(nx):
        for j in range(ny):
            x, y = PX0 + 0.15 + (i + .5) * st, PY0 + 0.15 + (j + .5) * st
            # round the corners of the lawn like the plinth
            cxn = min(max(x, PX0 + rr), PX1 - rr); cyn = min(max(y, PY0 + rr), PY1 - rr)
            if math.hypot(x - cxn, y - cyn) > rr - 0.2: continue
            if y < LOT_Y + 0.06: continue
            if not blocked(x, y):
                faces.append((vid(i, j), vid(i + 1, j), vid(i + 1, j + 1), vid(i, j + 1)))
    lawn = mesh_obj('lawn', verts, faces, M['soil'], 0, smooth=False)
    lawn.data.materials.append(M['grass'])
    ps = lawn.modifiers.new('grass', 'PARTICLE_SYSTEM').particle_system
    s = ps.settings
    s.type = 'HAIR'; s.count = 420000; s.hair_length = 0.075; s.hair_step = 2
    s.emit_from = 'FACE'; s.use_emit_random = True; s.distribution = 'RAND'
    s.material = 2; s.root_radius = 0.9; s.tip_radius = 0.15; s.radius_scale = 0.012
    s.brownian_factor = 0.02; s.normal_factor = 0.02; s.factor_random = 0.012
    s.length_random = 0.6
    s.use_hair_bspline = False; s.display_step = 2; s.render_step = 2
    s.child_type = 'NONE'
    ps2 = lawn.modifiers.new('tufts', 'PARTICLE_SYSTEM').particle_system
    s2 = ps2.settings
    s2.type = 'HAIR'; s2.count = 26000; s2.hair_length = 0.13; s2.hair_step = 3
    s2.emit_from = 'FACE'; s2.use_emit_random = True; s2.distribution = 'RAND'
    s2.material = 2; s2.root_radius = 0.9; s2.tip_radius = 0.1; s2.radius_scale = 0.012
    s2.brownian_factor = 0.06; s2.normal_factor = 0.02; s2.factor_random = 0.03; s2.length_random = 0.75
    s2.child_type = 'NONE'; ps2.seed = 7
    R['lawn'] = lawn


def garage(M):
    door = ((-4.0, GY0 - 0.01, -0.1), (-1.0, GY0 + T + 0.01, 2.15))
    wall('g_front', (GX0, GY0, 0), (GX1, GY0 + T, GH), M['plaster'], [door])
    box('g_left', (GX0, GY0 + T, 0), (GX0 + T, GY1, GH), M['plaster'])
    box('g_right', (GX1 - T, GY0 + T, 0), (GX1, MY0, GH), M['plaster'])
    box('g_back', (GX0, GY1 - T, 0), (GX1, GY1, GH), M['plaster'])
    box('g_floor', (GX0 + T, GY0 + T, 0), (GX1, GY1 - T, 0.06), M['concrete'], 0)
    box('g_ceil', (GX0 + T, GY0 + T, GH - 0.02), (GX1, GY1 - T, GH + 0.05), M['plaster'], 0)
    # gable walls (left & right above GH) -- triangle prisms
    tri = [(GY0, GH), (GY1, GH), (G_RY, G_RZ - 0.02)]
    prism('g_gable_l', tri, GX0, GX0 + T, M['siding'], 'x', 0.004)
    siding('g_sid_front', 'y', GY0, -1, GX0, GX1, 0.06, GH, M['siding'], [(-4.1, -0.9, 0, 2.25)])
    siding('g_sid_right', 'x', GX1, 1, GY0, MY0 - 0.0, 0.06, GH, M['siding'], [(-1.56, -0.44, 0.0, 2.2)])
    side_door(M)
    siding('g_sid_left', 'x', GX0, -1, GY0, GY1, 0.06, GH, M['siding'])
    # corner boards + door casing
    for (x, y) in ((GX0 - 0.035, GY0 - 0.035), (GX1 - 0.075, GY0 - 0.035)):
        box('g_corner', (x, y, 0.02), (x + 0.11, y + 0.11, GH), M['trim'], 0.006)
    frame_rect('g_casing', -4.0, 0.0, -1.0, 2.15, GY0 - 0.0, 0.11, 0.045, M['trim'])
    box('g_skirt', (GX0 - 0.02, GY0 - 0.02, 0), (GX1 + 0.02, GY0 + 0.0, 0.07), M['concrete_d'], 0.004)
    # roof: ridge along x. slab + shingles on both slopes
    ov = 0.38
    sl = (G_RZ - GH) / (G_RY - GY0)
    fe = (GY0 - ov, GH - ov * sl); be = (GY1 + ov, GH - ov * sl * (G_RY - GY0) / (GY1 - G_RY) )
    slb = (G_RZ - GH) / (GY1 - G_RY)
    be = (GY1 + ov, GH - ov * slb)
    th = 0.13
    poly = [fe, (G_RY, G_RZ), be, (be[0], be[1] + th), (G_RY, G_RZ + th + 0.02), (fe[0], fe[1] + th)]
    prism('g_roof', poly, GX0 - 0.3, GX1 - 0.0, M['trim'], 'x', 0.006)
    shingles('g_sh_f', (fe[0] - 0.03, fe[1] + th - 0.012), (G_RY, G_RZ + th + 0.01), GX0 - 0.33, GX1 - 0.02, 'x', M['shingle'])
    shingles('g_sh_b', (be[0] + 0.03, be[1] + th - 0.012), (G_RY, G_RZ + th + 0.01), GX0 - 0.33, GX1 - 0.02, 'x', M['shingle'])
    box('g_ridgecap', (GX0 - 0.34, G_RY - 0.09, G_RZ + th + 0.02), (GX1 - 0.02, G_RY + 0.09, G_RZ + th + 0.06), M['shingle'].copy() if False else pbr('ridgecap', '#4A443F', 0.9), 0.015)
    # gutter + downspout at the front eave
    gz = fe[1] + 0.02
    box('g_gutter', (GX0 - 0.3, fe[0] - 0.11, gz - 0.02), (GX1 - 0.02, fe[0] + 0.0, gz + 0.09), M['trim'], 0.02)
    tube('g_down', [(GX0 + 0.1, fe[0] - 0.05, gz), (GX0 + 0.1, GY0 - 0.08, gz - 0.25), (GX0 + 0.1, GY0 - 0.08, 0.25), (GX0 + 0.1, GY0 - 0.3, 0.1)], 0.035, M['trim'], smooth=False)
    # carriage lamps
    for i, x in enumerate((-4.45, -0.55)):
        box(f'g_lampback{i}', (x - 0.05, GY0 - 0.05, 1.72), (x + 0.05, GY0 - 0.02, 1.98), M['black'], 0.004)
        box(f'g_lampbody{i}', (x - 0.06, GY0 - 0.17, 1.74), (x + 0.06, GY0 - 0.05, 1.93), M['glass'], 0.002)
        cyl(f'g_lampcap{i}', (x, GY0 - 0.11, 1.93), 0.095, 0.05, M['black'], r2=0.02, segs=4)
        box(f'g_lampbase{i}', (x - 0.07, GY0 - 0.18, 1.72), (x + 0.07, GY0 - 0.04, 1.745), M['black'], 0.004)
        cyl(f'g_lampbulb{i}', (x, GY0 - 0.11, 1.76), 0.025, 0.1, emit('carriage', '#FFC98A', 0.0), bev=0.01)
    garage_door(M)
    garage_inside(M)


def side_door(M):
    """The everyday way in: an evergreen door on the garage's side wall, stoop, mat, lamp. (The true front is the cut-away side.)"""
    x = GX1
    box('sd_back', (x - 0.01, -1.56, 0.0), (x + 0.012, -0.44, 2.2), M['trim'], 0)
    box('sd_slab', (x + 0.012, -1.45, 0.14), (x + 0.05, -0.55, 2.08), M['green'], 0.006)
    for (z0, z1) in ((0.28, 0.9), (1.02, 1.5)):
        for (y0, y1) in ((-1.36, -1.04), (-0.96, -0.64)):
            box('sd_panel', (x + 0.05, y0, z0), (x + 0.058, y1, z1), M['green'], 0.012)
    for k in range(3):
        box('sd_lite', (x + 0.05, -1.34 + k * 0.245, 1.64), (x + 0.056, -1.34 + k * 0.245 + 0.2, 1.96), M['glass_d'], 0.004)
    cyl('sd_knob', (x + 0.05, -0.66, 1.02), 0.03, 0.05, M['brass'], axis='x', bev=0.012)
    box('sd_plate', (x + 0.05, -0.7, 0.93), (x + 0.056, -0.62, 1.12), M['brass'], 0.004)
    for (y0, y1, z0, z1) in ((-1.56, -1.45, 0.12, 2.2), (-0.55, -0.44, 0.12, 2.2), (-1.56, -0.44, 2.08, 2.2)):
        box('sd_casing', (x + 0.012, y0, z0), (x + 0.07, y1, z1), M['trim'], 0.006)
    box('sd_stoop', (x + 0.0, -1.75, 0.0), (x + 0.95, -0.25, 0.12), M['concrete'], 0.015)
    box('sd_mat', (x + 0.18, -1.38, 0.12), (x + 0.72, -0.62, 0.135), pbr('doormat', '#8A6A3F', 0.95, noise=0.25, nscale=120, bump=0.6, bscale=300), 0.005)
    box('sd_lampback', (x + 0.03, -0.3, 1.72), (x + 0.06, -0.2, 1.98), M['black'], 0.004)
    box('sd_lampbody', (x + 0.06, -0.31, 1.74), (x + 0.17, -0.19, 1.93), M['glass'], 0.002)
    cyl('sd_lampbulb', (x + 0.115, -0.25, 1.76), 0.025, 0.1, emit('carriage', '#FFC98A', 0.0), bev=0.01)
    box('sd_lampcap', (x + 0.05, -0.32, 1.93), (x + 0.18, -0.18, 1.96), M['black'], 0.004)
    for i, (sx, sy, a) in enumerate(((0.75, -2.35, 20), (0.25, -2.95, 35), (-0.3, -3.4, 50))):
        o = box(f'sd_step{i}', (sx - 0.33, sy - 0.24, 0.0), (sx + 0.33, sy + 0.24, 0.045), M['stone'], 0.02, pivot=(sx, sy, 0))
        o.rotation_euler = (0, 0, math.radians(a))
    # boots by the mat: somebody lives here
    for k, dy in enumerate((-0.18, -0.02)):
        lathe(f'sd_boot{k}', [(0, 0), (0.05, 0), (0.055, 0.04), (0.045, 0.2), (0.05, 0.26), (0, 0.26)], (x + 0.12, -1.62 + dy * 0.7, 0.12), pbr('wellie', '#3E5A47', 0.4), 14)


def hoop(M):
    """Driveway basketball hoop and a ball on the grass."""
    px, py = -4.75, -4.7
    cyl('hoop_base', (px, py, 0.0), 0.32, 0.12, M['black'], bev=0.03)
    tube('hoop_pole', [(px, py, 0.1), (px, py, 2.75), (px + 0.2, py, 3.1), (px + 0.52, py, 3.25)], 0.045, M['black'])
    box('hoop_board', (px + 0.52, py - 0.6, 2.85), (px + 0.56, py + 0.6, 3.65), M['trim'], 0.01)
    frame_rect('hoop_sq', py - 0.25, 3.0, py + 0.25, 3.38, px + 0.565, 0.025, 0.004, pbr('hoop_red', '#B8402E', 0.6), plane='yz')
    rim = pbr('hoop_rim', '#D2561E', 0.4)
    tube('hoop_rim', [(px + 0.82 + 0.225 * math.cos(a), py + 0.225 * math.sin(a), 3.0) for a in [i * math.pi / 10 for i in range(20)]], 0.011, rim, cyclic=True)
    box('hoop_brk', (px + 0.56, py - 0.05, 2.97), (px + 0.62, py + 0.05, 3.02), rim, 0.004)
    for i in range(10):
        a = i * math.pi / 5
        tube(f'hoop_net{i}', [(px + 0.82 + 0.225 * math.cos(a), py + 0.225 * math.sin(a), 3.0), (px + 0.82 + 0.15 * math.cos(a + 0.3), py + 0.15 * math.sin(a + 0.3), 2.78), (px + 0.82 + 0.12 * math.cos(a + 0.6), py + 0.12 * math.sin(a + 0.6), 2.6)], 0.004, M['trim'], res=4)
    blob('ball', (-5.25, -5.9, 0.19), 0.12, pbr('ball', '#C8642A', 0.6, bump=0.3, bscale=300), seed=3, sub=3, rough=0.0)


def window_box(M):
    """Flower box under the side window; the flowers droop when the home is neglected and fill out when it is right."""
    x = MX1 + 0.04
    box('wbox', (x, 1.95, 0.72), (x + 0.2, 3.25, 0.92), M['trim'], 0.01)
    box('wbox_soil', (x + 0.02, 1.97, 0.9), (x + 0.18, 3.23, 0.925), M['soil'], 0)
    rr = random.Random(31)
    cols = [pbr('fl_w', '#F6F2E6', 0.6), pbr('fl_y', '#E2B23E', 0.6), pbr('fl_p', '#D98A7A', 0.6), pbr('fl_v', '#8E86B5', 0.6)]
    cl = []
    for i in range(16):
        y = 2.0 + i * 0.08; cl.append((x + 0.1, y, 0.98, 0.1))
        R.setdefault('flowers', []).append(blob(f'wbox_fl{i}', (x + 0.1 + rr.uniform(-0.05, 0.07), y + rr.uniform(-0.02, 0.02), 1.02 + rr.uniform(0, 0.1)), rr.uniform(0.04, 0.06), cols[i % 4], seed=i, sub=2, rough=0.25, squash=(1, 1, 0.7)))
    foliage('wbox_leaves', cl, M['leafcard2'], 0.05, 1800, 14)


DOOR_W, DOOR_H, NPAN = 3.0, 2.15, 4


def garage_door(M):
    ph = DOOR_H / NPAN
    y = GY0 + T * 0.55
    root = empty('door_root', (-2.5, y, DOOR_H / 2))
    R['door_root'] = root
    R['door_panels'] = []
    for i in range(NPAN):
        piv = (-2.5, y, (i + 0.5) * ph)
        e = empty(f'door_p{i}', piv)
        parts = [box(f'door_slab{i}', (-4.0 + 0.012, y - 0.022, i * ph + 0.004), (-1.0 - 0.012, y + 0.022, (i + 1) * ph - 0.004), M['trim'], 0.006)]
        for k in range(4):
            x0 = -4.0 + 0.09 + k * 0.72
            if i == NPAN - 1:
                parts.append(box(f'door_lite{i}{k}', (x0, y - 0.028, i * ph + 0.09), (x0 + 0.60, y - 0.018, (i + 1) * ph - 0.09), M['glass_d'], 0.003))
                parts += frame_rect(f'door_litef{i}{k}', x0, i * ph + 0.09, x0 + 0.60, (i + 1) * ph - 0.09, y - 0.018, 0.03, 0.02, M['trim'], bev=0.004)
            else:
                parts += frame_rect(f'door_stile{i}{k}', x0 + 0.03, i * ph + 0.10, x0 + 0.57, (i + 1) * ph - 0.10, y - 0.018, 0.035, 0.016, M['trim'], bev=0.005)
        if i == 0:
            parts.append(box('door_handle', (-2.62, y - 0.06, 0.28), (-2.38, y - 0.02, 0.32), M['brass'], 0.008))
        parent(parts, e)
        parent([e], root)
        e.matrix_parent_inverse = Matrix.Identity(4)
        R['door_panels'].append(e)
    # tracks (inside)
    for x in (-4.03, -0.97):
        tube('door_track', [(x, y + 0.05, 0.0), (x, y + 0.05, 2.0), (x, y + 0.12, 2.25), (x, y + 0.4, 2.33), (x, y + 2.6, 2.33)], 0.022, M['galv'])


def door_pose(p, crook=0.0):
    """p: 0 closed .. 1 fully open. crook: in-plane tilt (radians) of the whole door (jammed)."""
    ph = DOOR_H / NPAN
    y0 = GY0 + T * 0.55
    Rr = 0.32
    zc = DOOR_H + 0.02          # height where arc starts
    for i, e in enumerate(R['door_panels']):
        s = (i + 0.5) * ph + p * (DOOR_H + 0.25)
        if s <= zc:
            pos = (0.0, s); ang = 0.0
        elif s <= zc + Rr * math.pi / 2:
            a = (s - zc) / Rr
            pos = (Rr * (1 - math.cos(a)), zc + Rr * math.sin(a)); ang = a
        else:
            pos = (Rr + (s - zc - Rr * math.pi / 2), zc + Rr); ang = math.pi / 2
        e.location = (0, pos[0], pos[1] - DOOR_H / 2)      # relative to door_root
        e.rotation_euler = (-ang, 0, 0)
    R['door_root'].rotation_euler = (0, crook, 0)
    R['door_root'].location = (-2.5, y0, DOOR_H / 2 - abs(crook) * 0.6)


def garage_inside(M):
    yb = GY1 - T
    # shelving on back wall
    for z in (0.5, 1.05, 1.6):
        box('gs_shelf', (-4.7, yb - 0.45, z), (-2.4, yb, z + 0.035), M['oak_x'], 0.006)
    for x in (-4.7, -3.55, -2.44):
        box('gs_post', (x, yb - 0.45, 0.06), (x + 0.04, yb - 0.41, 1.95), M['steel_d'], 0.004)
    cols = ['#C8B08A', '#B98A55', '#245849', '#A9573A', '#D8CDB8', '#7A8B8F']
    for z in (0.535, 1.085, 1.635):
        x = -4.6
        while x < -2.6:
            w = rnd.uniform(0.25, 0.5); h = rnd.uniform(0.18, 0.4)
            box('gs_bin', (x, yb - 0.4, z), (x + w, yb - 0.05, z + h), pbr('bin' + rnd.choice(cols), rnd.choice(cols), 0.7), 0.012)
            x += w + 0.06
    # workbench on right wall
    box('gb_top', (-0.75, 1.0, 0.86), (-T, 3.2, 0.92), M['oak_y'], 0.01)
    for y in (1.05, 3.1):
        box('gb_leg', (-0.72, y, 0.06), (-0.66, y + 0.06, 0.86), M['steel_d'], 0.004)
    box('gb_peg', (-T - 0.02, 1.1, 1.15), (-T, 3.1, 2.0), pbr('peg', '#C9B28B', 0.8), 0.004)
    for k in range(6):
        y = 1.3 + k * 0.3
        box('gb_tool', (-T - 0.05, y, 1.3 + (k % 3) * 0.12), (-T - 0.02, y + 0.06, 1.75 + (k % 2) * 0.1), M['steel'] if k % 2 else M['rust'], 0.006)
    box('gb_box', (-0.6, 1.3, 0.92), (-0.3, 1.8, 1.12), M['rust'], 0.015)
    # ceiling light
    cyl('g_light', (-2.5, 1.0, GH - 0.1), 0.16, 0.08, emit('g_light_e', '#FFE2B8', 0.0), bev=0.02)
    # bike silhouette-free: ladder on left wall
    for y in (2.2, 2.6):
        box('g_ladder', (GX0 + T + 0.02, y, 0.08), (GX0 + T + 0.06, y + 0.05, 2.2), M['oak_z'], 0.006)
    for z in [0.35 + i * 0.3 for i in range(6)]:
        box('g_rung', (GX0 + T + 0.025, 2.2, z), (GX0 + T + 0.055, 2.65, z + 0.03), M['oak_y'], 0.006)


def main_shell(M):
    # foundation / ground slab (visible section at the cut)
    box('m_slab', (MX0, MY0, 0.0), (MX1, MY1, F0 - 0.02), M['concrete'], 0.004)
    box('m_floor_util', (MX0 + T, MY0, F0 - 0.02), (1.75, MY1 - T, F0), M['floortile'], 0)
    box('m_floor_g', (1.75, MY0, F0 - 0.025), (MX1 - T, MY1 - T, F0), M['oak_floor'], 0)
    # walls
    box('m_left', (MX0, MY0, F0 - 0.02), (MX0 + T, MY1, EZ), M['plaster'], 0.004)
    win_r = ((MX1 - T - 0.01, 1.9, 1.05), (MX1 + 0.01, 3.3, 2.35))
    wall('m_right', (MX1 - T, MY0, F0 - 0.02), (MX1, MY1, EZ), M['plaster'], [win_r], 0.004)
    # back wall: pentagon with window holes
    bw = prism('m_back', [(MX0, 0.0), (MX1, 0.0), (MX1, EZ), (RX, RZ), (MX0, EZ)], MY1 - T, MY1, M['plaster'], 'y', 0)
    holes = [((2.9, MY1 - T - 0.01, 1.25), (3.9, MY1 + 0.01, 2.25)),
             ((1.85, MY1 - T - 0.01, 3.95), (2.75, MY1 + 0.01, 5.35)), ((5.85, MY1 - T - 0.01, 3.95), (6.75, MY1 + 0.01, 5.35))]
    for i, (a, b) in enumerate(holes):
        c = box(f'm_back.cut{i}', a, b, None, 0); c.hide_render = True; c.hide_viewport = True
        md = bw.modifiers.new(f'cut{i}', 'BOOLEAN'); md.object = c; md.operation = 'DIFFERENCE'; md.solver = 'EXACT'
    window('w_kitchen', 'y', MY1 - T / 2, 2.9, 3.9, 1.25, 2.25, M, grid=(2, 2))
    window('w_bed_l', 'y', MY1 - T / 2, 1.85, 2.75, 3.95, 5.35, M, grid=(2, 3))
    window('w_bed_r', 'y', MY1 - T / 2, 5.85, 6.75, 3.95, 5.35, M, grid=(2, 3))
    window('w_living', 'x', MX1 - T / 2, 1.9, 3.3, 1.05, 2.35, M, grid=(3, 2))
    sky = emit('skycard', '#E9F1F7', 2.2)
    for (a, b, z0, z1) in ((2.8, 4.0, 1.15, 2.35), (1.75, 2.85, 3.85, 5.45), (5.75, 6.85, 3.85, 5.45)):
        c = box('skycard', (a, MY1 + 0.12, z0), (b, MY1 + 0.13, z1), sky, 0)
        c.visible_shadow = False; c.visible_diffuse = False; c.visible_glossy = False
    # partitions
    box('m_part1', (1.75, MY0, F0), (1.87, MY1 - T, C0), M['plaster'], 0.004)
    box('m_part2', (5.0, MY0, F0), (5.12, MY1 - T, C0), M['plaster'], 0.004)
    # upper floor structure: joist band (oak edge) + ceiling + floor
    box('m_ceil', (MX0 + T, MY0, C0), (MX1 - T, MY1 - T, C0 + 0.03), M['plaster'], 0)
    box('m_joist', (MX0 + T, MY0 + 0.0, C0 + 0.03), (MX1 - T, MY1 - T, F1 - 0.025), M['cut'], 0.003)
    box('m_floor_u', (MX0 + T, MY0, F1 - 0.025), (MX1 - T, MY1 - T, F1), M['oak_floor2'], 0)
    # skirting boards
    for (x0, x1, z) in ((MX0 + T, 1.75, F0), (1.87, 5.0, F0), (5.12, MX1 - T, F0), (MX0 + T, MX1 - T, F1)):
        box('skirt_b', (x0, MY1 - T - 0.015, z), (x1, MY1 - T, z + 0.09), M['trim'], 0.004)
    for x, s in ((MX0 + T, 1), (1.75, -1), (1.87, 1), (5.0, -1), (5.12, 1), (MX1 - T, -1)):
        box('skirt_s', (x, MY0 + 0.01, F0), (x + 0.015 * s, MY1 - T, F0 + 0.09), M['trim'], 0.004)
    for x, s in ((MX0 + T, 1), (MX1 - T, -1)):
        box('skirt_u', (x, MY0 + 0.01, F1), (x + 0.015 * s, MY1 - T, F1 + 0.09), M['trim'], 0.004)
    # roof slab (ridge along y), cut flush at y=0
    ov, th = 0.42, 0.2
    ex0, ex1 = MX0 - ov, MX1 + ov
    ez = EZ - ov * SLOPE
    poly = [(ex0, ez), (RX, RZ), (ex1, ez), (ex1, ez + th), (RX, RZ + th + 0.04), (ex0, ez + th)]
    prism('m_roof', poly, MY0, MY1 + 0.3, M['plaster'], 'y', 0.004)
    shingles('m_sh_l', (ex0 - 0.03, ez + th - 0.012), (RX, RZ + th + 0.03), MY0 + 0.0, MY1 + 0.33, 'y', M['shingle'])
    shingles('m_sh_r', (ex1 + 0.03, ez + th - 0.012), (RX, RZ + th + 0.03), MY0 + 0.0, MY1 + 0.33, 'y', M['shingle'])
    box('m_ridgecap', (RX - 0.1, MY0, RZ + th + 0.03), (RX + 0.1, MY1 + 0.34, RZ + th + 0.075), pbr('ridgecap', '#4A443F', 0.9), 0.015)
    # exposed oak rafters + ridge beam (the lafted timber)
    box('m_ridge', (RX - 0.07, MY0 + 0.0, RZ - 0.3), (RX + 0.07, MY1 - T, RZ - 0.06), M['oak_y'], 0.008)
    y = 0.06
    k = 0
    while y < MY1 - T - 0.1:
        for sgn in (-1, 1):
            xa = RX + sgn * 0.07; xb = RX + sgn * (RX - T)
            za, zb = roof_z(xa), roof_z(xb)
            prism(f'rafter{k}', [(xa, za + 0.0), (xb, zb + 0.0), (xb, zb - 0.15), (xa, za - 0.15)], y, y + 0.07, M['oak_x'], 'y', 0.006)
            k += 1
        y += 0.82
    # collar tie near the cut
    # exterior right wall: siding, corner boards, fascia, gutter, downspout
    siding('m_sid_r', 'x', MX1, 1, MY0, MY1, 0.16, EZ - 0.02, M['siding'], [(1.82, 3.38, 0.9, 2.43)])
    box('m_corner_r', (MX1 - 0.0, MY0 + 0.0, 0.12), (MX1 + 0.045, MY0 + 0.11, EZ), M['trim'], 0.006)
    box('m_found_r', (MX1 - 0.01, MY0, 0.0), (MX1 + 0.035, MY1, 0.17), M['concrete_d'], 0.004)
    for sgn, ex in ((1, ex1), (-1, ex0)):
        box('m_gutter', (ex - 0.0 if sgn > 0 else ex - 0.11, MY0 + 0.0, ez - 0.0), (ex + 0.11 if sgn > 0 else ex, MY1 + 0.3, ez + 0.11), M['trim'], 0.02)
    tube('m_down', [(ex1 + 0.05, 0.25, ez), (ex1 + 0.05, 0.25, ez - 0.12), (MX1 + 0.09, 0.14, EZ - 0.35), (MX1 + 0.09, 0.14, 0.4), (MX1 + 0.3, 0.14, 0.18)], 0.038, M['trim'], smooth=False)
    # exterior shutters on living window (evergreen accent)
    for y0 in (1.9 - 0.06 - 0.36, 3.3 + 0.06):
        box('shutter', (MX1 + 0.03, y0, 1.0), (MX1 + 0.06, y0 + 0.36, 2.4), M['shutter'], 0.006)
        acc = Acc()
        for i in range(14):
            z = 1.06 + i * 0.092
            acc.hexa([(MX1 + 0.06, y0 + 0.04, z), (MX1 + 0.078, y0 + 0.04, z - 0.02), (MX1 + 0.078, y0 + 0.32, z - 0.02), (MX1 + 0.06, y0 + 0.32, z),
                      (MX1 + 0.06, y0 + 0.04, z + 0.07), (MX1 + 0.085, y0 + 0.04, z + 0.045), (MX1 + 0.085, y0 + 0.32, z + 0.045), (MX1 + 0.06, y0 + 0.32, z + 0.07)])
        sl = acc.build('shutter_slats', M['shutter'], 0.002)
        if y0 > 3.0:
            e = empty('shutter_pivot', (MX1 + 0.045, y0 + 0.03, 2.38)); R['shutter'] = e
            parent([o for o in bpy.data.objects if o.name.startswith('shutter') and o is not e and o.parent is None and o.matrix_world.translation.length < 1e-6 and max(v.co.y for v in o.data.vertices) > 3.3], e)
    # chimney
    prism('chimney', [(6.3, roof_z(6.3) + 0.06), (7.0, roof_z(7.0) + 0.06), (7.0, 7.55), (6.3, 7.55)], 2.9, 3.55, M['brick'], 'y', 0.01)
    box('chimney_cap', (6.24, 2.84, 7.55), (7.06, 3.61, 7.66), M['concrete'], 0.015)
    cyl('chimney_pot', (6.65, 3.22, 7.66), 0.13, 0.28, M['terracotta'], r2=0.11)


CODE = b'Laftly'
PK = []


def picket_fence(M):
    """White picket fence along the front-right and right edge, with a gate on the stepping-stone path."""
    acc = Acc()
    def picket(x, y, along, z0=0.06, h=0.92, w=0.075, t=0.02):
        # picket tops are not random: they spell a short code (see the private marks file)
        bit = (CODE[(len(PK) // 8) % len(CODE)] >> (7 - len(PK) % 8)) & 1; PK.append(bit)
        h = h + (0.018 if bit else -0.018); lean = rnd.uniform(-0.012, 0.012)
        dx, dy = (1, 0) if along == 'x' else (0, 1)
        nx_, ny_ = (0, -1) if along == 'x' else (1, 0)
        def P(a, n, z): return (x + dx * a + nx_ * n, y + dy * a + ny_ * n, z)
        acc.hexa([P(-w / 2, 0, z0), P(w / 2, 0, z0), P(w / 2, t, z0), P(-w / 2, t, z0),
                  P(-w / 2 + lean, 0, h - 0.05), P(w / 2 + lean, 0, h - 0.05), P(w / 2 + lean, t, h - 0.05), P(-w / 2 + lean, t, h - 0.05)])
        acc.hexa([P(-w / 2 + lean, 0, h - 0.05), P(w / 2 + lean, 0, h - 0.05), P(w / 2 + lean, t, h - 0.05), P(-w / 2 + lean, t, h - 0.05),
                  P(-0.006 + lean, 0, h), P(0.006 + lean, 0, h), P(0.006 + lean, t, h), P(-0.006 + lean, t, h)])
    fy, fx = LOT_Y + 0.45, PX1 - 0.45
    gate0, gate1 = 5.6, 6.6
    runs = [('x', 1.0, gate0 - 0.06, fy), ('x', gate1 + 0.06, fx - 0.3, fy)]
    for along, a, b, c in runs:
        n = int((b - a) / 0.125)
        for i in range(n + 1):
            u = a + (b - a) * i / n
            picket(u, c, along) if along == 'x' else picket(c, u, along)
        for z in (0.28, 0.68):
            if along == 'x': acc.box((a, c + 0.0, z), (b, c + 0.035, z + 0.07))
            else: acc.box((c - 0.035, a, z), (c, b, z + 0.07))
        m = max(1, int((b - a) / 2.2))
        for i in range(m + 1):
            u = a + (b - a) * i / m
            px, py = (u, c + 0.05) if along == 'x' else (c - 0.05, u)
            box('fence_post', (px - 0.05, py - 0.05, 0.0), (px + 0.05, py + 0.05, 1.02), M['trim'], 0.008)
            cyl('fence_cap', (px, py, 1.02), 0.075, 0.07, M['trim'], r2=0.01, segs=4, bev=0)
    acc.build('fence', M['trim'], 0.004)
    # gate: hinged at gate0, lower hinge is the pivot
    hinge = (gate0 + 0.0, fy + 0.0, 0.22)
    g = empty('gate', hinge); R['gate'] = g
    acc2 = Acc()
    n = 7
    for i in range(n):
        x = gate0 + 0.09 + i * (gate1 - gate0 - 0.18) / (n - 1)
        h = 0.92 + 0.10 * math.sin(math.pi * i / (n - 1))
        w, t = 0.075, 0.02
        acc2.box((x - w / 2, fy - t, 0.1), (x + w / 2, fy, h - 0.05))
        acc2.hexa([(x - w / 2, fy - t, h - 0.05), (x + w / 2, fy - t, h - 0.05), (x + w / 2, fy, h - 0.05), (x - w / 2, fy, h - 0.05),
                   (x - 0.006, fy - t, h), (x + 0.006, fy - t, h), (x + 0.006, fy, h), (x - 0.006, fy, h)])
    for z in (0.26, 0.66):
        acc2.box((gate0 + 0.03, fy, z), (gate1 - 0.03, fy + 0.035, z + 0.07))
    go = acc2.build('gate_mesh', M['trim'], 0.004)
    brace = prism('gate_brace', [(gate0 + 0.05, 0.3), (gate0 + 0.12, 0.3), (gate1 - 0.05, 0.7), (gate1 - 0.12, 0.7)], fy + 0.003, fy + 0.03, M['trim'], 'y', 0.003)
    latch = box('gate_latch', (gate1 - 0.16, fy - 0.045, 0.72), (gate1 - 0.02, fy - 0.02, 0.76), M['brass'], 0.006)
    ring = cyl('gate_ring', (gate1 - 0.12, fy - 0.03, 0.66), 0.035, 0.012, M['brass'], axis='y')
    hs = [box(f'gate_hinge{i}', (gate0 - 0.0, fy - 0.03, z), (gate0 + 0.2, fy - 0.018, z + 0.04), M['black'], 0.004) for i, z in enumerate((0.28, 0.68))]
    parent([go, brace, latch, ring] + hs, g)
    for x in (gate0 - 0.07, gate1 + 0.07):
        box('gate_post', (x - 0.06, fy - 0.01, 0.0), (x + 0.06, fy + 0.11, 1.12), M['trim'], 0.008)
        cyl('gate_postcap', (x, fy + 0.05, 1.12), 0.09, 0.09, M['trim'], r2=0.01, segs=4, bev=0)
    # the screw that has fallen out, brass, on the stone
    R['gate_screw'] = cyl('gate_screw', (gate0 + 0.25, fy - 0.3, 0.05), 0.012, 0.05, M['brass'], axis='x')


def gate_pose(sag, swing):
    """sag: droop angle in plane (rad); swing: opened angle about the vertical hinge (rad)."""
    R['gate'].rotation_euler = (0, sag, -swing)


def ac_unit(M):
    cx, cy, w, h = 9.3, 0.72, 0.84, 0.86
    box('ac_pad', (cx - 0.55, cy - 0.55, 0.0), (cx + 0.55, cy + 0.55, 0.09), M['concrete'], 0.012)
    z0 = 0.09
    body = pbr('ac_body', '#D9D6CC', 0.45, noise=0.03)
    box('ac_core', (cx - w / 2 + 0.03, cy - w / 2 + 0.03, z0 + 0.04), (cx + w / 2 - 0.03, cy + w / 2 - 0.03, z0 + h - 0.06), M['black'], 0)
    box('ac_base', (cx - w / 2, cy - w / 2, z0), (cx + w / 2, cy + w / 2, z0 + 0.07), body, 0.01)
    box('ac_topring', (cx - w / 2, cy - w / 2, z0 + h - 0.09), (cx + w / 2, cy + w / 2, z0 + h - 0.02), body, 0.01)
    for sx in (-1, 1):
        for sy in (-1, 1):
            box('ac_post', (cx + sx * w / 2 - (0.07 if sx > 0 else 0), cy + sy * w / 2 - (0.07 if sy > 0 else 0), z0), (cx + sx * w / 2 + (0.07 if sx < 0 else 0), cy + sy * w / 2 + (0.07 if sy < 0 else 0), z0 + h - 0.02), body, 0.01)
    acc = Acc()
    n = 22
    for i in range(n):
        z = z0 + 0.09 + i * (h - 0.2) / n
        for sx in (-1, 1):
            x = cx + sx * (w / 2 - 0.012)
            acc.hexa([(x - 0.012, cy - w / 2 + 0.06, z), (x + 0.012, cy - w / 2 + 0.06, z + 0.012), (x + 0.012, cy + w / 2 - 0.06, z + 0.012), (x - 0.012, cy + w / 2 - 0.06, z),
                      (x - 0.012, cy - w / 2 + 0.06, z + 0.008), (x + 0.012, cy - w / 2 + 0.06, z + 0.02), (x + 0.012, cy + w / 2 - 0.06, z + 0.02), (x - 0.012, cy + w / 2 - 0.06, z + 0.008)])
            y = cy + sx * (w / 2 - 0.012)
            acc.hexa([(cx - w / 2 + 0.06, y - 0.012, z), (cx + w / 2 - 0.06, y - 0.012, z), (cx + w / 2 - 0.06, y + 0.012, z + 0.012), (cx - w / 2 + 0.06, y + 0.012, z + 0.012),
                      (cx - w / 2 + 0.06, y - 0.012, z + 0.008), (cx + w / 2 - 0.06, y - 0.012, z + 0.008), (cx + w / 2 - 0.06, y + 0.012, z + 0.02), (cx - w / 2 + 0.06, y + 0.012, z + 0.02)])
    acc.build('ac_louvres', body, 0.0)
    # top: shroud ring, grille, fan
    zt = z0 + h - 0.02
    lathe('ac_shroud', [(0.36, 0.0), (0.42, 0.0), (0.42, 0.03), (0.37, 0.045), (0.36, 0.03)], (cx, cy, zt), body, 48, ring=True)
    box('ac_topplate', (cx - w / 2, cy - w / 2, zt - 0.01), (cx + w / 2, cy + w / 2, zt + 0.004), M['black'], 0.0)
    fan = empty('ac_fan', (cx, cy, zt - 0.02)); R['ac_fan'] = fan
    parts = [cyl('ac_hub', (cx, cy, zt - 0.06), 0.07, 0.06, M['steel_d'])]
    for k in range(4):
        a = k * math.pi / 2
        bl = mesh_obj(f'ac_blade{k}', [(0.06, -0.035, 0.0), (0.33, -0.13, -0.03), (0.35, 0.02, 0.0), (0.33, 0.12, 0.035), (0.06, 0.035, 0.012)],
                      [(0, 1, 2, 3, 4)], M['steel_d'], 0, smooth=False, pivot=(0, 0, 0))
        bl.location = (cx, cy, zt - 0.035); bl.rotation_euler = (0, 0, a)
        sm = bl.modifiers.new('s', 'SOLIDIFY'); sm.thickness = 0.006
        parts.append(bl)
    parent(parts, fan)
    for r in (0.08, 0.15, 0.22, 0.29, 0.36):
        tube('ac_gr', [(cx + r * math.cos(a), cy + r * math.sin(a), zt + 0.035 + 0.02 * (1 - r / 0.36)) for a in [i * math.pi / 12 for i in range(24)]], 0.005, M['steel'], cyclic=True)
    for k in range(12):
        a = k * math.pi / 6
        tube('ac_gs', [(cx + 0.06 * math.cos(a), cy + 0.06 * math.sin(a), zt + 0.056), (cx + 0.38 * math.cos(a), cy + 0.38 * math.sin(a), zt + 0.035)], 0.004, M['steel'], smooth=False)
    # line set + disconnect box on the wall
    tube('ac_line1', [(cx - w / 2, cy + 0.2, 0.3), (MX1 + 0.2, cy + 0.2, 0.3), (MX1 + 0.08, cy + 0.2, 0.42), (MX1 + 0.06, cy + 0.2, 0.9), (MX1 + 0.0, cy + 0.2, 0.95)], 0.022, M['black'])
    tube('ac_line2', [(cx - w / 2, cy + 0.27, 0.24), (MX1 + 0.2, cy + 0.27, 0.24), (MX1 + 0.08, cy + 0.27, 0.4), (MX1 + 0.06, cy + 0.27, 0.9), (MX1 + 0.0, cy + 0.27, 0.95)], 0.009, M['copper'])
    box('ac_disc', (MX1 + 0.03, cy - 0.3, 0.95), (MX1 + 0.12, cy - 0.08, 1.27), M['galv'], 0.008)
    tube('ac_whip', [(MX1 + 0.08, cy - 0.19, 0.95), (MX1 + 0.1, cy - 0.19, 0.7), (cx - w / 2 - 0.08, cy - 0.15, 0.5), (cx - w / 2, cy - 0.15, 0.5)], 0.014, M['steel_d'])
    # little ribbon on the grille that lifts when air moves (the 'cool' tell)
    R['ac_center'] = (cx, cy, zt)


def foliage(name, clusters, mat, size, per, seed=0):
    """Leaf cards scattered on cluster shells -> one mesh. clusters: (x,y,z,r)."""
    rr = random.Random(seed)
    verts, faces = [], []
    for (cx, cy, cz, r) in clusters:
        for _ in range(int(per * r * r)):
            n = Vector((rr.gauss(0, 1), rr.gauss(0, 1), rr.gauss(0, 1) * 0.9)).normalized()
            p = Vector((cx, cy, cz)) + n * r * rr.uniform(0.72, 1.04)
            nn = (n + Vector((rr.uniform(-1, 1), rr.uniform(-1, 1), rr.uniform(-1, 1))) * 0.9).normalized()
            t = nn.cross(Vector((rr.uniform(-1, 1), rr.uniform(-1, 1), rr.uniform(-1, 1)))).normalized()
            b = nn.cross(t)
            s = size * rr.uniform(0.7, 1.25)
            k = len(verts)
            for (u, v, w) in ((-0.5, 0, 0), (-0.2, 0.26, 0.04), (0.25, 0.24, 0.04), (0.55, 0, -0.03), (0.25, -0.24, 0.04), (-0.2, -0.26, 0.04)):
                verts.append(p + (t * u + b * v + nn * w) * s)
            faces.append(tuple(range(k, k + 6)))
    o = mesh_obj(name, verts, faces, mat, 0, smooth=True)
    return o


def tree(name, x, y, h, M, seed=1, spread=1.0, leaf='leafcard'):
    rr = random.Random(seed)
    lathe(name + '_trunk', [(0.17 * spread, 0), (0.12 * spread, 0.3), (0.095 * spread, h * 0.45), (0.05, h * 0.66)], (x, y, 0), M['bark'], 14)
    top = h * 0.72
    cl = []
    for k in range(6):
        a = k * 2.4 + rr.uniform(0, 1)
        ex, ey, ez = x + math.cos(a) * 1.3 * spread, y + math.sin(a) * 1.3 * spread, top + rr.uniform(-0.5, 0.4)
        tube(f'{name}_br{k}', [(x, y, h * 0.36 + k * 0.1), (x + (ex - x) * 0.35, y + (ey - y) * 0.35, h * 0.52 + k * 0.03), (ex, ey, ez)], 0.035, M['bark'])
    n = 26
    for k in range(n):
        a = rr.uniform(0, 6.283); rad = (rr.uniform(0, 1) ** 0.7) * 2.0 * spread
        zz = top + rr.uniform(-0.8, 1.5) * (1.0 - rad / (3.2 * spread)) + 0.3
        r = rr.uniform(0.6, 1.05) * spread * (1.0 if k else 1.25)
        cl.append((x + math.cos(a) * rad, y + math.sin(a) * rad, zz, r))
        blob(f'{name}_core{k}', (cl[-1][0], cl[-1][1], zz), r * 0.74, M['leafdark'], seed=seed * 31 + k, sub=2, rough=0.2)
    foliage(name + '_leaves', cl, M[leaf], 0.15, 900, seed)


def shrubs(M):
    spots = [(8.95, 1.75, .36), (9.0, 2.5, .42), (8.95, 3.25, .38), (9.0, 3.95, .44),
             (1.25, -0.5, .34), (-5.45, -1.6, .4), (-5.5, -0.7, .46), (-5.45, 0.3, .4)]
    for i, (x, y, r) in enumerate(spots):
        blob(f'shrub{i}', (x, y, r * 0.8), r * 0.82, M['leafdark'], seed=i + 3, sub=3, rough=0.15, squash=(1, 1, 0.9), detail=3.5)
        foliage(f'shrubl{i}', [(x, y, r * 0.8, r)], M['leafcard2'], 0.055, 9000, i)
    # terracotta planters with small topiary at the cut edge
    for i, (x, y) in enumerate(((8.95, -0.3),)):
        lathe(f'planter{i}', [(0.0, 0), (0.17, 0), (0.24, 0.36), (0.26, 0.36), (0.26, 0.4), (0.21, 0.4), (0.2, 0.34), (0, 0.34)], (x, y, 0.0), M['terracotta'], 24)
        blob(f'planter_b{i}', (x, y, 0.66), 0.24, M['leafdark'], seed=40 + i, sub=3, rough=0.1)
        foliage(f'planter_l{i}', [(x, y, 0.66, 0.29)], M['leafcard2'], 0.05, 9000, 77)


def extras(M):
    # plain mailbox on an oak post by the driveway (no numbers, no name)
    mx, my = -0.3, -6.5
    box('mb_post', (mx - 0.045, my - 0.045, 0.0), (mx + 0.045, my + 0.045, 1.0), M['oak_z'], 0.008)
    box('mb_arm', (mx - 0.045, my - 0.3, 0.96), (mx + 0.045, my + 0.2, 1.02), M['oak_y'], 0.008)
    prof = [(-0.1, 0.0), (0.1, 0.0), (0.1, 0.12)] + [(0.1 * math.cos(a), 0.12 + 0.1 * math.sin(a)) for a in [i * math.pi / 10 for i in range(1, 10)]] + [(-0.1, 0.12)]
    prism('mb_box', prof, my - 0.3, my + 0.18, M['green'], 'y', 0.006).location = (mx, 0, 1.02)
    box('mb_flag', (mx + 0.102, my - 0.02, 1.1), (mx + 0.112, my + 0.0, 1.32), M['brass'], 0.003)
    box('mb_flag2', (mx + 0.102, my - 0.02, 1.25), (mx + 0.112, my + 0.1, 1.32), M['brass'], 0.003)
    cyl('mb_knob', (mx, my - 0.32, 1.2), 0.014, 0.02, M['brass'], axis='y')
    # flowers: little clumps along the fence and by the house
    rr = random.Random(4)
    cols = [pbr('fl_w', '#F6F2E6', 0.6), pbr('fl_y', '#E2B23E', 0.6), pbr('fl_p', '#D98A7A', 0.6), pbr('fl_v', '#8E86B5', 0.6)]
    fy = LOT_Y + 0.45
    spots = [(x, fy + 0.25 + rr.uniform(0, 0.15)) for x in [1.2 + i * 0.52 for i in range(8)] + [7.0 + i * 0.5 for i in range(6)]]
    spots += [(1.2 + rr.uniform(0, 0.3), -0.95 - i * 0.3) for i in range(3)] + [(9.6 + rr.uniform(-0.1, 0.2), 1.6 + i * 0.5) for i in range(6)]
    cl = []
    for i, (x, y) in enumerate(spots):
        cl.append((x, y, 0.1, 0.16))
        for k in range(rr.randint(4, 7)):
            fx, fyy, fz = x + rr.uniform(-0.15, 0.15), y + rr.uniform(-0.12, 0.12), rr.uniform(0.2, 0.36)
            tube(f'fl_stem{i}{k}', [(x + (fx - x) * 0.4, y + (fyy - y) * 0.4, 0.02), (fx, fyy, fz)], 0.004, M['leafdark'], res=4, smooth=False)
            R.setdefault('flowers', []).append(blob(f'fl_head{i}{k}', (fx, fyy, fz), rr.uniform(0.045, 0.07), cols[(i + k // 3) % 4], seed=i * 7 + k, sub=2, rough=0.25, squash=(1, 1, 0.7)))
    foliage('fl_leaves', cl, M['leafcard2'], 0.06, 2500, 9)
    # a few fallen leaves on the lawn, drive and street (hand-made untidiness)
    lv, lf = [], []
    for i in range(110):
        x, y = rr.uniform(PX0 + 0.5, PX1 - 0.5), rr.uniform(PY0 + 0.4, -0.4)
        if GX0 < x < 0.2 and y > GY0 - 0.2: continue
        a = rr.uniform(0, 6.28); s_ = rr.uniform(0.05, 0.09); zz = 0.085 if y > LOT_Y and not (-4.25 < x < -0.75) else 0.058 if y > LOT_Y else 0.02
        k = len(lv)
        for (u, v) in ((-0.5, 0), (0, 0.28), (0.5, 0), (0, -0.28)):
            lv.append((x + (u * math.cos(a) - v * math.sin(a)) * s_, y + (u * math.sin(a) + v * math.cos(a)) * s_, zz + rr.uniform(0, 0.008)))
        lf.append((k, k + 1, k + 2, k + 3))
    R['fallen'] = mesh_obj('fallen_leaves', lv, lf, pbr('fallen', '#A8792F', 0.7, noise=0.3, nscale=3), 0)
    # the dark-room blocker: unseen by the camera, it shades the living room so the room depends on its lamps
    bm_, nt_, out_ = new_mat('blk')
    tr_ = lib._n(nt_, 'ShaderNodeBsdfTransparent', {'Color': (0.30, 0.31, 0.34, 1)})
    nt_.links.new(tr_.outputs[0], out_.inputs['Surface'])
    bl = box('room_blocker', (5.05, 0.03, 0.1), (MX1 + 0.02, 0.04, 3.0), bm_, 0)   # just inside the cut faces, so the white trim around the room stays lit
    bl.visible_camera = False; bl.visible_glossy = False; bl.visible_transmission = False
    R['blocker'] = bl
    # garden hose coiled on the right wall
    cyl('hose_hook', (MX1 + 0.03, 3.75, 0.95), 0.05, 0.12, M['black'], axis='x')
    for k in range(4):
        r = 0.2 + 0.012 * k
        tube(f'hose{k}', [(MX1 + 0.06 + 0.022 * k, 3.75 + r * math.cos(a), 0.86 + r * math.sin(a)) for a in [j * math.pi / 12 for j in range(24)]], 0.014, pbr('hose', '#3F6B4E', 0.5), cyclic=True)
    cyl('spigot', (MX1 + 0.03, 3.45, 0.5), 0.018, 0.09, M['brass'], axis='x')
    # doormat-style stone threshold at the open edge of the living room


DIAL_SWAPPED = True        # red is now on the side the needle rests on when the unit is dead


def thermometer(M):
    """Big garden dial on the siding by the AC: needle in the red when the unit is dead, in the green when it runs."""
    x, y, z, r = MX1 + 0.035, 1.12, 1.95, 0.2
    lathe('th_rim', [(r - 0.02, 0.0), (r, 0.0), (r, 0.035), (r - 0.02, 0.03)], (x, y, z), M['brass'], 48, axis='x', ring=True)
    cyl('th_face', (x, y, z), r - 0.018, 0.012, M['paper'], axis='x', bev=0)
    a0, a1 = math.radians(215), math.radians(-35)
    for (f0, f1, col) in ((0.0, 0.42, '#B8402E'), (0.44, 0.64, '#C8A24E'), (0.66, 1.0, '#245849')):
        n = 14
        pts = []
        for i in range(n + 1):
            a = a0 + (a1 - a0) * (f0 + (f1 - f0) * i / n)
            pts.append((y - (r - 0.045) * math.cos(a), z + (r - 0.045) * math.sin(a)))
        for i in range(n, -1, -1):
            a = a0 + (a1 - a0) * (f0 + (f1 - f0) * i / n)
            pts.append((y - (r - 0.085) * math.cos(a), z + (r - 0.085) * math.sin(a)))
        prism('th_arc', pts, x + 0.012, x + 0.016, pbr('th' + col, col, 0.6), 'x', 0)
    nd = box('th_needle', (x + 0.02, y - 0.012, z - 0.03), (x + 0.026, y + 0.012, z + r - 0.05), M['black'], 0.003, pivot=(x + 0.02, y, z))
    cyl('th_hub', (x + 0.018, y, z), 0.022, 0.014, M['brass'], axis='x')
    R['th_needle'] = nd


def gobo(M):
    """Out-of-frame branch that throws soft leaf dapple across the front-left lawn, drive and garage. Never seen by the camera."""
    rr = random.Random(12)
    cl = []
    for k in range(16):
        cl.append((-6.9 + rr.uniform(-1.7, 1.7), -7.9 + rr.uniform(-1.5, 1.5), 3.6 + rr.uniform(-0.8, 1.2), rr.uniform(0.35, 0.7)))
    o = foliage('gobo', cl, M['leafdark'], 0.3, 130, 5)
    o.visible_camera = False; o.visible_glossy = False; o.visible_diffuse = False; o.visible_transmission = False
    R['gobo'] = o


def sprinklers(M):
    """Pop-up heads with a sweeping fan of water. Hidden (not rendered at all) until the finale turns them on."""
    wat = pbr('spray', '#F2F8FB', 0.15, alpha=0.32, spec=1.0)
    R['spr'] = []
    rr = random.Random(21)
    for k, (x, y) in enumerate(SPRINKLERS):
        e = empty(f'spr{k}', (x, y, 0.0))
        parts = [cyl(f'spr_head{k}', (x, y, 0.0), 0.03, 0.16, M['black'], bev=0.006)]
        for j in range(11):
            a = math.radians(-42 + j * 8.4 + rr.uniform(-2, 2)); L_ = rr.uniform(2.6, 3.9); hgt = rr.uniform(0.9, 1.4)
            pts = [(x + math.cos(a) * L_ * u, y + math.sin(a) * L_ * u, 0.15 + 4 * hgt * u * (1 - u) * (0.75 + 0.25 * u)) for u in (0, 0.2, 0.42, 0.62, 0.8, 0.93, 1.0)]
            o = tube(f'spr_jet{k}_{j}', pts, 0.016, wat, res=4)
            o.visible_shadow = False
            parts.append(o)
        parent(parts, e)
        R['spr'].append(e)


def build(M):
    hoop(M)
    window_box(M)
    sprinklers(M)
    thermometer(M)
    extras(M)
    grounds(M)
    garage(M)
    main_shell(M)
    picket_fence(M)
    ac_unit(M)
    tree('treeA', -3.0, 4.9, 8.4, M, seed=2, spread=1.2)
    tree('treeB', 9.7, 4.4, 5.2, M, seed=5, spread=0.75)
    shrubs(M)
