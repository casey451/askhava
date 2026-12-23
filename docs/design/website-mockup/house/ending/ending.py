"""The film's ending: two hewn timbers are set down and joined at a corner. Seen from above they are the L of "Laftly".

  python3 ending.py                         # final: 1200x800, 96 samples, frames 0..124 -> frames/e_0000.png (+ e_0000_page.png)
  LAFTLY_DEV=OPTIX python3 ending.py        # on a graphics card (same switch and memory handling as timbers.py and stage.py)
  python3 ending.py --rough                 # 480x320, 16 samples, every 2nd frame -> rough/
  options: --res 1200x800 --spp 96 --step 1 --only 0,26,56 --out DIR --from 0 --to 124 --crop x0,y0,x1,y1 (fractions; test one part at full size)
  LAFTLY_SRC=/path/to/laftly-video/src      # where timbers.py, lib.py and marks.py live, if they are not beside this file

Wood, light and render settings are timbers.build(), untouched; its two mark timbers are taken out and two new ones are cut to the
outline of the brand's own letter L (the L of the wordmark in logo/svg: 44.2 x 70 units), split at the corner by a stepped seam.
From straight above the top faces are that letter exactly, at the place and size it has in the word, so "aftly" can be set beside it flat.
30 frames a second. Frame 0 = first frame after the home has begun to leave.

   0- 26  the stem is lowered (a little tilted), let go for the last 4 cm, lands at 26
  30- 56  the foot is lowered to the right of its place, lands at 56
  54-124  the camera rises from a close low view to straight above and draws back to the size of the word
  62-106  the foot is driven home into the stem's corner; closed at 106
 124      straight above: a wooden L, on the baseline of a word that is not there yet.
Everything after 124 (the letters, the slogan), the pan and the dust are flat work in ending_post.py."""
import sys, os, math, argparse
HERE = os.path.dirname(os.path.abspath(__file__))
for p in (os.environ.get('LAFTLY_SRC', ''), HERE, os.path.join(HERE, '..', 'hero4', 'src'), os.path.join(HERE, '..', 'src')):
    if p and os.path.exists(os.path.join(p, 'timbers.py')):
        sys.path.insert(0, os.path.abspath(p)); break
import bpy
from mathutils import Vector, Matrix
import timbers as T

LAST = 124
LAND_S, LAND_F, CLOSED = 26, 56, 106
APART = 0.46                        # metres the foot waits to the right of home
TH = 0.17                           # timber depth; the L is 1 m tall
# the layout shared with ending_post.py --------------------------------------------------------------------------------
WORD_W = 0.64                       # the word "Laftly" (255.5 units, L's left edge to y's right edge) as a share of frame width
CAP_Y = 0.45                        # centre of the capital's height, as a share of frame height from the top
UNIT = 1.0 / 70.0                   # metres per unit of the wordmark's drawing (cap height 70)
L_X, L_Y = 29.0, 35.0               # the L's centre in wordmark units (x 6.9..51.1, y 0..70 up from the baseline) = world origin
WORD_CX = (6.9 + 262.4) / 2
STEM = [(6.9, 0), (6.9, 70), (20.4, 70), (20.4, 7.2), (13.2, 3.6), (13.2, 0)]
FOOT = [(51.1, 10.5), (20.4, 10.5), (20.4, 7.2), (13.2, 3.6), (13.2, 0), (51.1, 0)]


def ease(t, a=0.0, b=1.0):
    return T.ease(t, a, b)


def frame_w():
    return 255.5 * UNIT / WORD_W    # metres across the frame at the end


def lower(f, f0, f1, h):
    """Height above the ground: lowered steadily on the rope to 4 cm, then let go for the last 4 frames."""
    if f >= f1: return 0.0
    hang = f1 - 4
    if f <= hang:
        t = max(0.0, (f - f0) / (hang - f0))
        return 0.04 + (h - 0.04) * (1 - t) ** 1.6
    t = (f - hang) / 4.0
    return 0.04 * (1 - t * t)


def build(res, spp):
    T.TH = TH
    S, (U, B, co, tongue) = T.build(res, spp)
    for o in (U, B, tongue, bpy.data.objects.get('pocket')):
        if o: bpy.data.objects.remove(o, do_unlink=True)
    w = lambda poly: [((x - L_X) * UNIT, (y - L_Y) * UNIT) for x, y in poly]
    def tim(name, poly, ang, c, off):
        try: return T.timber(name, w(poly), ang, w([c])[0], off)
        except TypeError: return T.timber(name, w(poly), ang, w([c])[0])          # the kit's older timbers.py: both logs from one stretch of tree
    st = tim('stem', STEM, math.pi / 2, (13.65, 35.0), (0.0, 0.0, 0.0))
    ft = tim('foot', FOOT, 0.0, (32.0, 5.25), (3.7, 0.31, 0.0))
    for o in (st, ft):
        md = o.modifiers.new('bev', 'BEVEL'); md.width = 0.006; md.segments = 2; md.limit_method = 'ANGLE'; md.angle_limit = math.radians(40); md.harden_normals = True
    return S, (st, ft, co)


