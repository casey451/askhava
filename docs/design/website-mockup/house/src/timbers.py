"""The name picture: two hand-hewn spruce timbers cut to the two halves of the Laftly mark, seen straight down, apart and joined.

  python3 timbers.py                      # 20 positions -> ../stills/raw/timbers_00.png (apart, low view) ... timbers_19.png (locked, from above)
  LAFTLY_DEV=OPTIX python3 timbers.py     # on a graphics card (same switch and memory handling as the story renderer)
  options: --seq 20  --only 0,19  --res 1600x1440  --spp 96  --out PATTERN      (resumable: finished positions are skipped)

Two heavy hand-hewn spruce beams. The slider starts on a low three-quarter view of the bar about to enter the corner and ends
straight above it, locked, where the two beams are the Laftly mark. Last position, seen from above: In the frame the outline sits at
left 16.7%, right 83.9% of the width, top 14.7%, bottom 81.4% of the height (uniform scale; the mark is 446 x 399).
Output: RGBA (shadow in alpha) and NAME_page.png on the page colour."""
import bpy, sys, os, math, argparse
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mathutils import Vector
import lib
from lib import srgb, D

PAGE = (0xF7, 0xF5, 0xF0)
FRAME_W = 1.0 / 0.672            # metres across the frame when the mark is 1 m wide
BAR_ANG = math.atan2(102.63, 235.85)        # the bar's own direction (up to the right)


def outlines():
    import re
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    PATH = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'marks.py')).read().split('PATH = (')[1].split(')\nLOG')[0]
    PATH = ''.join(re.findall(r'"([^"]*)"', PATH))
    def arc(p0, r, sweep, p1, n=10):
        (x0, y0), (x1, y1) = p0, p1
        dx, dy = (x1 - x0) / 2, (y1 - y0) / 2
        d = math.hypot(dx, dy); r = max(r, d); h = math.sqrt(max(r * r - d * d, 0.0))
        mx, my = (x0 + x1) / 2, (y0 + y1) / 2; s = 1 if sweep else -1
        cx, cy = mx - s * h * dy / d, my + s * h * dx / d
        a0, a1 = math.atan2(y0 - cy, x0 - cx), math.atan2(y1 - cy, x1 - cx)
        if sweep and a1 < a0: a1 += 2 * math.pi
        if not sweep and a1 > a0: a1 -= 2 * math.pi
        return [(cx + r * math.cos(a0 + (a1 - a0) * i / n), cy + r * math.sin(a0 + (a1 - a0) * i / n)) for i in range(1, n + 1)]
    polys, cur = [], []
    for cmd, args in re.findall(r'([MLAZ])([^MLAZ]*)', PATH):
        v = [float(x) for x in args.split()] if args.strip() else []
        if cmd == 'M': cur = [(v[0], v[1])]
        elif cmd == 'L': cur.append((v[0], v[1]))
        elif cmd == 'A': cur += arc(cur[-1], v[0], int(v[4]), (v[5], v[6]))
        elif cmd == 'Z': polys.append(cur); cur = []
    return [[((sx - 223.0) / 446.0, (199.5 - sy) / 446.0) for sx, sy in p] for p in polys]


TH = 0.34                          # timber depth (the mark is 1 m wide, so these are heavy beams)
N_POS = 20


