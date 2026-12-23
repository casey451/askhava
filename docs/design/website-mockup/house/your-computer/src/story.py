"""The repair story, clip by clip. Resumable: every frame is a file; finished frames are skipped; kill and re-run at will.

  python3 story.py --animatic                 # 480x320, 10 samples, every 2nd frame (15 fps) -> ../frames_animatic
  python3 story.py --res 960x640 --spp 28     # the long render (30 fps)                     -> ../frames_story
  python3 story.py --clips 03_van,05_repair   # only some clips
  python3 story.py --dry                      # print what is left to do

Cameras: W = whole home (VIEWS['hero']), G = garage (VIEWS['story']). Clips join frame-exactly: clip k frame N == clip k+1 frame 0.
"""
import bpy, sys, os, math, time, argparse
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import stage, rooms
from stage import R, VIEWS, WRONG, PRISTINE

FAN = math.radians(62); AC = math.radians(70)     # 36 x 62 = 31 blade periods, 36 x 70 = 28: loops close; enough blur to read as turning     # per 30 fps frame; 36-frame loops close (5 and 4 blades)
#        name            frames cam   loop
#        name            frames camera (from view, to view, share of the clip spent moving)   loop
CLIPS = [('01_pushin',      45, ('hero', 'story', 1.0),      False),
         ('02_stuck_loop',  30, ('story', 'story', 0),       True),
         ('03_van',         60, ('story', 'story', 0),       False),
         ('04_door',        84, ('story', 'story', 0),       False),
         ('05_repair',      60, ('story', 'story', 0),       False),
         ('06_carin',      201, ('story', 'story', 0),       False),
         ('07_pullback',    45, ('story', 'hero', 1.0),      False),
         ('08_fix_heater',  54, ('hero', 'n_heater', 0.37),  False),
         ('09_fix_fan',     54, ('n_heater', 'n_fan', 0.37), False),
         ('10_fix_lamps',   54, ('n_fan', 'n_lamps', 0.37),  False),
         ('11_fix_ac',      54, ('n_lamps', 'n_ac', 0.37),   False),
         ('14_fix_gate',    54, ('n_ac', 'n_gate', 0.37),    False),
         ('12_finale',      66, ('n_gate', 'hero', 0.62),     False),
         ('13_idle_loop',   36, ('hero', 'hero', 0),         True)]
# world boxes holding everything that changes in a still-camera clip (None = render whole frames)
BOX = {'02_stuck_loop': ((-4.6, -2.7, 0.0), (-0.3, 0.6, 2.9)), '03_van': ((-7.5, -10.3, 0.0), (10.8, -6.9, 2.6)),
       '05_repair': ((-4.5, -4.3, 0.0), (-0.1, 4.2, 3.0))}
MOVERS = ['van', 'car', 'door_root', 'gate', 'shutter', 'fig_arm', 'figure', 'kit_tb', 'kit_ld']
# 04 and 06 were lengthened for the walk (+48 and +54 frames). The phase clock below ignores that, so clips drawn before the change keep their exact look.
SHIFT = {'04_door': 48, '05_repair': 48, '06_carin': 126}
WALK = ((-1.25, -7.4), (-1.3, -3.7), (-1.42, -2.72))       # from behind the van, up the drive, to the door
WALK_L = (3.7003, 0.9873)


def ss(t):
    t = min(1.0, max(0.0, t)); return t * t * t * (t * (6 * t - 15) + 10)


def seg(t, a, b):
    return ss((t - a) / (b - a))


def lerp(a, b, t):
    return a + (b - a) * t


def view_mix(va, vb, k):
    a, b = VIEWS[va], VIEWS[vb]
    k = ss(k)
    L = lambda key, d=0.0: lerp(a.get(key, d), b.get(key, d), k)
    FE0 = (0.16, 0.085)
    return dict(t=tuple(lerp(a['t'][i], b['t'][i], k) for i in range(3)), az=L('az'), el=L('el'),
                d=math.exp(lerp(math.log(a['d']), math.log(b['d']), k)), lens=L('lens'),
                f=math.exp(lerp(math.log(a['f']), math.log(b['f']), k)), fo=L('fo'),
                fe=tuple(lerp(a.get('fe', FE0)[i], b.get('fe', FE0)[i], k) for i in range(2)))


def spin_up(n, step, a=0.3, b=0.75):
    sp = [step * seg(i / n, a, b) for i in range(n + 1)]
    ang = [0.0]
    for i in range(n):
        ang.append(ang[-1] + 0.5 * (sp[i] + sp[i + 1]))
    return ang, sp


