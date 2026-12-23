"""Helpers: materials (all procedural) and mesh builders for the Laftly hero miniature.
World units are metres. Meshes are built in world coordinates unless a pivot is given."""
import bpy, bmesh, math, random
from mathutils import Vector, Matrix

D = bpy.data
MATS = {}


def srgb(h):
    h = h.lstrip('#')
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c) + (1,)


# ---------------------------------------------------------------- node sugar
def _n(nt, typ, ins=None, **props):
    n = nt.nodes.new(typ)
    for k, v in props.items():
        setattr(n, k, v)
    for k, v in (ins or {}).items():
        sock = n.inputs[k]
        if hasattr(v, 'node'):
            nt.links.new(v, sock)
        else:
            sock.default_value = v
    return n


def new_mat(name):
    m = D.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    for n in list(nt.nodes):
        nt.nodes.remove(n)
    out = nt.nodes.new('ShaderNodeOutputMaterial')
    return m, nt, out


def _coords(nt, scale=(1, 1, 1), rot=(0, 0, 0)):
    tc = _n(nt, 'ShaderNodeTexCoord')
    mp = _n(nt, 'ShaderNodeMapping', {'Vector': tc.outputs['Object'], 'Scale': scale, 'Rotation': rot})
    return mp.outputs['Vector']


def _bump(nt, height, strength=0.3, dist=0.01):
    return _n(nt, 'ShaderNodeBump', {'Height': height, 'Strength': strength, 'Distance': dist}).outputs['Normal']


def pbr(name, color, rough=0.5, metal=0.0, noise=0.0, nscale=30.0, bump=0.0, bscale=200.0,
        coat=0.0, sheen=0.0, emit=None, estr=0.0, trans=0.0, ior=1.45, alpha=1.0, sss=0.0, spec=0.5):
    """General principled material with optional colour mottling and fine bump."""
    if name in MATS:
        return MATS[name]
    m, nt, out = new_mat(name)
    col = srgb(color) if isinstance(color, str) else tuple(color)
    b = _n(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': col, 'Roughness': rough, 'Metallic': metal,
                                            'Coat Weight': coat, 'Sheen Weight': sheen, 'IOR': ior,
                                            'Transmission Weight': trans, 'Alpha': alpha,
                                            'Subsurface Weight': sss, 'Specular IOR Level': spec})
    if noise:
        nz = _n(nt, 'ShaderNodeTexNoise', {'Vector': _coords(nt), 'Scale': nscale, 'Detail': 4.0, 'Roughness': 0.6})
        dark = tuple(c * (1 - noise) for c in col[:3]) + (1,)
        lite = tuple(min(1, c * (1 + noise * 0.6)) for c in col[:3]) + (1,)
        mx = _n(nt, 'ShaderNodeMix', {'Factor': nz.outputs['Fac'], 'A': dark, 'B': lite}, data_type='RGBA')
        nt.links.new(mx.outputs['Result'], b.inputs['Base Color'])
    if bump:
        nz2 = _n(nt, 'ShaderNodeTexNoise', {'Vector': _coords(nt), 'Scale': bscale, 'Detail': 3.0})
        nt.links.new(_bump(nt, nz2.outputs['Fac'], bump), b.inputs['Normal'])
    if emit is not None:
        b.inputs['Emission Color'].default_value = srgb(emit) if isinstance(emit, str) else tuple(emit)
        b.inputs['Emission Strength'].default_value = estr
    nt.links.new(b.outputs['BSDF'], out.inputs['Surface'])
    m['bsdf'] = b.name
    MATS[name] = m
    return m


def bsdf(m):
    return m.node_tree.nodes[m['bsdf']]