def spruce(name, offset=None):
    """Solid spruce: growth rings are real cylinders round a pith that runs along the timber's local X, so every cut face shows what
    it should: rings on the ends, straight or cathedral grain on the faces, drying checks that follow the rays."""
    m, nt, out = lib.new_mat(name)
    N = lib._n
    tc = N(nt, 'ShaderNodeTexCoord')
    P = tc.outputs['Object']
    if offset:                         # a different stretch of the tree for each log (used by the story's ending; the stills pass none)
        P = N(nt, 'ShaderNodeVectorMath', {0: P, 1: offset}, operation='ADD').outputs[0]
    wob = N(nt, 'ShaderNodeTexNoise', {'Vector': N(nt, 'ShaderNodeMapping', {'Vector': P, 'Scale': (0.9, 2.2, 2.2)}).outputs[0], 'Scale': 1.0, 'Detail': 2.0})
    wsc = N(nt, 'ShaderNodeVectorMath', {0: wob.outputs['Color'], 'Scale': 0.022}, operation='SCALE')
    pw = N(nt, 'ShaderNodeVectorMath', {0: P, 1: wsc.outputs[0]}, operation='ADD')
    xyz = N(nt, 'ShaderNodeSeparateXYZ', {0: pw.outputs[0]})
    py = N(nt, 'ShaderNodeMath', {0: xyz.outputs['Y'], 1: 0.10}, operation='SUBTRACT')
    pz = N(nt, 'ShaderNodeMath', {0: xyz.outputs['Z'], 1: -0.02}, operation='SUBTRACT')          # pith low in the beam: ends show the rings' heart, the top face is far enough from it to have no flat 'eyes'
    r2 = N(nt, 'ShaderNodeMath', {0: N(nt, 'ShaderNodeMath', {0: py.outputs[0], 1: py.outputs[0]}, operation='MULTIPLY').outputs[0],
                                  1: N(nt, 'ShaderNodeMath', {0: pz.outputs[0], 1: pz.outputs[0]}, operation='MULTIPLY').outputs[0]}, operation='ADD')
    rad0 = N(nt, 'ShaderNodeMath', {0: r2.outputs[0]}, operation='SQRT')
    # no tree grows evenly: ring width wanders (fast years, slow years) and each ring has its own tone
    wig = N(nt, 'ShaderNodeTexNoise', {'Vector': N(nt, 'ShaderNodeMapping', {'Vector': P, 'Scale': (0.25, 7.0, 7.0)}).outputs[0], 'Scale': 1.0, 'Detail': 3.0, 'Roughness': 0.6})
    yrs = N(nt, 'ShaderNodeTexNoise', {'Vector': N(nt, 'ShaderNodeCombineXYZ', {'X': N(nt, 'ShaderNodeMath', {0: rad0.outputs[0], 1: 9.0}, operation='MULTIPLY').outputs[0]}).outputs[0], 'Scale': 1.0, 'Detail': 1.0})
    rad = N(nt, 'ShaderNodeMath', {0: rad0.outputs[0], 1: N(nt, 'ShaderNodeMath', {0: N(nt, 'ShaderNodeMath', {0: wig.outputs['Fac'], 1: 0.5}, operation='SUBTRACT').outputs[0], 1: 0.024}, operation='MULTIPLY').outputs[0]}, operation='ADD')
    rad = N(nt, 'ShaderNodeMath', {0: rad.outputs[0], 1: N(nt, 'ShaderNodeMath', {0: N(nt, 'ShaderNodeMath', {0: yrs.outputs['Fac'], 1: 0.5}, operation='SUBTRACT').outputs[0], 1: 0.03}, operation='MULTIPLY').outputs[0]}, operation='ADD')
    saw = N(nt, 'ShaderNodeMath', {0: N(nt, 'ShaderNodeMath', {0: rad.outputs[0], 1: 72.0}, operation='MULTIPLY').outputs[0]}, operation='FRACT')
    late = N(nt, 'ShaderNodeMapRange', {'Value': saw.outputs[0], 'From Min': 0.72, 'From Max': 0.98}, interpolation_type='SMOOTHSTEP')
    fib = N(nt, 'ShaderNodeTexNoise', {'Vector': N(nt, 'ShaderNodeMapping', {'Vector': P, 'Scale': (3.0, 160.0, 160.0)}).outputs[0], 'Scale': 1.0, 'Detail': 2.0})
    tone = N(nt, 'ShaderNodeTexNoise', {'Vector': P, 'Scale': 2.2, 'Detail': 2.0})
    col = N(nt, 'ShaderNodeMix', {'Factor': late.outputs[0], 'A': srgb('#DDB57C'), 'B': srgb('#A9723C')}, data_type='RGBA')
    ringno = N(nt, 'ShaderNodeMath', {0: N(nt, 'ShaderNodeMath', {0: rad.outputs[0], 1: 72.0}, operation='MULTIPLY').outputs[0]}, operation='FLOOR')
    rtone = N(nt, 'ShaderNodeTexWhiteNoise', {'W': ringno.outputs[0]}, noise_dimensions='1D')
    rmul = N(nt, 'ShaderNodeMapRange', {'Value': rtone.outputs['Value'], 'To Min': 0.84, 'To Max': 1.1})
    col = N(nt, 'ShaderNodeVectorMath', {0: col.outputs['Result'], 'Scale': rmul.outputs[0]}, operation='SCALE')
    col = N(nt, 'ShaderNodeMix', {'Factor': 0.28, 'A': col.outputs['Vector'], 'B': fib.outputs['Color']}, data_type='RGBA', blend_type='SOFT_LIGHT')
    col = N(nt, 'ShaderNodeMix', {'Factor': 0.35, 'A': col.outputs['Result'], 'B': tone.outputs['Color']}, data_type='RGBA', blend_type='SOFT_LIGHT')
    # drying checks: thin dark cracks on a few radial planes, wandering along the length, fading toward the pith
    ang = N(nt, 'ShaderNodeMath', {0: pz.outputs[0], 1: py.outputs[0]}, operation='ARCTAN2')
    wn = N(nt, 'ShaderNodeTexNoise', {'Vector': N(nt, 'ShaderNodeMapping', {'Vector': P, 'Scale': (2.0, 1.0, 1.0)}).outputs[0], 'Scale': 1.3, 'Detail': 1.0})
    a2 = N(nt, 'ShaderNodeMath', {0: ang.outputs[0], 1: N(nt, 'ShaderNodeMath', {0: wn.outputs['Fac'], 1: 0.5}, operation='MULTIPLY').outputs[0]}, operation='ADD')
    sn = N(nt, 'ShaderNodeMath', {0: N(nt, 'ShaderNodeMath', {0: N(nt, 'ShaderNodeMath', {0: a2.outputs[0], 1: 2.5}, operation='MULTIPLY').outputs[0]}, operation='SINE').outputs[0]}, operation='ABSOLUTE')
    thin = N(nt, 'ShaderNodeMapRange', {'Value': sn.outputs[0], 'From Min': 0.0, 'From Max': 0.02, 'To Min': 1.0, 'To Max': 0.0})
    outer = N(nt, 'ShaderNodeMapRange', {'Value': rad.outputs[0], 'From Min': 0.07, 'From Max': 0.2})
    gate = N(nt, 'ShaderNodeMapRange', {'Value': wn.outputs['Fac'], 'From Min': 0.5, 'From Max': 0.6})
    crack = N(nt, 'ShaderNodeMath', {0: N(nt, 'ShaderNodeMath', {0: thin.outputs[0], 1: outer.outputs[0]}, operation='MULTIPLY').outputs[0], 1: gate.outputs[0]}, operation='MULTIPLY')
    col = N(nt, 'ShaderNodeMix', {'Factor': N(nt, 'ShaderNodeMath', {0: crack.outputs[0], 1: 0.0}, operation='MULTIPLY').outputs[0], 'A': col.outputs['Result'], 'B': srgb('#3E2814')}, data_type='RGBA')
    nrm = N(nt, 'ShaderNodeSeparateXYZ', {0: tc.outputs['Normal']})
    endf = N(nt, 'ShaderNodeMapRange', {'Value': N(nt, 'ShaderNodeMath', {0: nrm.outputs['X']}, operation='ABSOLUTE').outputs[0], 'From Min': 0.5, 'From Max': 0.9, 'To Min': 1.0, 'To Max': 0.66})
    sidef = N(nt, 'ShaderNodeMapRange', {'Value': N(nt, 'ShaderNodeMath', {0: nrm.outputs['Z']}, operation='ABSOLUTE').outputs[0], 'From Min': 0.3, 'From Max': 0.8, 'To Min': 0.86, 'To Max': 1.0})
    dk = N(nt, 'ShaderNodeMath', {0: endf.outputs[0], 1: sidef.outputs[0]}, operation='MULTIPLY')
    col = N(nt, 'ShaderNodeVectorMath', {0: col.outputs['Result'], 'Scale': dk.outputs[0]}, operation='SCALE')
    col = N(nt, 'ShaderNodeMix', {'Factor': 0.0, 'A': col.outputs['Vector'], 'B': col.outputs['Vector']}, data_type='RGBA')
    b = N(nt, 'ShaderNodeBsdfPrincipled', {'Base Color': col.outputs['Result'], 'Roughness': 0.68, 'Coat Weight': 0.0, 'Coat Roughness': 0.5})
    # relief: latewood stands a hair proud, fibres, broad hewn scallops along the length, checks cut in
    hew = N(nt, 'ShaderNodeTexVoronoi', {'Vector': N(nt, 'ShaderNodeMapping', {'Vector': P, 'Scale': (1.5, 5.5, 5.5)}).outputs[0], 'Scale': 3.0, 'Smoothness': 1.0}, feature='SMOOTH_F1')
    h = N(nt, 'ShaderNodeMath', {0: late.outputs[0], 1: 0.4}, operation='MULTIPLY')
    h = N(nt, 'ShaderNodeMath', {0: h.outputs[0], 1: fib.outputs['Fac']}, operation='ADD')
    h = N(nt, 'ShaderNodeMath', {0: h.outputs[0], 1: N(nt, 'ShaderNodeMath', {0: crack.outputs[0], 1: 0.0}, operation='MULTIPLY').outputs[0]}, operation='ADD')
    gouge = N(nt, 'ShaderNodeTexNoise', {'Vector': N(nt, 'ShaderNodeMapping', {'Vector': P, 'Scale': (0.9, 13.0, 13.0)}).outputs[0], 'Scale': 1.0, 'Detail': 2.0, 'Roughness': 0.55})
    b0 = N(nt, 'ShaderNodeBump', {'Height': gouge.outputs['Fac'], 'Strength': 0.7, 'Distance': 0.022})
    b1 = N(nt, 'ShaderNodeBump', {'Height': h.outputs[0], 'Strength': 0.3, 'Distance': 0.004, 'Normal': b0.outputs['Normal']})
    b2 = N(nt, 'ShaderNodeBump', {'Height': hew.outputs['Distance'], 'Strength': 0.85, 'Distance': 0.03, 'Normal': b1.outputs['Normal']})
    nt.links.new(b2.outputs['Normal'], b.inputs['Normal'])
    nt.links.new(b.outputs[0], out.inputs['Surface'])
    return m


