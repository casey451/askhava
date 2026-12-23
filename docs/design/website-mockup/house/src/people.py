"""Jointed miniature tradespeople and the motion that makes them read as alive.

Three layers, each usable alone:
  1. motion (pure maths, no Blender scene needed): Curve (smooth keys), Gait (feet that plant, roll and never slide; the body is
     carried by the feet, not the other way round), Actor (weight shift, counter-rotation of hips and shoulders, arms that swing
     and drag, reach keys with arcs, glances, breathing).
  2. solve(): a pose -> a world matrix for each of 15 body parts (two-bone leg and arm solutions, hip drops if a leg cannot reach).
  3. build(): the painted figure itself, one small object group per body part, varied by a `look`.

Convention: a figure faces +Y, its right is +X, up is +Z. Lengths are metres for a 1.78 m person; `k` scales a person.
Sides are 'L' and 'R'; sgn('R') = +1."""
import math
import bpy      # mathutils ships inside it
from mathutils import Vector, Matrix

HIP_W, THIGH, SHIN, ANK = 0.095, 0.42, 0.42, 0.08
BALL, HEEL = 0.105, 0.06                 # ball of the foot ahead of the ankle, heel behind it
WAIST, NECK, HEADC = 0.15, 0.40, 0.165   # waist above the hips, neck above the waist, head centre above the neck
SH = (0.2, 0.0, 0.32)                    # shoulder from the waist
UARM, FARM = 0.27, 0.24
STAND = 0.908                            # hip height when standing easy (knees never locked)
SEGS = ('pelvis', 'chest', 'head', 'uarmL', 'farmL', 'handL', 'uarmR', 'farmR', 'handR', 'thighL', 'shinL', 'footL', 'thighR', 'shinR', 'footR')


def sgn(side): return 1.0 if side == 'R' else -1.0
def other(side): return 'L' if side == 'R' else 'R'
def clamp(x, a=0.0, b=1.0): return a if x < a else b if x > b else x
def lerp(a, b, t): return a + (b - a) * t
def ss(x): x = clamp(x); return x * x * x * (x * (6 * x - 15) + 10)


def ease(x, kind='io'):
    x = clamp(x)
    if kind == 'o': return 1 - (1 - x) ** 3                  # arrives gently (most reaches)
    if kind == 'i': return x ** 3                            # falls away (drops, lets go)
    if kind == 'lin': return x
    if kind == 'oo': return 0.45 * ss(x) + 0.55 * (1 - (1 - x) ** 3)      # leaves promptly, settles long: how a hand moves
    return ss(x)


class Curve:
    """Smooth keys without overshoot (monotone cubic): holds stay flat, moves flow through the keys instead of stopping at each."""

    def __init__(self, keys):
        self.k = sorted((float(t), float(v)) for t, v in keys)
        n = len(self.k)
        h = [self.k[i + 1][0] - self.k[i][0] for i in range(n - 1)]
        d = [(self.k[i + 1][1] - self.k[i][1]) / h[i] for i in range(n - 1)]
        m = [0.0] * n
        for i in range(1, n - 1):
            if d[i - 1] * d[i] > 0:
                w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
                m[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i])
        self.h, self.m = h, m

    def __call__(self, t):
        k = self.k
        if t <= k[0][0]: return k[0][1]
        if t >= k[-1][0]: return k[-1][1]
        i = 0
        while t > k[i + 1][0]: i += 1
        h = self.h[i]; s = (t - k[i][0]) / h
        a, b = k[i][1], k[i + 1][1]
        return ((2 * s ** 3 - 3 * s ** 2 + 1) * a + (s ** 3 - 2 * s ** 2 + s) * h * self.m[i] + (-2 * s ** 3 + 3 * s ** 2) * b + (s ** 3 - s ** 2) * h * self.m[i + 1])


def rz(a): return Matrix.Rotation(a, 4, 'Z')
def rot(yaw=0.0, pitch=0.0, roll=0.0):
    """yaw: turn left (+). pitch: lean forward (+). roll: lean to the figure's right (+)."""
    return Matrix.Rotation(yaw, 4, 'Z') @ Matrix.Rotation(-pitch, 4, 'X') @ Matrix.Rotation(roll, 4, 'Y')


def frame(origin, down, fwd):
    """Matrix at `origin` whose -Z runs along `down` and whose +Y is as near `fwd` as it can be."""
    z = -down.normalized()
    x = fwd.cross(z)
    if x.length < 1e-6: x = Vector((1, 0, 0))
    x.normalize(); y = z.cross(x)
    m = Matrix((x, y, z)).transposed().to_4x4(); m.translation = origin
    return m