def pose(objs, f, res):
    st, ft, co = objs
    zs = lower(f, -14, LAND_S, 0.5)                          # already on its way down when the picture arrives
    st.location.z = zs
    st.rotation_euler = (0.0, math.radians(-1.6) * min(1.0, zs / 0.2), math.pi / 2)
    zf = lower(f, 30, LAND_F, 0.9)
    k = 1.0 - ease(f, 62, CLOSED)
    ft.location = ((32.0 - L_X) * UNIT + APART * k, (5.25 - L_Y) * UNIT, zf)
    ft.rotation_euler = (math.radians(2.0) * min(1.0, zf / 0.25), 0.0, 0.0)
    ft.hide_render = f < 30
    cd = co.data
    fw = frame_w(); fh = fw * res[1] / res[0]
    Dist = cd.lens / cd.sensor_width * fw + TH
    r = ease(f, 54, LAST)
    end = Vector(((WORD_CX - L_X) * UNIT, -(0.5 - CAP_Y) * fh, TH))          # what the frame's centre looks at when the word is whole
    start = Vector((0.13, -0.33, TH * 0.45))                                   # the corner being built
    tgt = start.lerp(end, r)
    el = math.radians(24 + (90 - 24) * r); az = math.radians(-34 * (1 - r))
    dist = Dist * (0.33 + 0.67 * ease(f, 54, LAST - 6))
    pos = tgt + dist * Vector((math.sin(az) * math.cos(el), -math.cos(az) * math.cos(el), math.sin(el)))
    fwd = (tgt - pos).normalized(); right = Vector((math.cos(az), math.sin(az), 0.0)); up = right.cross(fwd)
    co.matrix_world = Matrix((right, up, -fwd)).transposed().to_4x4(); co.location = pos
    if r >= 0.999: co.location = (end.x, end.y, Dist)
    sel, saz = math.radians(27 + 45 * r), math.radians(142)                   # the sun climbs with the camera: a short, snug shadow under the letter
    sdir = -Vector((math.cos(saz) * math.cos(sel), math.sin(saz) * math.cos(sel), math.sin(sel)))
    bpy.data.objects['sun'].rotation_euler = sdir.to_track_quat('-Z', 'Y').to_euler()
    cd.dof.use_dof = r < 0.97
    cd.dof.focus_distance = dist; cd.dof.aperture_fstop = 4.0 + 30.0 * r


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--rough', action='store_true'); ap.add_argument('--res', default=''); ap.add_argument('--spp', type=int, default=0)
    ap.add_argument('--step', type=int, default=0); ap.add_argument('--only', default=''); ap.add_argument('--out', default='')
    ap.add_argument('--from', dest='f0', type=int, default=0); ap.add_argument('--to', dest='f1', type=int, default=LAST)
    ap.add_argument('--crop', default='')
    a = ap.parse_args(sys.argv[1:])
    res = tuple(int(x) for x in (a.res or ('480x320' if a.rough else '1200x800')).split('x'))
    spp = a.spp or (16 if a.rough else 96)
    step = a.step or (2 if a.rough else 1)
    out = os.path.join(HERE, a.out or ('rough' if a.rough else 'frames'))
    os.makedirs(out, exist_ok=True)
    S, objs = build(res, spp)
    if a.rough: S.cycles.adaptive_threshold = 0.05
    if a.crop:
        x0, y0, x1, y1 = (float(v) for v in a.crop.split(','))
        S.render.use_border = True; S.render.use_crop_to_border = True
        S.render.border_min_x, S.render.border_max_x, S.render.border_min_y, S.render.border_max_y = x0, x1, 1 - y1, 1 - y0
    want = [int(x) for x in a.only.split(',')] if a.only else sorted(set(list(range(a.f0, a.f1 + 1, step)) + [LAND_S, LAND_F, CLOSED, LAST]))
    for f in want:
        png = os.path.join(out, 'e_%04d.png' % f)
        if os.path.exists(png.replace('.png', '_page.png')): continue
        pose(objs, f, res)
        T.render(S, png)
        print('rendered', f, flush=True)