def timber(name, poly, ang, centre, offset=None):
    """Extrude an outline into a beam whose local X runs along its length (so the wood's rings follow it)."""
    ca, sa = math.cos(-ang), math.sin(-ang)
    loc = [((x - centre[0]) * ca - (y - centre[1]) * sa, (x - centre[0]) * sa + (y - centre[1]) * ca) for x, y in poly]
    o = lib.prism(name, loc, 0.0, TH, spruce('spruce_' + name, offset), 'z', 0)
    o.rotation_euler = (0, 0, ang); o.location = (centre[0], centre[1], 0.0)
    return o


def build(res, spp):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    S = bpy.context.scene
    up, bar = outlines()
    U = timber('upright', up, math.pi / 2, (-0.275, 0.0))
    B = timber('bar', bar, BAR_ANG, (0.16, -0.12))
    # the lafted part: a tongue on the bar's nose (lower half) and the pocket it enters in the upright. From straight above it lies
    # in the shadow of the gap, so the mark is untouched; from the side it is real joinery.
    k = 1 / 446.0
    def pt(sx, sy): return ((sx - 223.0) * k, (199.5 - sy) * k)
    x0, y0 = pt(70, 293); x1, y1 = pt(150, 250)
    tongue = lib.box('tongue', (x0, y0, 0.0), (x1, y1, TH * 0.3), None, 0)
    pocket = lib.box('pocket', (x0 - 0.006, y0 - 0.006, -0.01), (pt(110, 0)[0], y1 + 0.006, TH * 0.3 + 0.006), None, 0)
    for c in (tongue, pocket):
        c.hide_render = True; c.hide_viewport = True
    mu = B.modifiers.new('tongue', 'BOOLEAN'); mu.object = tongue; mu.operation = 'UNION'; mu.solver = 'EXACT'
    mc = U.modifiers.new('pocket', 'BOOLEAN'); mc.object = pocket; mc.operation = 'DIFFERENCE'; mc.solver = 'EXACT'
    bpy.context.view_layer.update()
    tongue.parent = B; tongue.matrix_parent_inverse = B.matrix_world.inverted()
    for o in (U, B):
        md = o.modifiers.new('bev', 'BEVEL'); md.width = 0.009; md.segments = 2; md.limit_method = 'ANGLE'; md.angle_limit = math.radians(40); md.harden_normals = True
    bpy.ops.mesh.primitive_plane_add(size=40, location=(0, 0, 0)); g = bpy.context.object; g.is_shadow_catcher = True
    w = D.worlds.new('w'); S.world = w; w.use_nodes = True
    w.node_tree.nodes['Background'].inputs[0].default_value = srgb('#F3EADB'); w.node_tree.nodes['Background'].inputs[1].default_value = 0.7
    sd = D.lights.new('sun', 'SUN'); sd.energy = 3.6; sd.angle = math.radians(9); sd.color = srgb('#FFDDB0')[:3]
    so = D.objects.new('sun', sd); S.collection.objects.link(so); so.name = 'sun'
    el, az = math.radians(27), math.radians(142)                      # warm low sun from the upper left
    d = -Vector((math.cos(az) * math.cos(el), math.sin(az) * math.cos(el), math.sin(el)))
    so.rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()
    cd = D.cameras.new('cam'); co = D.objects.new('cam', cd); S.collection.objects.link(co); S.camera = co
    cd.lens = 135; cd.sensor_width = 36; cd.clip_end = 100
    S.render.engine = 'CYCLES'; c = S.cycles
    c.samples = spp; c.use_adaptive_sampling = True; c.adaptive_threshold = 0.01
    c.use_denoising = True; c.denoiser = 'OPENIMAGEDENOISE'; c.max_bounces = 6
    dev = os.environ.get('LAFTLY_DEV', 'CPU')          # CPU, or a graphics-card type: OPTIX CUDA HIP ONEAPI (same switch as the story renderer)
    if dev != 'CPU':
        pr = bpy.context.preferences.addons['cycles'].preferences
        pr.compute_device_type = dev; pr.refresh_devices()
        for d_ in pr.devices: d_.use = d_.type == dev
        if not any(d_.use for d_ in pr.devices): raise SystemExit('no ' + dev + ' card found')
        c.device = 'GPU'
        print('CARD', [d_.name for d_ in pr.devices if d_.use], flush=True)
        try: c.denoising_use_gpu = False
        except Exception as e: print('denoise pref', e)
    S.render.use_persistent_data = dev == 'CPU'
    S.render.film_transparent = True; S.render.resolution_x, S.render.resolution_y = res; S.render.resolution_percentage = 100
    S.render.image_settings.file_format = 'PNG'; S.render.image_settings.color_mode = 'RGBA'
    S.view_settings.view_transform = 'AgX'
    try: S.view_settings.look = 'AgX - Medium High Contrast'
    except Exception: pass
    S.view_settings.exposure = -0.4
    return S, (U, B, co, tongue)