def car_drive():
    """Car's place on its path (0..1) for each frame after the walk: brakes along the kerb, takes the turn slowly, rolls in and stops."""
    keys = ((31, 0.34), (44, 0.30), (62, 0.15), (86, 0.15), (102, 0.27), (128, 0.0))      # (frame, metres a frame)
    def v(j):
        for (a, va), (b, vb) in zip(keys, keys[1:]):
            if j <= b: u = (j - a) / (b - a); return lerp(va, vb, u * u * (3 - 2 * u))
        return 0.0
    raw = [0.0]
    for j in range(31, 128): raw.append(raw[-1] + v(j + 0.5))
    k = (20.26 - 2.5) / raw[-1]
    return [(2.5 + d * k) / 20.26 for d in raw], k


CAR_S, CAR_K = car_drive()


START = {}
_t = 0
for _n, _f, _c, _l in CLIPS:
    START[_n] = _t; _t += _f
FAN_ANG, FAN_SP = spin_up(54, FAN, 0.37, 0.78); AC_ANG, AC_SP = spin_up(54, AC, 0.37, 0.78)
CR = WRONG['crook']; P0 = WRONG['door']


def walk(u, back, turn=1.0):
    """Figure pose a fraction u along the drive (back=True: from the door to the van). Stride and bob follow distance, so feet do not slide."""
    L = WALK_L[0] + WALK_L[1]
    d = (1 - u) * L if back else u * L
    if d <= WALK_L[0]:
        f = d / WALK_L[0]; x = lerp(WALK[0][0], WALK[1][0], f); y = lerp(WALK[0][1], WALK[1][1], f)
    else:
        f = (d - WALK_L[0]) / WALK_L[1]; x = lerp(WALK[1][0], WALK[2][0], f); y = lerp(WALK[1][1], WALK[2][1], f)
    env = min(1.0, 7 * u, 7 * (1 - u))
    travelled = u * L
    if back:
        rot = lerp(-38.0, -178.0, turn)                      # turns on the spot, then walks away
    else:
        rot = lerp(-1.0, -38.0, seg(d, L - 0.9, L))          # squares up to the door over the last steps
    return dict(fig_pos=(x, y, rot), stride=0.44 * math.sin(2 * math.pi * travelled / 1.5) * env, bob=0.022 * abs(math.cos(2 * math.pi * travelled / 1.5)) * env)