def wood(name, c1, c2, axis='x', grain=1.0, rough=0.45, plank=None, coat=0.0):
    """Oak-like grain running along `axis`. plank=(length,width) adds floorboard joints (xy plane)."""
    if name in MATS:
        return MATS[name]
    m, nt, out = new_mat(name)
    a, b_ = srgb(c1), srgb(c2)
    sc = {'x': (1.2, 14, 14), 'y': (14, 1.2, 14), 'z': (14, 14, 1.2)}[axis]
    v = _coords(nt, tuple(s * grain for s in sc))
    nz = _n(nt, 'ShaderNodeTexNoise', {'Vector': v, 'Scale': 3.0, 'Detail': 6.0, 'Roughness': 0.65, 'Distortion': 1.2})
    fine = _n(nt, 'ShaderNodeTexNoise', {'Vector': v, 'Scale': 40.0, 'Detail': 2.0})
    mx = _n(nt, 'ShaderNodeMix', {'Factor': nz.outputs['Fac'], 'A': a, 'B': b_}, data_type='RGBA')
    colour = mx.outputs['Result']
    height = fine.outputs['Fac']
    if plank:
        rot = (0, 0, 0) if axis == 'x' else (0, 0, math.pi / 2)
        br = _n(nt, 'ShaderNodeTexBrick', {'Vector': _coords(nt, rot=rot), 'Color1': (0.78, 0.78, 0.78, 1),
                                           'Color2': (1.12, 1.12, 1.12, 1), 'Mortar': (0.35, 0.3, 0.25, 1),
                                           'Scale': 1.0, 'Mortar Size': 0.004, 'Mortar Smooth': 0.3, 'Bias': 0.0,
                                           'Brick Width': plank[0], 'Row Height': plank[1]}, offset=0.37)
        mul = _n(nt, 'ShaderNodeMix', {'Factor': 1.0, 'A': colour, 'B': br.outputs['Color']},
                 data_type='RGBA', blend_type='MULTIPLY')
        colour = mul.outputs['Result']
        sub = _n(nt, 'ShaderNodeMath', {0: fine.outputs['Fac'], 1: br.outputs['Fac']}, operation='SUBTRACT')
        sub.inputs[1].default_value = 0
        mm = _n(nt, 'ShaderNodeMath', {0: br.outputs['Fac'], 1: -6.0}, operation='MULTIPLY')
        add = _n(nt, 'ShaderNodeMath', {0: fine.outputs['Fac'], 1: mm.outputs[0]}, operation='ADD')
        height = add.outputs[0]
    b = _n(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': colour, 'Roughness': rough, 'Coat Weight': coat,
                                            'Coat Roughness': 0.25})
    rr = _n(nt, 'ShaderNodeMapRange', {'Value': nz.outputs['Fac'], 'To Min': rough - 0.08, 'To Max': rough + 0.12})
    nt.links.new(rr.outputs[0], b.inputs['Roughness'])
    nt.links.new(_bump(nt, height, 0.25, 0.004), b.inputs['Normal'])
    nt.links.new(b.outputs['BSDF'], out.inputs['Surface'])
    m['bsdf'] = b.name
    MATS[name] = m
    return m


def bricks(name, c1, c2, mortar, bw=0.22, rh=0.075, ms=0.012, rough=0.8, rot=(0, 0, 0), bump=0.6, bias=0.0, scale=(1, 1, 1)):
    """Brick / tile / shingle pattern in the object's XY plane (rotate coords with `rot`)."""
    if name in MATS:
        return MATS[name]
    m, nt, out = new_mat(name)
    v = _coords(nt, scale, rot)
    br = _n(nt, 'ShaderNodeTexBrick', {'Vector': v, 'Color1': srgb(c1), 'Color2': srgb(c2), 'Mortar': srgb(mortar),
                                       'Scale': 1.0, 'Mortar Size': ms, 'Mortar Smooth': 0.2, 'Bias': bias,
                                       'Brick Width': bw, 'Row Height': rh})
    nz = _n(nt, 'ShaderNodeTexNoise', {'Vector': _coords(nt), 'Scale': 60.0, 'Detail': 3.0})
    mul = _n(nt, 'ShaderNodeMix', {'Factor': 0.25, 'A': br.outputs['Color'], 'B': nz.outputs['Color']},
             data_type='RGBA', blend_type='SOFT_LIGHT')
    b = _n(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': mul.outputs['Result'], 'Roughness': rough})
    inv = _n(nt, 'ShaderNodeMath', {0: 1.0, 1: br.outputs['Fac']}, operation='SUBTRACT')
    add = _n(nt, 'ShaderNodeMath', {0: inv.outputs[0], 1: nz.outputs['Fac']}, operation='MULTIPLY_ADD')
    add.inputs[2].default_value = 0.0
    hh = _n(nt, 'ShaderNodeMath', {0: inv.outputs[0], 1: nz.outputs['Fac']}, operation='ADD')
    hh.inputs[1].default_value = 0
    h2 = _n(nt, 'ShaderNodeMix', {'Factor': 0.12, 'A': inv.outputs[0], 'B': nz.outputs['Fac']}, data_type='FLOAT')
    nt.links.new(_bump(nt, h2.outputs['Result'], bump, 0.006), b.inputs['Normal'])
    nt.links.new(b.outputs['BSDF'], out.inputs['Surface'])
    m['bsdf'] = b.name
    MATS[name] = m
    return m


def glass(name='glass', tint=(0.9, 0.96, 0.95, 1), refl=0.12):
    """Cheap window glass: mostly transparent, a little mirror. No refraction, no caustic noise."""
    if name in MATS:
        return MATS[name]
    m, nt, out = new_mat(name)
    tr = _n(nt, 'ShaderNodeBsdfTransparent', {'Color': tint})
    gl = _n(nt, 'ShaderNodeBsdfGlossy', {'Color': (1, 1, 1, 1), 'Roughness': 0.02})
    fr = _n(nt, 'ShaderNodeFresnel', {'IOR': 1.5})
    mr = _n(nt, 'ShaderNodeMapRange', {'Value': fr.outputs[0], 'From Min': 0.0, 'From Max': 1.0, 'To Min': refl, 'To Max': 1.0})
    mx = _n(nt, 'ShaderNodeMixShader', {0: mr.outputs[0], 1: tr.outputs[0], 2: gl.outputs[0]})
    nt.links.new(mx.outputs[0], out.inputs['Surface'])
    MATS[name] = m
    return m


def emit(name, color, strength):
    if name in MATS:
        return MATS[name]
    m, nt, out = new_mat(name)
    e = _n(nt, 'ShaderNodeEmission', {'Color': srgb(color) if isinstance(color, str) else color, 'Strength': strength})
    nt.links.new(e.outputs[0], out.inputs['Surface'])
    m['emit'] = e.name
    MATS[name] = m
    return m


def shade(name, color, strength=2.0):
    """Lamp shade: diffuse cloth that also glows; strength is set per state."""
    if name in MATS:
        return MATS[name]
    m, nt, out = new_mat(name)
    b = _n(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': srgb(color), 'Roughness': 0.8, 'Sheen Weight': 0.3,
                                            'Emission Color': srgb('#FFB872'), 'Emission Strength': strength})
    nt.links.new(b.outputs[0], out.inputs['Surface'])
    m['bsdf'] = b.name
    MATS[name] = m
    return m


