"""Put the AC dial's colours the right way round (red = hot, on the side the needle sits when the unit is dead) in frames that
are already drawn, without redrawing them. Run AFTER all frames exist; safe to re-run and to run while frames still arrive.

  python3 dialfix.py --count                         # how many frames show the dial
  python3 dialfix.py                                 # patch every finished story frame that shows it
  python3 dialfix.py --clips 11_fix_ac --frames 0,16,34,54
  python3 dialfix.py --proof --clips 11_fix_ac --frames 28          # no swap: re-render the box and compare with the frame
  python3 dialfix.py --stills                        # the wide stills listed in STILLS

How: for each frame the scene is posed exactly as story.py poses it, and only a small border box round the dial is rendered,
twice with the same seed: once as drawn (A) and once with the green and red arcs swapped (B). The frame gets
frame + (B - A) inside a feathered box. Same seed means A and B are identical except on the arcs, so nothing else can change,
and the frame's own bloom, haze and soft edge are kept. The original goes to ../frames_story_predial/ (that copy is the marker).
The swap lives only in this script; house.py is untouched until every frame is patched (then apply ../wip/dial_swap.md)."""
import bpy, sys, os, math, time, argparse, shutil, glob
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image
from mathutils import Vector
import stage, story, house, lib
from stage import R

HERE = os.path.dirname(os.path.abspath(__file__))
FR = os.path.join(HERE, '..', 'frames_story'); KEEP = os.path.join(HERE, '..', 'frames_story_predial'); DONE = os.path.join(HERE, '..', 'wip', 'dial_done')
DIAL = (house.MX1 + 0.05, 1.12, 1.95); RAD = 0.24
GREEN, RED = 'th#245849', 'th#B8402E'
STILLS = [('hero', 'wrong', 'home_wrong'), ('hero', 'pristine', 'hero'), ('dusk', 'dusk', 'dusk'), ('lamps', 'broken', 'lamps_broken'), ('lamps', 'fixed', 'lamps_fixed')]


def swap(on):
    g, r = lib.srgb('#245849'), lib.srgb('#B8402E')
    lib.bsdf(lib.MATS[GREEN]).inputs['Base Color'].default_value = r if on else g
    lib.bsdf(lib.MATS[RED]).inputs['Base Color'].default_value = g if on else r


def box(res, extra=0.0):
    """Border (x0,y0,x1,y1 as fractions, y down) round the dial, or None when it is out of frame."""
    xs, ys = [], []
    for dx in (-0.06, 0.08):
        for dy in (-RAD, RAD):
            for dz in (-RAD, RAD):
                px, py = stage.screen_pt((DIAL[0] + dx, DIAL[1] + dy, DIAL[2] + dz)); xs.append(px / res[0]); ys.append(py / res[1])
    pad = 0.022 + extra                       # depth-of-field and motion-blur margin
    b = (min(xs) - pad, min(ys) - pad, max(xs) + pad, max(ys) + pad)
    if b[2] < 0.0 or b[0] > 1.0 or b[3] < 0.0 or b[1] > 1.0:
        return None
    return (max(0.0, b[0]), max(0.0, b[1]), min(1.0, b[2]), min(1.0, b[3]))


def render_box(tmp, res, spp, bd):
    S = stage.S
    S.render.resolution_x, S.render.resolution_y = res; S.render.resolution_percentage = 100
    S.render.use_border = True; S.render.use_crop_to_border = False
    S.render.border_min_x, S.render.border_max_x = bd[0], bd[2]
    S.render.border_min_y, S.render.border_max_y = 1 - bd[3], 1 - bd[1]
    stage.render(tmp, res, spp, seed=0)
    S.render.use_border = False
    return stage.over_page(tmp)


def warped(rgb, hz):
    if not hz or hz[3] <= 0.001:
        return rgb
    im = stage.haze(Image.fromarray(np.clip(rgb * 255 + 0.5, 0, 255).astype('uint8'), 'RGB'), *hz)
    return np.asarray(im).astype(np.float32) / 255.0