def state(name, i, n):
    """The whole home's state at frame i of clip `name`. Fixed things stay fixed: later clips build on earlier ones."""
    t = i / n
    s = dict(WRONG)
    g_raw = START[name] + i                                   # global story frame
    g = g_raw - SHIFT.get(name, 144 if START[name] > START['06_carin'] else 0)      # phase clock (drip, haze, curtains)
    s['drip'] = (g / 30.0) % 1.0
    s['haze_phase'] = (g / 36.0) % 1.0
    k = {'14_fix_gate': 11.5, '12_finale': 12, '13_idle_loop': 13}.get(name, int(name[:2]))
    heave = lambda u: max(0.0, math.sin(2 * math.pi * u)) ** 3
    if k == 2:
        drop = math.exp(-14 * ((t - 0.55) % 1.0)) * math.sin(40 * ((t - 0.55) % 1.0)) if t >= 0.55 else 0.0
        s.update(door=P0 + 0.03 * heave(t) - 0.012 * drop, crook=CR * (1 + 0.10 * heave(t) * math.sin(18 * math.pi * t) + 0.06 * drop),
                 carriage=0.7 * max(0.0, math.sin(2 * math.pi * 3 * (t - 0.62))) if 0.62 < t < 0.95 else 0.0)
    if k >= 3:
        s.update(van=1.0, van_x=lerp(13.5, -2.8, 1 - (1 - min(1, t)) ** 3) if k == 3 else -2.8)
    if k == 4:
        # he comes round from the kerb side of the van (hidden behind it at first), walks up the drive carrying toolbox and ladder,
        # sets the toolbox down as he passes, stands the ladder, then reaches up
        u = seg(i, 0, 62)
        s.update(fig=1.0, kit=1.0 if i >= 50 else 0.0, tb=seg(i, 40, 50), ld=seg(i, 58, 72), arm=lerp(-2.4, 0.0, seg(i, 70, 81)), look=0.25 * seg(i, 62, 74))
        s.update(walk(u, False))
    if k >= 5:
        s.update(kit=1.0, fig=1.0, tb=None, ld=None, fig_pos=None, bob=0.0, stride=0.0)
    if k == 5:
        stroke = 0.28 * math.sin(2 * math.pi * 2 * min(1, t / 0.42)) if t < 0.42 else 0.0
        s.update(arm=stroke + 0.9 * seg(t, 0.55, 0.7), crook=CR * (1 - seg(t, 0.28, 0.52)), door=lerp(P0, 1.0, seg(t, 0.5, 0.97)),
                 garage_light=lerp(WRONG['garage_light'], 1.0, seg(t, 0.5, 0.7)))
    if k >= 6:
        s.update(door=1.0, crook=0.0, garage_light=1.0, arm=lerp(0.9, -2.4, seg(i, 0, 4)) if k == 6 else -2.4)
    if k == 6:
        # packs up (ladder folds to his side, toolbox lifted as he passes), walks back down the drive and behind the van; only then
        # does the van pull away; the car arrives as before, 54 frames later than it used to
        # (its speed is set by car_drive: slow through the turn, so it never whips round)
        j = max(0, i - 54); tj = j / 105.0; cj = lambda a, b: seg(j, a, b)      # the car takes 24 frames more than it used to: a calm arrival
        gone = i >= 66
        s.update(kit=1.0 if i < 22 else 0.0, fig=0.0 if gone else 1.0, ld=None if gone else 1 - seg(i, 1, 12), tb=None if gone else 1 - seg(i, 20, 30), look=0.25 * (1 - seg(i, 0, 8)),
                 arm=lerp(0.9, -2.4, seg(i, 0, 6)),
                 van_x=lerp(-2.8, -15.0, seg(tj, 0.12, 0.5) ** 1.5), van=1.0 if tj < 0.5 else 0.0, car_s=min(1.0, CAR_S[min(97, max(0, j - 31))]), door=1.0 - cj(127, 145),
                 car_hide=1.0 if (j >= 147 or j < 31) else 0.0, car_lights=cj(29, 40) * (1 - cj(126, 139)) if j >= 31 else 0.0, carriage=cj(135, 147), garage_light=lerp(1.0, 0.5, cj(131, 147)))
        if not gone:
            s.update(walk(seg(i, 8, 62), True, turn=seg(i, 0, 10)))
    if k >= 7:
        s.update(tb=None, ld=None, fig_pos=None, bob=0.0, stride=0.0)
        s.update(van=0.0, fig=0.0, kit=0.0, door=0.0, car_s=1.0, car_hide=1.0, car_lights=0.0, carriage=1.0, garage_light=0.5)
    c = min(1.0, max(0.0, (t - 0.37) / 0.41))               # the cure happens after the camera has arrived, then a stable hold
    if k == 8:
        s.update(wh=1.0, glow=seg(c, 0.35, 0.9), puddle=1 - seg(c, 0.0, 0.6), dripping=c < 0.1)
    if k >= 9:
        s.update(wh=1.0)
    if k == 9:
        s.update(fan_angle=FAN_ANG[i], fan=FAN_SP[i] / math.radians(30), fan_tilt=WRONG['fan_tilt'] * (1 - seg(c, 0.0, 0.4)), wind=0.75 * seg(c, 0.4, 1.0), phase=2 * math.pi * g / 36)
    if k >= 10:
        s.update(fan_angle=FAN_ANG[-1] + FAN * (g_raw - START['10_fix_lamps']), fan=FAN / math.radians(30), fan_tilt=0.0, wind=0.75, phase=2 * math.pi * g / 36)
    if k == 10:
        s.update(lamps=seg(c, 0.1, 0.7) * (1 + 0.15 * math.sin(math.pi * seg(c, 0.1, 1.0))))
    if k >= 11:
        s.update(lamps=1.0)
    if k == 11:
        s.update(ac_angle=0.4 + AC_ANG[i], ac=AC_SP[i] / math.radians(55), ac_temp=seg(c, 0.2, 0.95), haze=1 - seg(c, 0.05, 0.6))
    if k > 11:
        s.update(ac_angle=0.4 + AC_ANG[-1] + AC * (g_raw - START['14_fix_gate']), ac=AC / math.radians(55), ac_temp=1.0, haze=0.0)
    if k == 11.5:
        s.update(gate_sag=WRONG['gate_sag'] * (1 - seg(c, 0.0, 0.45)), gate_swing=WRONG['gate_swing'] * (1 - seg(c, 0.3, 0.9)) + math.radians(1.2) * math.sin(math.pi * seg(c, 0.9, 1.0)))
    if k >= 12:
        s.update(gate_sag=0.0, gate_swing=0.0)
    if k == 12:
        # the yard is the last repair and it is seen happening: sprinklers come up, the green spreads out from each head
        u = seg(t, 0.2, 0.8)
        on = 0.06 < t < 0.86
        s.update(shutter=WRONG['shutter'] * (1 - seg(t, 0.05, 0.3)), sprinkle=1.0 if on else 0.0, spr_phase=t * 2.2,
                 green_r=lerp(0.0, 16.0, seg(t, 0.1, 0.78)) if t < 0.9 else -5.0, tired=1.0 if t < 0.9 else 0.0,
                 prac=lerp(WRONG['prac'], 1.0, u), flowers=lerp(WRONG['flowers'], 1.25, seg(t, 0.35, 0.85)), dark=1 - u, lampk=lerp(WRONG['lampk'], 1.0, u))
    if k == 13:
        s.update(shutter=0.0, tired=0.0, prac=1.0, flowers=1.25, dark=0.0, lampk=1.0)
    return s


