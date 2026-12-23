"""Phase B: every clip of the hero, frame by frame, resumable.

  python3 anim.py --clips heater:in,heater:break           # named clips
  python3 anim.py --all                                    # everything (skips frames already on disk)
  python3 anim.py --all --res 800x640 --spp 28 --dry       # print the frame plan only

Per scene:  in (camera only, home -> scene)  ->  break (goes wrong, still camera)  ->  loopB (broken, loops)
            ->  fix (put right)  ->  loopF (only where something keeps moving: fan, ac)  ->  out = `in` reversed (made by encode.py).
Still-camera clips render one full plate, then only the rectangle that changes (render border), so loops cost little
and nothing outside the action can shimmer: the pixels are literally the same from frame to frame.
Frames land in ../frames/<scene>/<clip>/NNNN.png, already composited on the page colour."""
import bpy, sys, os, math, time, argparse
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image
import stage
from stage import R, VIEWS, HOME

FPS = 30
FAN_STEP = math.radians(26)      # 5 blades: 36 frames x 26 deg = 13 blade periods -> loop closes
AC_STEP = math.radians(50)       # 4 blades: 36 frames x 50 deg = 20 blade periods
WAVE = 36                        # curtain wave period (frames)
N_IN = 45                        # 1.5 s turn-in
CLIPS = {  # frames per clip (the last frame of one clip is the first frame of the next, so N+1 images are rendered)
    'heater': dict(brk=24, loopB=30, fix=40, loopF=0),
    'garage': dict(brk=30, loopB=30, fix=45, loopF=0),
    'fan':    dict(brk=30, loopB=36, fix=42, loopF=36),
    'lamps':  dict(brk=24, loopB=30, fix=36, loopF=0),
    'ac':     dict(brk=30, loopB=36, fix=36, loopF=36),
    'gate':   dict(brk=24, loopB=30, fix=36, loopF=0),
}
# world-space boxes that contain everything that changes in a still-camera clip (projected to a render border)
BOXES = {
    'heater': ((0.1, -0.1, 0.1), (1.9, 4.1, 1.75)),
    'garage': ((-4.4, -5.6, 0.0), (-0.6, 0.6, 2.75)),
    'fan':    ((1.4, 0.4, 3.2), (7.2, 4.1, 7.3)),
    'lamps':  ((5.0, -1.6, 0.0), (8.6, 4.1, 2.95)),
    'ac':     ((8.6, 0.15, 0.0), (9.95, 1.45, 2.3)),
    'gate':   ((5.2, -7.3, 0.0), (7.1, -6.0, 1.25)),
}


def ss(t):
    """smootherstep: zero velocity and acceleration at both ends -> cameras ease, never jump."""
    t = min(1.0, max(0.0, t))
    return t * t * t * (t * (6 * t - 15) + 10)


def seg(t, a, b):
    return ss((t - a) / (b - a))


def lerp(a, b, t):
    return a + (b - a) * t


def view_at(scene, t):
    a, b = VIEWS['hero'], VIEWS[scene]
    k = ss(t)
    v = dict(t=tuple(lerp(a['t'][i], b['t'][i], k) for i in range(3)), az=lerp(a['az'], b['az'], k), el=lerp(a['el'], b['el'], k),
             d=math.exp(lerp(math.log(a['d']), math.log(b['d']), k)), lens=lerp(a['lens'], b['lens'], k),
             f=math.exp(lerp(math.log(a['f']), math.log(b['f']), k)), fo=lerp(a.get('fo', 0.0), b.get('fo', 0.0), k))
    return v


def fixed_state(scene):
    return dict(stage.FIXED.get(scene, {}))


def ramp_angle(n, step, end_mod, period, up=True):
    """Angles for a fan spinning up (or down) over n frames, ending (or starting) at end_mod modulo the blade period,
    with the final (initial) speed = step per frame, so it joins the steady loop without a tick."""
    sp = [step * ss(i / n) if up else step * (1 - ss(i / n)) for i in range(n + 1)]
    ang = [0.0]
    for i in range(n):
        ang.append(ang[-1] + 0.5 * (sp[i] + sp[i + 1]))
    if up:
        off = end_mod - ang[-1]
    else:
        off = end_mod - ang[0]
    return [a + off for a in ang], sp