def patch(path, keep, res, spp, hz, proof, tmp):
    """Pose must already be set. Returns (status, seconds, stats)."""
    t0 = time.time()
    bd = box(res)
    if bd is None:
        return 'out of frame', 0.0, None
    orig = np.asarray(Image.open(path).convert('RGB')).astype(np.float32) / 255.0
    H, W = orig.shape[:2]
    swap(False); A = warped(render_box(tmp, res, spp, bd), hz)
    x0, y0, x1, y1 = int(bd[0] * W), int(bd[1] * H), int(math.ceil(bd[2] * W)), int(math.ceil(bd[3] * H))
    yy, xx = np.mgrid[0:H, 0:W]
    dist = np.minimum(np.minimum(xx - x0, x1 - 1 - xx), np.minimum(yy - y0, y1 - 1 - yy)).astype(np.float32)
    m = np.clip((dist - 3) / max(5, W // 200), 0, 1)[..., None]
    fe = stage.feather(W, H)[..., None]
    if proof:      # how close is a fresh, unswapped render of the box to the finished frame? (the frame also has bloom: expect a level or two)
        pg = np.array(stage.PAGE, np.float32) / 255.0
        Af = A * fe + pg * (1 - fe)
        d = np.abs(Af - orig)[y0 + 8:y1 - 8, x0 + 8:x1 - 8] * 255
        return 'proof', time.time() - t0, dict(box=(x0, y0, x1, y1), max=float(d.max()), mean=float(d.mean()), p99=float(np.percentile(d, 99)))
    swap(True); B = warped(render_box(tmp, res, spp, bd), hz); swap(False)
    diff = (B - A) * m * fe
    if np.abs(diff).max() * 255 < 1.5:
        return 'hidden', time.time() - t0, None
    os.makedirs(os.path.dirname(keep), exist_ok=True)
    if not os.path.exists(keep):
        shutil.copy2(path, keep)
    out = np.clip((orig + diff) * 255 + 0.5, 0, 255).astype('uint8')
    Image.fromarray(out, 'RGB').save(path + '.tmp.png'); os.replace(path + '.tmp.png', path)
    return 'patched', time.time() - t0, dict(box=(x0, y0, x1, y1), changed=int((np.abs(diff).max(axis=2) * 255 > 1.5).sum()))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--clips', default=''); ap.add_argument('--frames', default=''); ap.add_argument('--spp', type=int, default=28)
    ap.add_argument('--proof', action='store_true'); ap.add_argument('--count', action='store_true'); ap.add_argument('--stills', action='store_true')
    a = ap.parse_args(sys.argv[1:])
    stage.build()
    os.makedirs(DONE, exist_ok=True)
    tmp = os.path.join(HERE, '..', 'wip', '_dial_tmp.png')
    want = a.clips.split(',') if a.clips else [c[0] for c in story.CLIPS]
    only = [int(x) for x in a.frames.split(',')] if a.frames else None
    n_vis = n_done = 0; secs = []
    if a.stills:
        for view, state, name in STILLS:
            for suf in ('_page',):
                path = os.path.join(HERE, '..', 'stills', 'raw', name + suf + '.png')
                mark = os.path.join(DONE, 'still_' + name)
                if not os.path.exists(path) or os.path.exists(mark):
                    continue
                res = Image.open(path).size
                v = dict(stage.VIEWS[view]); stage.set_cam(v)
                st = stage.PAIR(view, state) if state in ('broken', 'fixed') else stage.NAMED[state]
                stage.set_state(st)
                hz = None
                if st.get('haze', 0) > 0.01:
                    px, py = stage.screen_pt(R['ac_center']); hz = (px, py, res[0] * 0.03 * 68.0 / (R['cam'].location - Vector(R['ac_center'])).length, 1.0, 0.2)
                status, dt, info = patch(path, os.path.join(KEEP, 'stills', name + suf + '.png'), res, 44, hz, a.proof, tmp)
                print('still', name, status, '%.0fs' % dt, info, flush=True)
                if status != 'proof':
                    open(mark, 'w').write(status)
        return
    for name, n, cam, loop in story.CLIPS:
        if name not in want:
            continue
        files = sorted(glob.glob(os.path.join(FR, name, '[0-9]*.png')))
        for f in files:
            i = int(os.path.basename(f)[:4])
            if only is not None and i not in only:
                continue
            mark = os.path.join(DONE, '%s_%04d' % (name, i))
            if os.path.exists(mark) and not a.proof:
                continue
            if time.time() - os.path.getmtime(f) < 90:          # still being written by a render
                continue
            res = Image.open(f).size
            st = story.pose(name, i, n, cam)
            stage.S.render.resolution_x, stage.S.render.resolution_y = res
            if a.count:
                n_vis += 1 if box(res) else 0
                continue
            status, dt, info = patch(f, os.path.join(KEEP, name, os.path.basename(f)), res, a.spp, story.hz_of(st, cam, res), a.proof, tmp)
            if status in ('patched', 'proof'):
                secs.append(dt)
            if status != 'proof':
                open(mark, 'w').write(status)
            n_done += 1
            print(name, i, status, '%.1fs' % dt, info, flush=True)
    if a.count:
        print('frames on disk that have the dial inside the frame:', n_vis)
    elif secs:
        print('frames handled %d, mean %.1f s per patched frame' % (n_done, sum(secs) / len(secs)))


if __name__ == '__main__':
    main()