def key_movers(f):
    for nm in MOVERS + ['door_p', 'wheels', 'legs']:
        objs = R['door_panels'] if nm == 'door_p' else [w[1] for w in R['wheels']] if nm == 'wheels' else R['fig_legs'] if nm == 'legs' else [R[nm]]
        for o in objs:
            o.keyframe_insert('location', frame=f); o.keyframe_insert('rotation_euler', frame=f)


def pose(name, i, n, cam):
    """Set camera + state for frame i with real keys at i and i+1, so moving things get motion blur."""
    S = stage.S
    for nm in MOVERS:
        R[nm].animation_data_clear()
    for o in list(R['door_panels']) + [w[1] for w in R['wheels']] + list(R['fig_legs']):
        o.animation_data_clear()
    co = R['cam']; cd = co.data
    co.animation_data_clear(); cd.animation_data_clear()
    S.frame_set(i)
    va, vb, share = cam
    moving = share > 0
    for f in (i + 1, i):
        if moving:
            stage.set_cam(view_mix(va, vb, min(1.0, (f / n) / share)))
            co.keyframe_insert('location', frame=f); co.keyframe_insert('rotation_euler', frame=f)
        else:
            stage.set_cam(dict(VIEWS[va]))
        st = state(name, min(f, n) if not name.endswith('loop') else f % n, n)
        stage.set_state(st)
        key_movers(f)
    for o in [R[nm] for nm in MOVERS] + list(R['door_panels']) + [w[1] for w in R['wheels']] + [co]:
        if o.animation_data and o.animation_data.action:
            try:
                for fc in o.animation_data.action.fcurves:
                    fc.extrapolation = 'LINEAR'
                    for kp in fc.keyframe_points: kp.interpolation = 'LINEAR'
            except Exception:
                pass
    S.frame_set(i)
    return st


def border_for(box, res):
    xs, ys = [], []
    for x in (box[0][0], box[1][0]):
        for y in (box[0][1], box[1][1]):
            for z in (box[0][2], box[1][2]):
                px, py = stage.screen_pt((x, y, z)); xs.append(px / res[0]); ys.append(py / res[1])
    pad = 0.03
    return (max(0, min(xs) - pad), max(0, min(ys) - pad), min(1, max(xs) + pad), min(1, max(ys) + pad))


HEAT_SHIMMER = False      # off: it bent the window and shutters beside the AC and read as a glitch, not as heat


def hz_of(st, cam, res):
    if not HEAT_SHIMMER or st.get('haze', 0) <= 0.001:
        return None
    px, py = stage.screen_pt(R['ac_center'])
    rad = res[0] * 0.03 * 68.0 / (R['cam'].location - __import__('mathutils').Vector(R['ac_center'])).length      # scales with the push-in
    return (px, py, rad, st['haze'], st.get('haze_phase', 0.0))


# frames the other machine has already drawn
HAVE = {'01_pushin': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44), '02_stuck_loop': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28), '03_van': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54, 56, 58, 60), '04_door': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54, 56, 58, 60, 62, 64, 66, 68, 70, 72, 74, 76, 78, 80, 82, 84), '05_repair': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54, 56, 58, 60), '06_carin': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54, 56, 58, 60, 62, 64, 66, 68, 70, 72, 74, 76, 78, 80, 82, 84, 86, 88), '07_pullback': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44), '08_fix_heater': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54), '09_fix_fan': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54), '10_fix_lamps': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54), '11_fix_ac': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54), '12_finale': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34), '14_fix_gate': (0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54)}