def ease(t, a=0.0, b=1.0):
    t = min(1.0, max(0.0, (t - a) / (b - a))); return t * t * t * (t * (6 * t - 15) + 10)


def pose(objs, u, res):
    """u = 0: a low three-quarter view of the bar about to enter the corner. u = 1: locked, seen from straight above = the mark.
    The bar slides home along its own length while the camera rises."""
    U, B, co, tongue = objs
    k = 1.0 - ease(u, 0.08, 0.72)
    B.location = (0.16 + 0.36 * math.cos(BAR_ANG) * k, -0.12 + 0.36 * math.sin(BAR_ANG) * k, 0.0)
    tongue.scale = (1, 1, max(0.02, 1.0 - ease(u, 0.74, 0.93)))
    B.modifiers['tongue'].show_render = u < 0.93; B.modifiers['tongue'].show_viewport = u < 0.93      # once it is home the tongue sinks out of sight: from above the gap is open, as in the logo
    cd = co.data
    fw = FRAME_W; fh = fw * res[1] / res[0]
    Dist = cd.lens / cd.sensor_width * fw + TH          # at the end the top faces fill the frame exactly as the mark should
    tgt = Vector((-(0.503 - 0.5) * fw, (0.4805 - 0.5) * fh, TH))
    r = ease(u, 0.0, 1.0)
    el = math.radians(24 + (90 - 24) * r); az = math.radians(-34 * (1 - r))
    # early frames look at the middle of the timbers' height and sit a little further back so the long shadows stay in frame
    tgt = tgt + Vector((0.2, -0.03, -TH * 0.55)) * (1 - r)
    dist = Dist * (1 - 0.04 * (1 - r))
    pos = tgt + dist * Vector((math.sin(az) * math.cos(el), -math.cos(az) * math.cos(el), math.sin(el)))
    f = (tgt - pos).normalized(); right = Vector((math.cos(az), math.sin(az), 0.0)); up = right.cross(f)
    from mathutils import Matrix
    co.matrix_world = Matrix((right, up, -f)).transposed().to_4x4(); co.location = pos
    if r >= 0.999:
        co.location = (tgt.x, tgt.y, TH + (Dist - TH)); 
    # the light lifts a little as the camera does: raking across the hewn faces at the start, a tighter shadow under the finished mark
    sel, saz = math.radians(27 + 21 * r), math.radians(142)
    sdir = -Vector((math.cos(saz) * math.cos(sel), math.sin(saz) * math.cos(sel), math.sin(sel)))
    D.objects['sun'].rotation_euler = sdir.to_track_quat('-Z', 'Y').to_euler()
    cd.dof.use_dof = r < 0.97
    cd.dof.focus_distance = dist; cd.dof.aperture_fstop = 2.0 + 30.0 * r