def state_at(scene, clip, i, n):
    """State dict for frame i of n in `clip` of `scene`. Every clip starts exactly where the previous one ended."""
    t = i / n if n else 0.0
    s = fixed_state(scene)
    g_in = N_IN                                   # global frame counter at the end of the turn-in
    fan_home = lambda g: dict(fan_angle=(g * FAN_STEP) % math.radians(72), phase=2 * math.pi * g / WAVE)
    ac_home = lambda g: dict(ac_angle=0.4 + (g * AC_STEP) % math.radians(90))
    if clip == 'in':
        k = ss(t)
        s = {}
        if scene == 'lamps':
            s['level'] = lerp(1.0, stage.FIXED['lamps']['level'], k)
        s.update(fan_home(i)); s.update(ac_home(i))
        return s
    s.update(fan_home(g_in)); s.update(ac_home(g_in))
    if scene == 'heater':
        if clip == 'brk':
            fl = 1 - seg(t, 0.0, 0.45)
            s.update(glow=fl * (0.75 + 0.25 * math.cos(t * 40)), puddle=seg(t, 0.25, 1.0), dripping=t > 0.2, drip=(t * 1.6) % 1.0, wh=0.0 if t > 0.45 else 1.0)
        elif clip == 'loopB':
            s.update(wh=0.0, glow=0.0, puddle=1.0 + 0.012 * math.sin(2 * math.pi * t), dripping=True, drip=(0.28 + t) % 1.0)
        elif clip == 'fix':
            s.update(wh=1.0, glow=seg(t, 0.45, 0.9) * (1 + 0.25 * math.sin(math.pi * seg(t, 0.45, 1.0))), puddle=1 - seg(t, 0.05, 0.7),
                     dripping=t < 0.12, drip=0.28)
    elif scene == 'garage':
        cr = math.radians(5.5)
        if clip == 'brk':
            p = lerp(1.0, 0.42, seg(t, 0.12, 0.72))
            sh = math.exp(-9 * max(0, t - 0.72)) * math.sin(38 * max(0, t - 0.72))
            s.update(door=p + 0.012 * sh, crook=cr * (seg(t, 0.55, 0.74) + 0.25 * sh), car_lights=seg(t, 0.0, 0.2), garage_light=HOME['garage_light'])
        elif clip == 'loopB':
            j = math.sin(2 * math.pi * t)
            tr = max(0.0, math.sin(2 * math.pi * t)) ** 3                   # one failed heave per loop
            s.update(door=0.42 + 0.022 * tr, crook=cr * (1 + 0.10 * tr * math.sin(18 * math.pi * t)), car_lights=1.0)
        elif clip == 'fix':
            s.update(door=lerp(0.42, 1.0, seg(t, 0.3, 0.92)), crook=cr * (1 - seg(t, 0.0, 0.3)), car_lights=1 - seg(t, 0.85, 1.0))
    elif scene == 'fan':
        tilt = math.radians(7)
        if clip == 'brk':
            ang, sp = ramp_angle(n, FAN_STEP, (g_in * FAN_STEP) % math.radians(72), 72, up=False)
            s.update(fan_angle=ang[i], fan=sp[i] / math.radians(30), fan_tilt=tilt * seg(t, 0.45, 1.0), tilt_dir=0.0,
                     wind=0.6 * (1 - seg(t, 0.1, 0.9)), phase=2 * math.pi * (g_in + i * (1 - 0.5 * t)) / WAVE)
            s['_fan_end'] = ang[-1]
        elif clip == 'loopB':
            ang, _ = ramp_angle(CLIPS['fan']['brk'], FAN_STEP, (g_in * FAN_STEP) % math.radians(72), 72, up=False)
            s.update(fan_angle=ang[-1], fan=0.0, fan_tilt=tilt * (1 + 0.12 * math.sin(2 * math.pi * t)), tilt_dir=0.35 * math.sin(2 * math.pi * t), wind=0.0)
        elif clip == 'fix':
            a0, _ = ramp_angle(CLIPS['fan']['brk'], FAN_STEP, (g_in * FAN_STEP) % math.radians(72), 72, up=False)
            ang, sp = ramp_angle(n, FAN_STEP, 0.0, 72, up=True)
            # shift so it starts where the dead fan stands; then end must equal the home angle modulo one blade period
            ang = [a - ang[0] + a0[-1] for a in ang]
            per = math.radians(72); want = (g_in * FAN_STEP) % per
            corr = ((want - ang[-1]) % per)
            ang = [a + corr * ss(j / n) for j, a in enumerate(ang)]
            s.update(fan_angle=ang[i], fan=sp[i] / math.radians(30), fan_tilt=tilt * (1 - seg(t, 0.0, 0.35)), tilt_dir=0.0,
                     wind=0.6 * seg(t, 0.4, 1.0), phase=2 * math.pi * (g_in - (n - i)) / WAVE)
        elif clip == 'loopF':
            s.update(fan_home(g_in + i))
    elif scene == 'lamps':
        if clip == 'brk':
            seq = [1, 1, 1, 0.35, 0.9, 1, 0.5, 0.15, 0.7, 0.85, 0.3, 0.1, 0.55, 0.2, 0.05, 0.3, 0.08, 0.0, 0.12, 0, 0, 0, 0, 0, 0]
            s.update(lamps=seq[min(i, len(seq) - 1)])
        elif clip == 'loopB':
            s.update(lamps=0.10 * max(0.0, math.sin(2 * math.pi * (t - 0.4) * 3)) if 0.4 < t < 0.57 else 0.0)
        elif clip == 'fix':
            s.update(lamps=seg(t, 0.3, 0.75) * (1 + 0.15 * math.sin(math.pi * seg(t, 0.3, 1.0))))
    elif scene == 'ac':
        if clip == 'brk':
            ang, sp = ramp_angle(n, AC_STEP, 0.4 + (g_in * AC_STEP) % math.radians(90), 90, up=False)
            s.update(ac_angle=ang[i], ac=sp[i] / math.radians(55), ac_temp=1 - seg(t, 0.2, 1.0), haze=seg(t, 0.4, 1.0))
        elif clip == 'loopB':
            ang, _ = ramp_angle(CLIPS['ac']['brk'], AC_STEP, 0.4 + (g_in * AC_STEP) % math.radians(90), 90, up=False)
            s.update(ac_angle=ang[-1], ac=0.0, ac_temp=0.0 + 0.02 * math.sin(4 * math.pi * t), haze=1.0, haze_phase=t)
        elif clip == 'fix':
            a0, _ = ramp_angle(CLIPS['ac']['brk'], AC_STEP, 0.4 + (g_in * AC_STEP) % math.radians(90), 90, up=False)
            ang, sp = ramp_angle(n, AC_STEP, 0.0, 90, up=True)
            ang = [a - ang[0] + a0[-1] for a in ang]
            per = math.radians(90); want = 0.4 + (g_in * AC_STEP) % per
            corr = ((want - ang[-1]) % per)
            ang = [a + corr * ss(j / n) for j, a in enumerate(ang)]
            s.update(ac_angle=ang[i], ac=sp[i] / math.radians(55), ac_temp=seg(t, 0.25, 0.95), haze=1 - seg(t, 0.1, 0.6), haze_phase=t)
        elif clip == 'loopF':
            s.update(ac_home(g_in + i))
    elif scene == 'gate':
        sag, sw = math.radians(9), math.radians(24)
        if clip == 'brk':
            b = math.exp(-7 * max(0, t - 0.3)) * math.sin(30 * max(0, t - 0.3))
            s.update(gate_sag=sag * (seg(t, 0.1, 0.3) + 0.18 * b), gate_swing=sw * seg(t, 0.25, 0.95))
        elif clip == 'loopB':
            s.update(gate_sag=sag * (1 + 0.04 * math.sin(4 * math.pi * t)), gate_swing=sw + math.radians(2.2) * math.sin(2 * math.pi * t))
        elif clip == 'fix':
            s.update(gate_sag=sag * (1 - seg(t, 0.0, 0.4)), gate_swing=sw * (1 - seg(t, 0.3, 0.85)) + math.radians(1.2) * math.sin(math.pi * seg(t, 0.85, 1.0)))
    return s