def do_clip(name, n, cam, loop, res, spp, root, step, patch, dry):
    outdir = os.path.join(root, name); os.makedirs(outdir, exist_ok=True)
    frames = [i for i in range(0, n + (0 if loop else 1), step)]
    todo = [i for i in frames if i not in HAVE.get(name, ()) and not os.path.exists(os.path.join(outdir, '%04d.png' % i))]
    if dry or not todo:
        return len(todo)
    S = stage.S
    S.render.resolution_x, S.render.resolution_y = res; S.render.resolution_percentage = 100      # border_for needs this before the first render, or a resumed clip gets the wrong redraw area
    tmp = os.path.join(outdir, '_tmp.png')
    use_patch = patch and name in BOX and cam[2] == 0
    plate = m = bd = None
    t0 = time.time()
    for i in todo:
        st = pose(name, i, n, cam)
        S.render.use_border = False
        if use_patch:
            if plate is None:
                ppath = os.path.join(outdir, '_plate.png')
                if not os.path.exists(ppath):
                    pose(name, 0, n, cam); stage.render(ppath, res, spp, seed=0)
                    st = pose(name, i, n, cam)
                plate = stage.over_page(ppath)
                bd = border_for(BOX[name], res)
                H, W = plate.shape[:2]
                x0, y0, x1, y1 = int(bd[0] * W), int(bd[1] * H), int(math.ceil(bd[2] * W)), int(math.ceil(bd[3] * H))
                yy, xx = np.mgrid[0:H, 0:W]
                dist = np.minimum(np.minimum(xx - x0, x1 - 1 - xx), np.minimum(yy - y0, y1 - 1 - yy)).astype(np.float32)
                m = np.clip((dist - 2) / max(6, W // 70), 0, 1)[..., None]
            S.render.use_border = True; S.render.use_crop_to_border = False
            S.render.border_min_x, S.render.border_max_x = bd[0], bd[2]
            S.render.border_min_y, S.render.border_max_y = 1 - bd[3], 1 - bd[1]
            stage.render(tmp, res, spp, seed=0)
            rgb = plate * (1 - m) + stage.over_page(tmp) * m
        else:
            stage.render(tmp, res, spp, seed=0)
            rgb = stage.over_page(tmp)
        stage.finish(rgb, os.path.join(outdir, '%04d.png' % i), hz_of(st, cam, res))
        print('%s %d/%d  %.0fs' % (name, i, n, time.time() - t0), flush=True)
    S.render.use_border = False
    if os.path.exists(tmp):
        os.remove(tmp)
    return len(todo)


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--animatic', action='store_true'); ap.add_argument('--res', default='960x640'); ap.add_argument('--spp', type=int, default=28)
    ap.add_argument('--clips', default=''); ap.add_argument('--root', default=''); ap.add_argument('--step', type=int, default=1)
    ap.add_argument('--full', action='store_true', help='never use render borders'); ap.add_argument('--dry', action='store_true')
    a = ap.parse_args(sys.argv[1:])
    here = os.path.dirname(os.path.abspath(__file__))
    if a.animatic:
        a.res, a.spp, a.step, a.full = '480x320', 10, 2, True
        a.root = a.root or os.path.join(here, '..', 'frames_animatic')
    root = os.path.abspath(a.root or os.path.join(here, '..', 'frames_story'))
    res = tuple(int(x) for x in a.res.split('x'))
    want = a.clips.split(',') if a.clips else [c[0] for c in CLIPS]
    if '11_fix_ac' in want: want.append('06_carin')        # the last clip in run.py's order also finishes the car clip
    if not a.dry:
        stage.build()
    left = 0
    for name, n, cam, loop in CLIPS:
        if name in want:
            k = do_clip(name, n, cam, loop, res, a.spp, root, a.step, not a.full, a.dry)
            left += k
            print('clip %s: %d frame(s) %s' % (name, k, 'to do' if a.dry else 'rendered'), flush=True)
    print('total', left)
    if '11_fix_ac' in want:
        import glob, tarfile
        os.makedirs('../send', exist_ok=True)
        with tarfile.open('../send/06_carin.tar', 'w') as t:
            for f in sorted(glob.glob(root + '/06_carin/[0-9]*.png')): t.add(f, '06_carin/' + os.path.basename(f))
        open('../done2/06_carin', 'w').close()