def flatten(png):
    import numpy as np
    from PIL import Image
    a = np.asarray(Image.open(png).convert('RGBA')).astype(np.float32) / 255
    pg = np.array(PAGE, np.float32) / 255
    al = a[..., 3:4]
    al = np.where(al < 0.985, al * 0.62, al)           # the ground shadow only: lighter, so it reads as a contact shadow with a soft falloff
    rgb = a[..., :3] * al + pg * (1 - al)
    Image.fromarray((rgb * 255 + 0.5).astype('uint8')).save(png.replace('.png', '_page.png'))


def render(S, out):
    S.render.filepath = os.path.abspath(out)
    try:
        bpy.ops.render.render(write_still=True)
    except RuntimeError as e:
        if 'memory' not in str(e) or os.environ.get('LAFTLY_DEV', 'CPU') == 'CPU': raise
        k = int(os.environ.get('LAFTLY_RETRY', '0')) + 1          # same handling as the story renderer: start afresh; third time, use the processor
        os.environ['LAFTLY_RETRY'] = str(k)
        if k >= 3: os.environ['LAFTLY_DEV'] = 'CPU'
        print('CARD FULL, starting again', k, os.environ['LAFTLY_DEV'], flush=True)
        os.execv(sys.executable, [sys.executable, '-u'] + sys.argv)
    os.environ['LAFTLY_RETRY'] = '0'
    flatten(os.path.abspath(out))


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--seq', type=int, default=N_POS); ap.add_argument('--only', default='', help='positions to draw, e.g. 0,19')
    ap.add_argument('--out', default='../stills/raw/timbers_%02d.png'); ap.add_argument('--res', default='1600x1440'); ap.add_argument('--spp', type=int, default=96)
    a = ap.parse_args(sys.argv[1:])
    res = tuple(int(x) for x in a.res.split('x'))
    S, objs = build(res, a.spp)
    want = [int(x) for x in a.only.split(',')] if a.only else list(range(a.seq))
    for i in want:
        out = a.out % i
        if os.path.exists(os.path.abspath(out).replace('.png', '_page.png')):
            continue                                   # resumable
        pose(objs, i / (a.seq - 1), res)
        render(S, out)
        print('rendered', out, flush=True)