# ------------------------------------------------------------------ rendering
load_over_page = stage.over_page
finish = stage.finish


def border_for(scene, res):
    lo, hi = BOXES[scene]
    xs, ys = [], []
    for x in (lo[0], hi[0]):
        for y in (lo[1], hi[1]):
            for z in (lo[2], hi[2]):
                px, py = stage.screen_pt((x, y, z)); xs.append(px / res[0]); ys.append(py / res[1])
    pad = 0.035
    return (max(0, min(xs) - pad), max(0, min(ys) - pad), min(1, max(xs) + pad), min(1, max(ys) + pad))


def render_frame(tmp, res, spp, border=None):
    S = stage.S
    S.render.use_border = bool(border)
    if border:
        x0, y0, x1, y1 = border
        S.render.border_min_x, S.render.border_max_x = x0, x1
        S.render.border_min_y, S.render.border_max_y = 1 - y1, 1 - y0
        S.render.use_crop_to_border = False
    return stage.render(tmp, res, spp, seed=0)


def key_camera(scene, n):
    """Real keyframes on the camera so Cycles can motion-blur the move."""
    co = R['cam']; cd = co.data
    co.animation_data_clear(); cd.animation_data_clear()
    for f in range(-1, n + 2):
        stage.set_cam(view_at(scene, f / n))
        co.keyframe_insert('location', frame=f); co.keyframe_insert('rotation_euler', frame=f)
        cd.keyframe_insert('lens', frame=f); cd.dof.keyframe_insert('focus_distance', frame=f); cd.dof.keyframe_insert('aperture_fstop', frame=f)