def two_bone(a, c, l1, l2, pole):
    """Middle joint of a two-bone limb from a to c; the bend points along `pole`."""
    d = c - a; L = d.length
    Lc = clamp(L, abs(l1 - l2) + 1e-4, (l1 + l2) * 0.9995)
    u = d / L if L > 1e-9 else Vector((0, 0, -1))
    x = (l1 * l1 - l2 * l2 + Lc * Lc) / (2 * Lc)
    h = math.sqrt(max(l1 * l1 - x * x, 0.0))
    p = pole - u * pole.dot(u)
    if p.length < 1e-6: p = Vector((0, 1, 0)) - u * u.y
    return a + u * x + p.normalized() * h, a + u * Lc


# ------------------------------------------------------------------ feet first
class Gait:
    """A schedule of foot plants. Each foot is either planted (and then it does not move in the world: it rolls from heel to flat
    to toe) or swinging to its next plant. The body is then hung between the feet."""

    def __init__(self, pos, yaw, t0, k=1.0, lat=0.085):
        self.k, self.lat = k, lat * k
        p = Vector(pos)
        self.pl = {s: [dict(t=-1e9, p=p + rz(yaw) @ Vector((sgn(s) * self.lat, 0, 0)), yaw=yaw, lift=None, strike=0.0)] for s in 'LR'}
        self.ev = []                 # (landing time, side)
        self.ph = [(t0, 0.0)]        # (time, step phase)
        self.kn = [(t0, p.copy(), yaw)]
        self.last = None
        self._c = None

    def now(self, side): return self.pl[side][-1]

    def step(self, side, p, yaw, land, dur, strike=1.0, first=None):
        """Plant `side` at ground point p at time `land`, leaving its present plant `dur` frames earlier."""
        cur = self.now(side)
        lift = land - dur
        assert lift >= cur['t'] - 1e-6 and (not self.ev or land > self.ev[-1][0]), 'steps must be in order'
        cur['lift'] = lift
        d = (Vector(p) - cur['p']).length / self.k
        self.pl[side].append(dict(t=land, p=Vector(p), yaw=yaw, lift=None, strike=strike * clamp(d / 0.6, 0.0, 1.15), a=clamp(d / 0.6, 0.3, 1.15)))
        n = len(self.ev)
        if first is not None:
            self.ph += [(max(self.ph[-1][0] + 1e-3, land - first), float(n))]      # the weight shift before a first step
        self.ev.append((land, side)); self.ph.append((land, float(n + 1)))
        o = self.now(other(side))
        self.kn.append((land, (Vector(p) + o['p']) * 0.5, 0.5 * (yaw + o['yaw'])))
        self.last = side; self._c = None

    def hold(self, t):
        """Standing: the body comes to rest over its feet at time t."""
        a, b = self.now('L'), self.now('R')
        self.kn.append((t, (a['p'] + b['p']) * 0.5, 0.5 * (a['yaw'] + b['yaw']))); self.ph.append((t, float(len(self.ev)))); self._c = None

    def walk(self, pts, t, spf=15.0, step=0.62, end_yaw=None, first=None, start=1.35, close=0.85):
        """Walk a polyline of ground points from where the figure stands; returns the frame at which it has come to rest."""
        mid = (self.now('L')['p'] + self.now('R')['p']) * 0.5
        P = [mid] + [Vector(p) for p in pts]
        seg = [(P[i + 1] - P[i]).length for i in range(len(P) - 1)]
        L = sum(seg); step *= self.k
        n = max(1, int(round(L / step + 0.4)))
        st = L / (n - 0.4) if n > 1 else L

        def at(s):
            s = clamp(s, 0.0, L); i = 0
            while i < len(seg) - 1 and s > seg[i]: s -= seg[i]; i += 1
            d = (P[i + 1] - P[i]).normalized()
            j = i + 1 if (s > seg[i] - 0.5 * st and i < len(seg) - 1) else i - 1 if (s < 0.5 * st and i > 0) else i       # round the corners: feet turn half a step early
            d2 = (P[j + 1] - P[j]).normalized()
            w = 0.0 if j == i else 0.5 * (1 - (seg[i] - s if j > i else s) / (0.5 * st))
            dd = (d * (1 - w) + d2 * w).normalized()
            return P[i] + d * s, math.atan2(-dd.x, dd.y)
        side = first or (other(self.last) if self.last else 'R')
        T = t
        for kk in range(1, n + 2):
            s = L if kk >= n else (kk - 0.4) * st
            p, yaw = at(s)
            if kk >= n and end_yaw is not None: yaw = end_yaw
            dur = spf * (start if kk == 1 else close if kk == n + 1 else 1.0)
            T += dur
            self.step(side, p + rz(yaw) @ Vector((sgn(side) * self.lat, 0, 0)), yaw, T, dur * (0.62 if kk == 1 else 0.8), first=dur if kk == 1 else None)
            side = other(side)
        self.hold(T + 0.55 * spf)
        return T + 0.55 * spf

    def turn(self, yaw, t, spf=11.0, pos=None):
        """Turn on the spot (and optionally shift to `pos`) with small steps, leading with the foot on the side turned to."""
        a, b = self.now('L'), self.now('R')
        mid = Vector(pos) if pos is not None else (a['p'] + b['p']) * 0.5
        y0 = 0.5 * (a['yaw'] + b['yaw'])
        n = max(2, int(math.ceil(abs(yaw - y0) / math.radians(105))) * 2)
        side = 'L' if yaw > y0 else 'R'
        if self.last == side and pos is None: pass
        T = t
        for i in range(n):
            yy = lerp(y0, yaw, min(1.0, (i // 2 * 2 + 2) / n))
            T += spf * (1.25 if i == 0 else 1.0)
            self.step(side, mid + rz(yy) @ Vector((sgn(side) * self.lat, 0, 0)), yy, T, spf * 0.75, strike=0.3, first=spf * 1.25 if i == 0 else None)
            side = other(side)
        self.hold(T + 0.5 * spf)
        return T + 0.5 * spf

    # ---- evaluation
    def _curves(self):
        if self._c is None:
            kn = sorted(self.kn, key=lambda q: q[0])
            self._c = [Curve([(q[0], q[1][i]) for q in kn]) for i in range(3)] + [Curve([(q[0], q[2]) for q in kn])]
        return self._c

    def body(self, t):
        c = self._curves()
        return Vector((c[0](t), c[1](t), c[2](t))), c[3](t)

    def phase(self, t):
        ph = self.ph
        if t <= ph[0][0]: return ph[0][1]
        for (a, va), (b, vb) in zip(ph, ph[1:]):
            if t <= b: return lerp(va, vb, (t - a) / (b - a)) if b > a else vb
        return ph[-1][1]

    def side_at(self, n):
        """Which foot makes landing number n (1-based); alternation continues outside the list."""
        if not self.ev: return 'R'
        i = int(clamp(n, 1, len(self.ev))) - 1
        s = self.ev[i][1]
        return s if (n - 1 - i) % 2 == 0 else other(s)

    def speed(self, t):
        a, _ = self.body(t - 0.5); b, _ = self.body(t + 0.5)
        return (b - a).length / (0.62 * self.k / 15.0)

    def _ankle(self, pl, pitch):
        """Ankle position for a planted foot with a given pitch: rolls about the heel when the toe is up, about the ball when the heel is."""
        k = self.k
        if pitch >= 0: piv, arm = Vector((0, -HEEL * k, 0)), Vector((0, HEEL * k, ANK * k))
        else: piv, arm = Vector((0, BALL * k, 0)), Vector((0, -BALL * k, ANK * k))
        return pl['p'] + rz(pl['yaw']) @ (piv + Matrix.Rotation(pitch, 4, 'X') @ arm)

    def foot(self, side, t, spf=15.0, toe=0.0):
        """-> ankle position, yaw, pitch (toe up +), planted?"""
        pls = self.pl[side]
        i = 0
        while i + 1 < len(pls) and t >= pls[i + 1]['t']: i += 1
        cur = pls[i]
        up, down = math.radians(17), math.radians(42)
        if cur['lift'] is None or t < cur['lift']:
            pitch = up * cur['strike'] * (1 - ease((t - cur['t']) / (0.22 * spf), 'o'))               # heel strike, then the foot rolls flat
            if cur['lift'] is not None and pitch < 1e-4:
                nx = pls[i + 1]
                pitch = -down * nx['a'] * ease((t - (cur['lift'] - 0.5 * spf)) / (0.5 * spf), 'i')      # heel peels off before the toe leaves
            if toe > 0 and pitch <= 1e-4: pitch = min(pitch, -toe)                                      # up on the toes (squatting, reaching)
            return self._ankle(cur, pitch), cur['yaw'], pitch, True
        nx = pls[i + 1]
        u = (t - cur['lift']) / (nx['t'] - cur['lift'])
        a0 = self._ankle(cur, -down * nx['a']); a1 = self._ankle(nx, up * nx['strike'])
        h = ease(u, 'io') * 0.35 + 0.65 * (u * u * (3 - 2 * u))
        p = a0.lerp(a1, h)
        lift = (0.045 + 0.05 * nx['a']) * self.k * math.sin(math.pi * clamp(u * 1.08)) ** 1.3
        dz = nx['p'].z - cur['p'].z
        zu = 1 - (1 - u) ** 2.6 if dz > 0.04 else u ** 2.6 if dz < -0.04 else u * u * (3 - 2 * u)      # up a step: lift first, then reach; down: reach, then lower
        p.z = lerp(a0.z, a1.z, zu) + lift
        pitch = lerp(-down * nx['a'], up * nx['strike'], ss(clamp((u - 0.12) / 0.8)))
        return p, lerp(cur['yaw'], nx['yaw'], ss(u)), pitch, False


# ------------------------------------------------------------------ the whole body
class Actor:
    """One person's performance: a Gait, smooth channels, reach keys for each hand, glances. pose(t) gives solve() its input."""
    CH = dict(crouch=0.0, pfwd=0.0, pside=0.0, pyaw=0.0, ppitch=0.0, proll=0.0, cyaw=0.0, cpitch=0.0, croll=0.0, hyaw=0.0, hpitch=0.0, hroll=0.0, swing=1.0, carryL=0.0, carryR=0.0, sway=1.0, toeL=0.0, toeR=0.0, life=1.0)

    def __init__(self, pos, yaw, t0, k=1.0, spf=15.0, seed=0.0):
        self.k, self.spf, self.seed = k, spf, seed
        self.g = Gait(pos, yaw, t0, k)
        self.ch = {}
        self.hand = {'L': [], 'R': []}
        self.looks = []
        self.show = None             # (first frame, last frame) on stage, or None = always

    def key(self, name, keys):
        assert name in self.CH, name
        self.ch[name] = Curve(keys)

    def c(self, name, t):
        return self.ch[name](t) if name in self.ch else self.CH[name]

    def reach(self, side, keys):
        """keys: (frame, spec[, ease]). spec None = the arm hangs and swings by itself. Otherwise dict(sp='w'|'c'|'p', pos=(x,y,z),
        pole=(x,y,z) in the chest frame or None, wrist=(pitch, yaw, roll) in degrees, arc=metres of lift at mid-move)."""
        self.hand[side] = sorted(keys, key=lambda q: q[0])

    def look(self, keys):
        """keys: (frame, world point or None). The head turns to the point (within what a neck can do); None = looks where it walks."""
        self.looks = sorted(keys, key=lambda q: q[0])

    # ---- pose
    def pose(self, t):
        g, k = self.g, self.k
        root, yaw = g.body(t)
        ph = g.phase(t); n0 = math.floor(ph + 1e-9); fr = ph - n0
        s_next = sgn(g.side_at(n0 + 1))           # the foot that lands next; the body rides over the other one meanwhile
        amp = clamp(g.speed(t))
        sw = math.sin(math.pi * fr)
        br = math.sin(2 * math.pi * (t / 100.0 + self.seed))                       # breath, 3.3 s
        idle = 1 - amp
        side = -s_next * sw * (0.055 - 0.03 * amp) * k * self.c('sway', t) + 0.004 * k * idle * math.sin(2 * math.pi * (t / 170.0 + self.seed * 1.7))
        co = math.cos(math.pi * fr) * (-s_next)   # +1 when the right foot has just landed in front
        pel = dict(dz=(STAND - 0.019 * amp * (1 + math.cos(2 * math.pi * fr)) - 0.004 * amp) * k - self.c('crouch', t),
                   side=side + self.c('pside', t), fwd=self.c('pfwd', t) + 0.012 * k * amp,
                   yaw=math.radians(5.5) * co * amp + self.c('pyaw', t), pitch=math.radians(2.0) * amp + self.c('ppitch', t),
                   roll=math.radians(3.2) * s_next * sw * amp + self.c('proll', t) + math.radians(1.2) * (-s_next) * sw * (1 - amp) * self.c('sway', t))
        cl = self.c('carryL', t); cr = self.c('carryR', t)
        chest = dict(yaw=-math.radians(11.0) * co * amp * (1 - 0.5 * max(cl, cr)) + self.c('cyaw', t),
                     pitch=math.radians(2.5) * amp + math.radians(0.7) * br * (0.4 + 0.6 * idle) + self.c('cpitch', t),
                     roll=-pel['roll'] * 1.5 + math.radians(4.0) * (cl - cr) + self.c('croll', t))
        head = dict(yaw=-chest['yaw'] - pel['yaw'] * 0.6 + self.c('hyaw', t), pitch=-chest['pitch'] * 0.8 - pel['pitch'] + self.c('hpitch', t) + math.radians(1.2) * amp * math.cos(2 * math.pi * (fr - 0.18)),
                    roll=-chest['roll'] * 0.6 - pel['roll'] * 0.5 + self.c('hroll', t))
        feet = {s: g.foot(s, t, self.spf, self.c('toe' + s, t)) for s in 'LR'}
        # arms: opposite the legs, a beat late; the forearm later still (drag), elbows never locked
        hang = {}
        for s in 'LR':
            late = math.cos(math.pi * (fr - 0.10)) * (-s_next)
            later = math.cos(math.pi * (fr - 0.22)) * (-s_next)
            a = -sgn(s) * late * math.radians(21) * amp * self.c('swing', t)
            carry = cl if s == 'L' else cr
            a = a * (1 - 0.75 * carry) + math.radians(3.0) * (1 - carry)
            b = math.radians(14) + math.radians(13) * amp * (1 - carry) * (0.5 - 0.5 * sgn(s) * later) - math.radians(9) * carry
            hang[s] = dict(sp='hang', a=a + math.radians(0.6) * br, b=b, out=0.035 + 0.05 * carry)
        return dict(root=root, yaw=yaw, pel=pel, chest=chest, head=head, feet=feet, hang=hang, hands={s: self._hand(s, t) for s in 'LR'},
                    look=self._look(t), k=k, t=t, breath=br * (0.4 + 0.6 * idle))

    def _hand(self, side, t):
        ks = self.hand[side]
        if not ks: return None
        if t <= ks[0][0]: return (ks[0][1], ks[0][1], 0.0)
        for a, b in zip(ks, ks[1:]):
            if t <= b[0]:
                return (a[1], b[1], ease((t - a[0]) / (b[0] - a[0]), b[2] if len(b) > 2 else 'oo'))
        return (ks[-1][1], ks[-1][1], 0.0)

    def _look(self, t):
        ks = self.looks
        if not ks: return None
        if t <= ks[0][0]: return (ks[0][1], ks[0][1], 0.0)
        for a, b in zip(ks, ks[1:]):
            if t <= b[0]: return (a[1], b[1], ss((t - a[0]) / (b[0] - a[0])))
        return (ks[-1][1], ks[-1][1], 0.0)


def _arm_target(spec, s, sh, chest, pelvis, head_yaw, k, t=0.0):
    """World hand point, pole (world) and wrist angles for one reach spec."""
    if spec.get('sp') == 'hang':
        a, b, out = spec['a'], spec['b'], spec['out']
        H = rz(head_yaw)
        el = Vector((sgn(s) * out, math.sin(a), -math.cos(a))) * (UARM * k)
        hd = el + Vector((-sgn(s) * 0.02, math.sin(a + b), -math.cos(a + b))) * (FARM * k)
        return sh + H @ hd, H @ Vector((sgn(s) * 0.25, -1.0, 0.1)), (0.0, 0.0, 0.0)
    p = spec['pos']
    p = Vector(p(t) if callable(p) else p)
    if spec['sp'] == 'c': p = chest @ (p * k)
    elif spec['sp'] == 'p': p = pelvis @ (p * k)
    pole = chest.to_3x3() @ Vector(spec.get('pole') or (sgn(s) * 0.45, -0.6, -0.65))
    return p, pole, spec.get('wrist', (0.0, 0.0, 0.0))


def solve(P):
    """Pose -> {part: world matrix}, plus 'J': joints for checks and props."""
    k = P['k']; pe = P['pel']
    H = rz(P['yaw'])
    feet = P['feet']
    hip_c = P['root'] + H @ Vector((pe['side'], pe['fwd'], 0)) + Vector((0, 0, pe['dz']))
    Rp = H.to_3x3() @ rot(pe['yaw'], pe['pitch'], pe['roll']).to_3x3()
    Lmax = (THIGH + SHIN) * k * 0.997
    for _ in range(3):                               # hips come down until both legs reach: knees bend instead of feet leaving the floor
        drop = 0.0
        for s in 'LR':
            h = hip_c + Rp @ Vector((sgn(s) * HIP_W * k, 0, 0)); a = feet[s][0]
            d = a - h; hor = math.hypot(d.x, d.y)
            if d.length > Lmax and hor < Lmax:
                drop = max(drop, (h.z - a.z) - math.sqrt(Lmax * Lmax - hor * hor))
        if drop <= 1e-5: break
        hip_c.z -= drop
    M = {}; J = {}
    pelvis = Rp.to_4x4(); pelvis.translation = hip_c; M['pelvis'] = pelvis
    ch = P['chest']
    chest = pelvis @ Matrix.Translation((0, 0, WAIST * k)) @ rot(ch['yaw'], ch['pitch'], ch['roll']); M['chest'] = chest
    fwd = Rp @ Vector((0, 1, 0))
    for s in 'LR':
        h = hip_c + Rp @ Vector((sgn(s) * HIP_W * k, 0, 0))
        a, fy, fp, planted = feet[s]
        ff = rz(fy) @ Vector((0, 1, 0))
        pole = (fwd * 0.6 + ff * 0.4 + Rp @ Vector((sgn(s) * 0.12, 0, 0)))
        knee, a2 = two_bone(h, a, THIGH * k, SHIN * k, pole)
        M['thigh' + s] = frame(h, knee - h, pole); M['shin' + s] = frame(knee, a2 - knee, pole)
        fm = rz(fy) @ Matrix.Rotation(fp, 4, 'X'); fm.translation = a2; M['foot' + s] = fm
        J['hip' + s], J['knee' + s], J['ank' + s] = h, knee, a2
        sh = chest @ Vector((sgn(s) * SH[0] * k, SH[1] * k, SH[2] * k))
        hs = P['hands'][s]
        args = (s, sh, chest, pelvis, P['yaw'] + pe['yaw'] * 0.5, k, P.get('t', 0.0))
        if hs is None:
            tg, pole, wr = _arm_target(P['hang'][s], *args)
        else:
            A = _arm_target(hs[0] or P['hang'][s], *args); B = _arm_target(hs[1] or P['hang'][s], *args); u = hs[2]
            tg = A[0].lerp(B[0], u); pole = A[1].lerp(B[1], u); wr = tuple(lerp(A[2][i], B[2][i], u) for i in range(3))
            arc = (hs[1] or hs[0] or {}).get('arc', 0.0)
            if arc and 0 < u < 1:
                tg = tg + (Vector((0, 0, 1)) * 0.7 + (tg - sh).normalized() * -0.3) * arc * k * math.sin(math.pi * u)
        elb, w = two_bone(sh, tg, UARM * k, FARM * k, pole)
        fw2 = chest.to_3x3() @ Vector((0, 1, 0))
        M['uarm' + s] = frame(sh, elb - sh, fw2); fa = frame(elb, w - elb, fw2); M['farm' + s] = fa
        hm = fa.to_3x3().to_4x4() @ rot(math.radians(wr[1]), math.radians(wr[0]), math.radians(wr[2])); hm.translation = w; M['hand' + s] = hm
        J['sh' + s], J['elb' + s], J['wri' + s] = sh, elb, w
    neck = chest @ Vector((0, 0, NECK * k))
    hy, hp, hr = P['head']['yaw'], P['head']['pitch'], P['head']['roll']
    if P.get('look'):
        a, b, u = P['look']
        def yp(tg):
            if tg is None: return (hy, hp)
            if isinstance(tg, str): tg = J[tg]
            d = chest.to_3x3().inverted() @ (Vector(tg) - (neck + Vector((0, 0, HEADC * k))))
            return (clamp(math.atan2(-d.x, d.y), -1.25, 1.25), clamp(-math.atan2(d.z, math.hypot(d.x, d.y)), -0.75, 0.6))
        (y0, p0), (y1, p1) = yp(a), yp(b)
        hy, hp = lerp(y0, y1, u), lerp(p0, p1, u)
    M['head'] = chest @ Matrix.Translation((0, 0, NECK * k)) @ rot(hy, hp, hr)
    J['hipc'], J['neck'], J['headc'] = hip_c, neck, M['head'] @ Vector((0, 0, HEADC * k))
    M['J'] = J
    return M


# ------------------------------------------------------------------ the painted figure
BASE = dict(k=1.0, sh=1.0, hip=1.0, belly=1.0, skin='#C6916B', hair='#3A2A1E', style='short', top='#6C8292', sleeve='short', bottom='#39424E', boot='#5A3F2A', belt=True, kneepads=False)


def build(name, look, M):
    """Build one figure. Returns {'seg': {part: empty}, 'k': scale, 'name': name}. Parts are made at the origin of their joint."""
    from lib import pbr, lathe, tube, blob, box, cyl, empty
    lk = dict(BASE); lk.update(look)
    p = name + '_'
    skin = pbr(p + 'skin', lk['skin'], 0.55); top = pbr(p + 'top', lk['top'], 0.8, bump=0.25, bscale=500)
    bot = pbr(p + 'bot', lk['bottom'], 0.85, bump=0.25, bscale=500); boot = pbr(p + 'boot', lk['boot'], 0.55)
    belt = pbr(p + 'belt', '#7A5230', 0.55); hair = pbr(p + 'hair', lk['hair'], 0.8)
    sh, hp, be = lk['sh'], lk['hip'], lk['belly']
    G = {s: [] for s in SEGS}
    sph = lambda nm, c, r, m, sq=(1, 1, 1): blob(p + nm, c, r, m, seed=1, sub=2, rough=0.0, squash=sq)
    skirt = lk.get('skirt')
    # pelvis (origin: between the hips)
    o = lathe(p + 'pelvis', [(0, -0.115), (0.11, -0.105), (0.175 * hp, -0.03), (0.188 * hp, 0.06), (0.182 * be, 0.16), (0.12, 0.2), (0, 0.205)], (0, 0, 0), bot, 28, pivot=(0, 0, 0))
    o.scale = (1, 0.7, 1); G['pelvis'].append(o)
    if lk.get('belt'):
        o = lathe(p + 'belt', [(0.184 * be, 0.085), (0.2 * be, 0.085), (0.2 * be, 0.15), (0.184 * be, 0.15)], (0, 0, 0), belt, 28, pivot=(0, 0, 0), ring=True); o.scale = (1, 0.72, 1)
        G['pelvis'] += [o, box(p + 'buckle', (-0.03, 0.128 * be, 0.095), (0.03, 0.146 * be, 0.14), M['brass'], 0.004)]
        if lk.get('pouch', True): G['pelvis'].append(box(p + 'pouch', (0.13, -0.17, -0.07), (0.25, -0.05, 0.11), belt, 0.02))
    # chest (origin: waist)
    o = lathe(p + 'chest', [(0, -0.09), (0.12, -0.08), (0.172 * be, -0.01), (0.186 * (0.5 * be + 0.5 * sh), 0.1), (0.196 * sh, 0.25), (0.176 * sh, 0.34), (0.09, 0.41), (0, 0.42)], (0, 0, 0), top, 28, pivot=(0, 0, 0))
    o.scale = (1, 0.7, 1); G['chest'].append(o)
    G['chest'] += [lathe(p + 'collar', [(0.062, 0.4), (0.1, 0.38), (0.105, 0.405), (0.066, 0.44)], (0, 0, 0), top, 20, pivot=(0, 0, 0), ring=True),
                   cyl(p + 'neck', (0, 0, 0.38), 0.05, 0.1, skin, bev=0)]
    if lk.get('bib'):
        G['chest'] += [box(p + 'bib', (-0.1, 0.105, -0.06), (0.1, 0.142, 0.2), bot, 0.012),
                       tube(p + 'strapL', [(-0.08, 0.13, 0.19), (-0.11, 0.07, 0.4), (-0.1, -0.1, 0.36), (-0.06, -0.135, 0.1)], 0.017, bot),
                       tube(p + 'strapR', [(0.08, 0.13, 0.19), (0.11, 0.07, 0.4), (0.1, -0.1, 0.36), (0.06, -0.135, 0.1)], 0.017, bot),
                       box(p + 'bibpocket', (-0.05, 0.136, 0.03), (0.05, 0.15, 0.12), bot, 0.008)]
    elif lk.get('open'):                 # an open cardigan or overshirt: the layer under it shows down the front
        und = pbr(p + 'under', lk['open'], 0.8)
        G['chest'].append(box(p + 'under', (-0.045, 0.1, -0.06), (0.045, 0.139 * sh, 0.36), und, 0.012))
    elif lk.get('check'):                # a check shirt, as a few stitched lines
        ln = pbr(p + 'check', lk['check'], 0.8)
        for z in (0.02, 0.13, 0.24):
            o = lathe(p + 'chk', [(0.19 * sh, z), (0.2 * sh, z), (0.2 * sh, z + 0.012), (0.19 * sh, z + 0.012)], (0, 0, 0), ln, 28, pivot=(0, 0, 0), ring=True); o.scale = (1, 0.71, 1); G['chest'].append(o)
        G['chest'].append(box(p + 'placket', (-0.012, 0.12, -0.05), (0.012, 0.141 * sh, 0.36), ln, 0.004))
    else:
        G['chest'].append(box(p + 'pocket', (0.05, 0.118 * sh, 0.12), (0.14, 0.135 * sh, 0.23), top, 0.008))
    # head (origin: base of the neck)
    G['head'] += [blob(p + 'headb', (0, 0.005, 0.165), 0.116, skin, seed=1, sub=3, rough=0.0, squash=(0.94, 1.0, 1.06)), sph('nose', (0, 0.118, 0.152), 0.017, skin)]
    for sx in (-0.042, 0.042):
        G['head'] += [sph('eye', (sx, 0.107, 0.18), 0.012, M['black']), sph('ear', (sx * 2.65, 0.0, 0.165), 0.026, skin, (0.5, 1, 1.2))]
    st = lk['style']
    hatted = st in ('cap', 'cap_pony', 'straw')
    if st != 'bald':
        G['head'].append(blob(p + 'hair', (0, -0.02, 0.152 if hatted else 0.178), 0.117 if hatted else 0.121, hair, seed=1, sub=3, rough=0.12 if st == 'curly' else 0.0,
                              squash=(0.97, 0.95, 0.9) if hatted else (1.08, 1.06, 1.0) if st == 'curly' else (1.0, 0.98, 0.93), detail=5.0))
    if st in ('cap', 'cap_pony'):
        capm = pbr(p + 'cap', lk.get('cap', '#2F4A6B'), 0.7)
        G['head'] += [lathe(p + 'cap', [(0.124, 0.195), (0.122, 0.24), (0.095, 0.287), (0.04, 0.308), (0, 0.31)], (0, 0.005, 0), capm, 24, pivot=(0, 0, 0)),
                      box(p + 'brim', (-0.09, 0.07, 0.197), (0.09, 0.215, 0.213), capm, 0.008)]
    if st == 'straw':
        hat = pbr(p + 'hat', lk.get('cap', '#D8BE84'), 0.85, bump=0.4, bscale=300)
        G['head'].append(lathe(p + 'hat', [(0.27, 0.2), (0.275, 0.208), (0.125, 0.225), (0.12, 0.29), (0.09, 0.322), (0, 0.33)], (0, 0.0, 0), hat, 32, pivot=(0, 0, 0)))
        G['head'].append(lathe(p + 'hatband', [(0.123, 0.226), (0.128, 0.226), (0.126, 0.252), (0.121, 0.252)], (0, 0, 0), pbr(p + 'band', '#7A4A3A', 0.7), 32, pivot=(0, 0, 0), ring=True))
    if st == 'bun': G['head'].append(sph('bun', (0, -0.085, 0.29), 0.055, hair))
    if st in ('pony', 'cap_pony', 'straw'):
        G['head'] += [sph('ponyk', (0, -0.125, 0.2), 0.035, hair), tube(p + 'pony', [(0, -0.125, 0.2), (0, -0.19, 0.13), (0, -0.175, 0.0), (0, -0.15, -0.06)], 0.03, hair)]
    if st == 'bob':
        G['head'].append(blob(p + 'bob', (0, -0.035, 0.13), 0.128, hair, seed=3, sub=3, rough=0.0, squash=(1.02, 0.9, 0.95)))
    if st == 'curly':
        for i, (x, y, z) in enumerate(((-0.1, -0.03, 0.2), (0.1, -0.03, 0.2), (0, -0.1, 0.24), (-0.07, -0.09, 0.12), (0.07, -0.09, 0.12), (0, 0.02, 0.29))):
            G['head'].append(blob(p + 'curl', (x, y, z), 0.062, hair, seed=i + 2, sub=2, rough=0.15, detail=4.0))
    if lk.get('beard'):
        G['head'].append(blob(p + 'beard', (0, 0.03, 0.105), 0.1, pbr(p + 'beardm', lk['beard'], 0.8), seed=4, sub=3, rough=0.03, squash=(0.92, 0.95, 0.75)))
    if lk.get('glasses'):
        gm = M['black']
        for sx in (-0.042, 0.042):
            G['head'].append(lathe(p + 'lens', [(0.024, 0), (0.03, 0), (0.03, 0.006), (0.024, 0.006)], (sx, 0.118, 0.18), gm, 16, axis='y', pivot=(0, 0, 0), ring=True))
    for s in 'LR':
        long = lk['sleeve'] == 'long'
        G['uarm' + s] += [sph('shoulder', (0, 0, 0), 0.066 * (0.5 + 0.5 * sh), top), tube(p + 'uarm', [(0, 0, 0), (0, 0, -UARM)], 0.056, top, smooth=False)]
        G['farm' + s] += [sph('elbow', (0, 0, 0), 0.055, top), tube(p + 'farm', [(0, 0, 0), (0, 0, -FARM)], 0.047 if long else 0.044, top if long else skin, smooth=False)]
        if not long: G['farm' + s].append(cyl(p + 'cuff', (0, 0, -0.05), 0.058, 0.035, top, bev=0.008))
        G['hand' + s] += [sph('wrist', (0, 0, 0), 0.044, top if long else skin), sph('hand', (0, 0.006, -0.055), 0.052, skin, (0.78, 1.0, 1.2)), sph('thumb', (-sgn(s) * 0.03, 0.04, -0.045), 0.02, skin)]
        G['thigh' + s] += [sph('hip', (0, 0, 0), 0.088 * hp, bot), tube(p + 'thigh', [(0, 0, 0), (0, 0, -THIGH)], 0.08 * (0.5 + 0.5 * hp), bot, smooth=False)]
        G['shin' + s] += [sph('knee', (0, 0, 0), 0.078, bot), tube(p + 'shin', [(0, 0, 0), (0, 0, -SHIN + 0.03)], 0.068, bot, smooth=False)]
        if lk.get('kneepads'): G['shin' + s].append(box(p + 'kneepad', (-0.06, 0.04, -0.07), (0.06, 0.092, 0.07), M['black'], 0.025))
        b_ = lathe(p + 'bootb', [(0, 0), (0.07, 0), (0.078, 0.03), (0.07, 0.1), (0.066, 0.2), (0, 0.2)], (0, 0, 0), boot, 16, pivot=(0, 0, 0))
        b_.scale = (1, 1.55, 1); b_.location = (0, 0.035, -ANK)
        G['foot' + s] += [b_, box(p + 'sole', (-0.075, -0.075, -ANK), (0.075, 0.15, -ANK + 0.022), M['black'], 0.01)]
    seg = {}
    for s_, objs in G.items():
        e = empty(p + s_, (0, 0, 0)); e.rotation_mode = 'QUATERNION'
        for o in objs:
            o.parent = e
        seg[s_] = e
    return dict(seg=seg, k=lk['k'], name=name, look=lk)


def apply(fig, Ms, prev=None):
    """Put a figure's parts where solve() says. Quaternions keep their sign from frame to frame (`prev`), so in-between blur is right."""
    k = fig['k']; out = {}
    for s_, e in fig['seg'].items():
        m = Ms[s_]
        q = m.to_quaternion()
        if prev and s_ in prev and q.dot(prev[s_]) < 0: q.negate()
        e.location = m.translation; e.rotation_quaternion = q; e.scale = (k, k, k)
        out[s_] = q.copy()
    return out


def show(fig, on):
    for e in fig['seg'].values():
        for o in e.children_recursive:
            o.hide_render = not on; o.hide_viewport = not on


def key(fig, f):
    for e in fig['seg'].values():
        e.keyframe_insert('location', frame=f); e.keyframe_insert('rotation_quaternion', frame=f)


def unkey(fig):
    for e in fig['seg'].values():
        e.animation_data_clear()