# ---------------------------------------------------------------- mesh builders
COLL = None


def link(o):
    (COLL or bpy.context.scene.collection).objects.link(o)
    return o


def _finish(o, mat, bev, smooth=True, segs=2):
    if mat:
        o.data.materials.append(mat)
    if smooth:
        o.data.shade_smooth()
    if bev and bev > 0:
        md = o.modifiers.new('bev', 'BEVEL')
        md.width = bev
        md.segments = segs
        md.limit_method = 'ANGLE'
        md.angle_limit = math.radians(40)
        md.harden_normals = True
        md.miter_outer = 'MITER_ARC'
    elif smooth:
        try:
            o.data.set_sharp_from_angle(angle=math.radians(35))
        except Exception:
            pass
    return o


def mesh_obj(name, verts, faces, mat=None, bev=0.0, smooth=True, pivot=None, edges=()):
    me = D.meshes.new(name)
    if pivot is not None:
        p = Vector(pivot)
        verts = [Vector(v) - p for v in verts]
    me.from_pydata([tuple(v) for v in verts], list(edges), faces)
    me.update()
    o = D.objects.new(name, me)
    if pivot is not None:
        o.location = pivot
    link(o)
    return _finish(o, mat, bev, smooth)


def box(name, a, b, mat, bev=0.008, pivot=None, rot=None):
    x0, y0, z0 = (min(a[i], b[i]) for i in range(3))
    x1, y1, z1 = (max(a[i], b[i]) for i in range(3))
    v = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0), (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]
    f = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    bev = min(bev, 0.45 * min(x1 - x0, y1 - y0, z1 - z0)) if bev else 0
    o = mesh_obj(name, v, f, mat, bev, pivot=pivot)
    if rot:
        o.rotation_euler = rot
    return o


def prism(name, poly, d0, d1, mat, axis='y', bev=0.008, pivot=None):
    """Extrude a 2D polygon (list of (u,v)) along an axis. axis 'y': poly is (x,z); 'x': (y,z); 'z': (x,y)."""
    n = len(poly)

    def P(u, v, d):
        return {'y': (u, d, v), 'x': (d, u, v), 'z': (u, v, d)}[axis]
    verts = [P(u, v, d0) for u, v in poly] + [P(u, v, d1) for u, v in poly]
    faces = [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))]
    for i in range(n):
        j = (i + 1) % n
        faces.append((i, i + n, j + n, j))
    o = mesh_obj(name, verts, faces, mat, bev, pivot=pivot)
    bm = bmesh.new(); bm.from_mesh(o.data); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(o.data); bm.free()
    return o