def do_clip(scene, clip, res, spp, root, dry=False):
    n = N_IN if clip == 'in' else CLIPS[scene][clip]
    if not n:
        return 0, 0.0
    outdir = os.path.join(root, scene, clip); os.makedirs(outdir, exist_ok=True)
    tmp = os.path.join(outdir, '_tmp.png')
    S = stage.S
    todo = [i for i in range(n + 1) if not os.path.exists(os.path.join(outdir, '%04d.png' % i))]
    if clip.startswith('loop'):
        todo = [i for i in todo if i < n]            # frame n == frame 0
    if dry or not todo:
        return len(todo), 0.0
    t0 = time.time()
    if clip == 'in':
        key_camera(scene, n)
        for i in todo:
            S.frame_set(i)
            st = state_at(scene, clip, i, n)
            stage.set_state(st)
            render_frame(tmp, res, spp)
            finish(load_over_page(tmp), os.path.join(outdir, '%04d.png' % i))
            print('%s:%s %d/%d  %.0fs' % (scene, clip, i, n, time.time() - t0), flush=True)
    else:
        R['cam'].animation_data_clear(); R['cam'].data.animation_data_clear()
        S.frame_set(0)
        stage.set_cam(view_at(scene, 1.0))
        plate_png = os.path.join(root, scene, 'plate.png')
        if not os.path.exists(plate_png):
            stage.set_state(state_at(scene, 'in', N_IN, N_IN))
            render_frame(plate_png, res, spp)
        plate = load_over_page(plate_png)
        bd = border_for(scene, res)
        H, W = plate.shape[:2]
        x0, y0, x1, y1 = int(bd[0] * W), int(bd[1] * H), int(math.ceil(bd[2] * W)), int(math.ceil(bd[3] * H))
        m = np.zeros((H, W), np.float32)
        e = 14
        yy, xx = np.mgrid[0:H, 0:W]
        dist = np.minimum(np.minimum(xx - x0, x1 - 1 - xx), np.minimum(yy - y0, y1 - 1 - yy)).astype(np.float32)
        m = np.clip((dist - 2) / e, 0, 1)[..., None]
        hzc = stage.screen_pt(R['ac_center']) if scene == 'ac' else None
        for i in todo:
            st = state_at(scene, clip, i, n)
            stage.set_state(st)
            render_frame(tmp, res, spp, bd)
            fr = load_over_page(tmp)
            rgb = plate * (1 - m) + fr * m
            hz = (hzc[0], hzc[1], res[0] * 0.085, st.get('haze', 0.0), st.get('haze_phase', 0.0)) if hzc else None
            finish(rgb, os.path.join(outdir, '%04d.png' % i), hz)
            print('%s:%s %d/%d  %.0fs' % (scene, clip, i, n, time.time() - t0), flush=True)
    if os.path.exists(tmp):
        os.remove(tmp)
    return len(todo), time.time() - t0


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--clips', default=''); ap.add_argument('--all', action='store_true')
    ap.add_argument('--res', default='800x640'); ap.add_argument('--spp', type=int, default=28)
    ap.add_argument('--root', default=os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'frames'))
    ap.add_argument('--dry', action='store_true')
    a = ap.parse_args(sys.argv[1:])
    res = tuple(int(x) for x in a.res.split('x'))
    order = ['in', 'brk', 'loopB', 'fix', 'loopF']
    jobs = [(s, c) for s in CLIPS for c in order] if a.all else [tuple(j.split(':')) for j in a.clips.split(',')]
    if not a.dry:
        stage.build()
    tot = 0
    for s, c in jobs:
        k, dt = do_clip(s, c, res, a.spp, os.path.abspath(a.root), a.dry)
        tot += k
        print('clip %s:%s frames %d  %.0fs' % (s, c, k, dt), flush=True)
    print('total frames', tot)
