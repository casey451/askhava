"""The film's ending: two hewn timbers are set down, one is driven home into the other, the camera rises until they are the Laftly mark.

  python3 ending.py                         # final: 1200x800, 96 samples, frames 0..129 -> frames/e_0000.png (+ e_0000_page.png)
  LAFTLY_DEV=OPTIX python3 ending.py        # on a graphics card (same switch and memory handling as timbers.py and stage.py)
  python3 ending.py --rough                 # 480x320, 16 samples, every 2nd frame -> rough/
  options: --res 1200x800 --spp 96 --step 1 --only 0,26,58 --out DIR --from 0 --to 129      (resumable: finished frames are skipped)
  LAFTLY_SRC=/path/to/laftly-video/src      # where timbers.py, lib.py and marks.py live, if they are not beside this file

It builds nothing of its own: wood, joint, light and render settings are timbers.build(). Only the choreography is new.
30 frames a second. Frame numbers below are the ending's own (frame 0 = first frame after the home has begun to leave).

   0- 26  the upright is lowered (a little tilted), drops the last 4 cm, lands at 26
  30- 58  the bar is lowered beside it, lands at 58
  56-129  the camera rises (locked until the bar is nearly down, so both landings are seen from a still camera) from the low three-quarter view to straight above
  64-112  the bar is driven home along its own length; closed at 112
 129      straight above, locked: the mark. Centred in the 3:2 frame, 50% of its width.
Everything after 129 (colour, word, slogan) and the dust is done flat in ending_post.py."""
import sys, os, math, argparse
HERE = os.path.dirname(os.path.abspath(__file__))
for p in (os.environ.get('LAFTLY_SRC', ''), HERE, os.path.join(HERE, '..', 'hero4', 'src'), os.path.join(HERE, '..', 'src')):
    if p and os.path.exists(os.path.join(p, 'timbers.py')):
        sys.path.insert(0, os.path.abspath(p)); break
import bpy
from mathutils import Vector, Matrix
import timbers as T

LAST = 129
LAND_U, LAND_B, CLOSED = 26, 58, 112
APART = 0.40                       # metres the bar waits from home, along its own length
FH = T.FRAME_W * 0.9               # frame height in metres: the same as the 1600x1440 stills, so the wood is the same size on screen


def ease(t, a=0.0, b=1.0):
    return T.ease(t, a, b)


def lower(f, f0, f1, h):
    """Height above the ground: lowered steadily on the rope to 4 cm, then let go for the last 4 frames."""
    if f >= f1: return 0.0
    hang = f1 - 4
    if f <= hang:
        t = max(0.0, (f - f0) / (hang - f0))
        return 0.04 + (h - 0.04) * (1 - t) ** 1.6
    t = (f - hang) / 4.0
    return 0.04 * (1 - t * t)


def pose(objs, f, res):
    U, B, co, tongue = objs
    # the upright
    zu = lower(f, -14, LAND_U, 0.62)                         # it is already on its way down when the picture arrives
    U.location.z = zu
    U.rotation_euler = (0.0, math.radians(-2.2) * min(1.0, zu / 0.2), math.pi / 2)
    # the bar
    zb = lower(f, 30, LAND_B, 1.05)
    k = 1.0 - ease(f, 64, CLOSED)
    B.location = (0.16 + APART * math.cos(T.BAR_ANG) * k, -0.12 + APART * math.sin(T.BAR_ANG) * k, zb)
    B.rotation_euler = (math.radians(1.8) * min(1.0, zb / 0.25), 0.0, T.BAR_ANG)
    B.hide_render = f < 30
    tongue.scale = (1, 1, max(0.02, 1.0 - ease(f, CLOSED + 1, LAST - 4)))
    B.modifiers['tongue'].show_render = f < LAST - 4
    # the camera
    cd = co.data
    fh = FH; fw = fh * res[0] / res[1]
    Dist = cd.lens / cd.sensor_width * fw + T.TH
    r = ease(f, 56, LAST)
    tgt = Vector((0.0, 0.0, T.TH)) + Vector((0.07, -0.02, -T.TH * 0.55)) * (1 - r)
    el = math.radians(24 + (90 - 24) * r); az = math.radians(-34 * (1 - r))
    dist = Dist * (1 + 0.06 * (1 - r))
    pos = tgt + dist * Vector((math.sin(az) * math.cos(el), -math.cos(az) * math.cos(el), math.sin(el)))
    fwd = (tgt - pos).normalized(); right = Vector((math.cos(az), math.sin(az), 0.0)); up = right.cross(fwd)
    co.matrix_world = Matrix((right, up, -fwd)).transposed().to_4x4(); co.location = pos
    if r >= 0.999: co.location = (tgt.x, tgt.y, Dist)
    sel, saz = math.radians(27 + 21 * r), math.radians(142)
    sdir = -Vector((math.cos(saz) * math.cos(sel), math.sin(saz) * math.cos(sel), math.sin(sel)))
    bpy.data.objects['sun'].rotation_euler = sdir.to_track_quat('-Z', 'Y').to_euler()
    cd.dof.use_dof = r < 0.97
    cd.dof.focus_distance = dist; cd.dof.aperture_fstop = 2.8 + 30.0 * r


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--rough', action='store_true'); ap.add_argument('--res', default=''); ap.add_argument('--spp', type=int, default=0)
    ap.add_argument('--step', type=int, default=0); ap.add_argument('--only', default=''); ap.add_argument('--out', default='')
    ap.add_argument('--from', dest='f0', type=int, default=0); ap.add_argument('--to', dest='f1', type=int, default=LAST)
    a = ap.parse_args(sys.argv[1:])
    res = tuple(int(x) for x in (a.res or ('480x320' if a.rough else '1200x800')).split('x'))
    spp = a.spp or (16 if a.rough else 96)
    step = a.step or (2 if a.rough else 1)
    out = os.path.join(HERE, a.out or ('rough' if a.rough else 'frames'))
    os.makedirs(out, exist_ok=True)
    S, objs = T.build(res, spp)
    if a.rough: S.cycles.adaptive_threshold = 0.05
    pk = bpy.data.objects['pocket']; U = objs[0]
    bpy.context.view_layer.update()
    pk.parent = U; pk.matrix_parent_inverse = U.matrix_world.inverted()        # the pocket travels with the upright while it is lowered
    want = [int(x) for x in a.only.split(',')] if a.only else sorted(set(list(range(a.f0, a.f1 + 1, step)) + [LAND_U, LAND_B, CLOSED, LAST]))
    for f in want:
        png = os.path.join(out, 'e_%04d.png' % f)
        if os.path.exists(png.replace('.png', '_page.png')): continue
        pose(objs, f, res)
        T.render(S, png)
        print('rendered', f, flush=True)