def lathe(name, prof, center, mat, segs=40, axis='z', pivot=None, bev=0.0, ring=False):
    """Revolve profile [(r,h),...] about an axis through `center`."""
    cx, cy, cz = center
    verts, faces = [], []
    if ring:
        prof = list(prof) + [prof[0]]
    n = len(prof)
    for s in range(segs):
        a = 2 * math.pi * s / segs
        ca, sa = math.cos(a), math.sin(a)
        for r, h in prof:
            if axis == 'z':
                verts.append((cx + r * ca, cy + r * sa, cz + h))
            elif axis == 'y':
                verts.append((cx + r * ca, cy + h, cz + r * sa))
            else:
                verts.append((cx + h, cy + r * ca, cz + r * sa))
    for s in range(segs):
        s2 = (s + 1) % segs
        for i in range(n - 1):
            faces.append((s * n + i, s2 * n + i, s2 * n + i + 1, s * n + i + 1))
    o = mesh_obj(name, verts, faces, mat, bev, pivot=pivot)
    bm = bmesh.new(); bm.from_mesh(o.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(o.data); bm.free()
    o.data.shade_smooth()
    try:
        o.data.set_sharp_from_angle(angle=math.radians(50))
    except Exception:
        pass
    return o


def cyl(name, center, r, h, mat, axis='z', segs=32, bev=0.006, pivot=None, r2=None):
    """Cylinder from `center` (base centre) extending h along axis."""
    r2 = r if r2 is None else r2
    b = min(bev, r * 0.4, h * 0.4) if bev else 0
    prof = [(0, 0), (r - b, 0), (r, b), (r2, h - b), (r2 - b, h), (0, h)] if b else [(0, 0), (r, 0), (r2, h), (0, h)]
    return lathe(name, prof, center, mat, segs, axis, pivot)


def tube(name, pts, r, mat, res=8, cyclic=False, smooth=True):
    """Pipe / cord through points (poly or smoothed)."""
    cu = D.curves.new(name, 'CURVE')
    cu.dimensions = '3D'
    sp = cu.splines.new('NURBS' if smooth else 'POLY')
    sp.points.add(len(pts) - 1)
    for p, c in zip(sp.points, pts):
        p.co = (*c, 1)
    if smooth:
        sp.use_endpoint_u = True
        sp.order_u = min(3, len(pts))
    sp.use_cyclic_u = cyclic
    cu.bevel_depth = r
    cu.bevel_resolution = res // 2
    cu.resolution_u = 8
    cu.use_fill_caps = True
    o = D.objects.new(name, cu)
    o.data.materials.append(mat)
    link(o)
    return o


def blob(name, center, r, mat, seed=0, sub=3, rough=0.25, squash=(1, 1, 1), detail=2.2):
    """Lumpy sphere (foliage, stones, cushions) displaced by 3D noise."""
    from mathutils import noise
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=1.0)
    off = Vector((seed * 3.1, seed * 1.7, seed * 0.9))
    for v in bm.verts:
        n = v.co.normalized()
        d = noise.fractal(n * detail + off, 1.0, 2.0, 3) * rough
        d2 = noise.noise(n * detail * 5 + off) * rough * 0.25
        v.co = n * (1 + d + d2)
        v.co = Vector((v.co.x * squash[0], v.co.y * squash[1], v.co.z * squash[2])) * r
    me = D.meshes.new(name)
    bm.to_mesh(me); bm.free()
    o = D.objects.new(name, me)
    o.location = center
    link(o)
    me.materials.append(mat)
    me.shade_smooth()
    return o


def empty(name, loc):
    o = D.objects.new(name, None)
    o.location = loc
    link(o)
    return o


def parent(children, par):
    for c in children:
        mw = c.matrix_world.copy() if c.parent is None else None
        c.parent = par
        c.matrix_parent_inverse = Matrix.Translation(par.location).inverted()
    return par


def frame_rect(name, x0, z0, x1, z1, y, w, d, mat, plane='xz', bev=0.004):
    """Rectangular frame (window/door casing/picture). plane 'xz' at depth y (front at y-d..y), or 'yz' at depth x."""
    parts = []
    segs = [((x0 - w, z1), (x1 + w, z1 + w)), ((x0 - w, z0 - w), (x1 + w, z0)), ((x0 - w, z0), (x0, z1)), ((x1, z0), (x1 + w, z1))]
    for i, ((a0, b0), (a1, b1)) in enumerate(segs):
        if plane == 'xz':
            parts.append(box(f'{name}.{i}', (a0, y - d, b0), (a1, y, b1), mat, bev))
        else:
            parts.append(box(f'{name}.{i}', (y - d, a0, b0), (y, a1, b1), mat, bev))
    return parts
