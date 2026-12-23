"""Flat finishing for the ending: the pan off the home, the dust, the settle, the letters "aftly", the slogan.

  python3 ending_post.py --src rough  --size 960x640  --lang en   --home wip/home_last.png --out wip/c_en
  python3 ending_post.py --src frames --size 1200x800 --lang es   --home <last frame of 12_finale> --out final/c_es
  --lang none  = the word, no slogan          --mode site = the word, held 1.2 s, then the same pan back to the home (the page's version)
  --l wood|ink|green  = what the L is in the last frame (default wood)

Reads e_NNNN.png (RGBA, shadow in alpha) and e_NNNN_page.png from --src; missing frames use the nearest one (the rough has every 2nd).
Writes PNG frames f_NNNN.png to --out. Frame numbers are the ending's own, 30 a second: see ending.py. After 124:
 124-139 the wooden L, alone and still            139-167 a, f, t, l, y are set down, left to right
 160-165 the five close up to the L, a small settle
 164-180 the slogan                               180 = the still that holds"""
import sys, os, re, io, argparse
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter
HERE = os.path.dirname(os.path.abspath(__file__))
PAGE = np.array((0xF7, 0xF5, 0xF0), np.float32)
GREEN, INK = '#245849', '#1E2926'
LAND_U, LAND_B, CLOSED, LAST, END = 26, 56, 106, 124, 180
A0, A_STEP, A_LEN = 139, 4, 12              # "aftly": first letter starts, frames between letters, frames each takes to come down
N0, N1 = 160, 165                           # the five letters close up to the L
S0, S1 = 164, 180                           # the slogan
WORD_W, CAP_Y, WORD_CX = 0.64, 0.45, (6.9 + 262.4) / 2      # the same layout as ending.py
SHADOW = 0.14                               # the faint contact shadow the flat letters keep, so they sit on the same table as the wood
L_END = 'wood'                              # 'wood' = the L stays timber to the last frame; 'ink' or 'green' = it turns into the flat letter (frames 166-178)
SLOGAN = {'en': 'Good work starts with a good fit.', 'es': 'El buen trabajo empieza cuando todo encaja.'}
STACKED = os.path.join(HERE, '..', 'logo', 'svg', 'laftly-logo-stacked-color.svg')
SERIF_WOFF = os.path.join(HERE, '..', 'site3', 'assets', 'fonts', 'newsreader.woff2')


def ease(t, a=0.0, b=1.0):
    t = min(1.0, max(0.0, (t - a) / (b - a))); return t * t * t * (t * (6 * t - 15) + 10)


def serif(px):
    ttf = os.path.join(HERE, 'wip', 'newsreader.ttf')
    if not os.path.exists(ttf):
        from fontTools.ttLib import TTFont
        os.makedirs(os.path.dirname(ttf), exist_ok=True)
        f = TTFont(SERIF_WOFF); f.flavor = None; f.save(ttf)
    return ImageFont.truetype(ttf, px)


def svg_png(svg, w, h):
    import cairosvg
    return Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg.encode(), output_width=w, output_height=h))).convert('RGBA')


def letters():
    """The wordmark's own outlines, one path per letter, from the logo file. Units: baseline 0, cap height 70, y down."""
    src = open(STACKED).read()
    d = re.findall(r'<path fill="#1E2926"[^>]*d="([^"]+)"', src)[0]
    sub = re.findall(r'M[^M]*', d)
    pick = lambda *heads: ''.join(x for x in sub if x.startswith(heads))
    return {'L': pick('M6.9 0V-70'), 'a': pick('M75.9 1.2', 'M79.1 -9.2'), 'f': pick('M116.3 0'), 't': pick('M170.3 0'), 'l': pick('M187.4 0'), 'y': pick('M217 22')}


class Art:
    def __init__(s, W, H, lang):
        s.W, s.H = W, H
        s.u = u = WORD_W * W / 255.5                               # pixels per unit of the wordmark
        s.ax, s.yb = W / 2 - WORD_CX * u, CAP_Y * H + 35 * u       # where the wordmark's origin and baseline fall
        G = letters()
        one = lambda d, fill: svg_png('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d"><path fill="%s" transform="translate(%f %f) scale(%f)" d="%s"/></svg>'
                                      % (W, H, fill, s.ax, s.yb, u, d), W, H)
        s.L = {'ink': one(G['L'], INK), 'green': one(G['L'], GREEN)}
        s.glyph = []
        for ch in 'aftly':
            im = one(G[ch], INK); bb = im.getbbox()
            s.glyph.append((im, ((bb[0] + bb[2]) / 2, (bb[1] + bb[3]) / 2)))
        s.slogan = None
        if lang in SLOGAN:
            t = SLOGAN[lang]; px = round(0.066 * H)
            im = Image.new('RGBA', (W, round(0.13 * H)), (0, 0, 0, 0)); dr = ImageDraw.Draw(im)
            f = serif(px); tw = dr.textlength(t, font=f)
            if tw > 0.72 * W:                                       # the Spanish line is longer: same measure, smaller letters
                f = serif(round(px * 0.72 * W / tw)); tw = dr.textlength(t, font=f)
            dr.text(((W - tw) / 2, 0.012 * H), t, font=f, fill=INK)
            s.slogan = im; s.sy = round(s.yb + 22 * u + 0.055 * H)


def set_down(img, art, f, W, H):
    """"aftly": each letter is lowered onto the page from above, left to right, the way the timbers were: seen from straight above that
    is a letter a little too large whose shadow runs in under it. Then the five close up to the L by a hair, and the table takes it."""
    u = art.u
    gx = 1.5 * u * (1 - ease(f, N0, N1))
    for i, (im, (cx, cy)) in enumerate(art.glyph):
        t0 = A0 + A_STEP * i
        if f < t0: continue
        p = ease(f, t0, t0 + A_LEN); vis = min(1.0, (f - t0 + 1) / 4.0)
        lay = im
        if p < 1:
            z = 1 / (1 + 0.06 * (1 - p))
            lay = im.transform((W, H), Image.AFFINE, (z, 0, cx - z * cx, 0, z, cy - z * cy), Image.BICUBIC)
        off = u * (0.35 + 5.0 * (1 - p))
        sh = np.asarray(lay.getchannel('A').filter(ImageFilter.GaussianBlur(u * (0.35 + 2.2 * (1 - p))))).astype(np.float32) / 255
        sh = np.roll(sh, (round(off * 0.8), round(off + gx)), (0, 1)) * (SHADOW + 0.10 * (1 - p)) * vis
        img = img * (1 - sh[..., None]) + np.array((70, 66, 60), np.float32) * sh[..., None]
        img = over(img, lay, gx, 0, vis)
    return img


def over(base, rgba, dx=0.0, dy=0.0, op=1.0):
    """base float HxWx3; rgba PIL; whole-pixel offset."""
    a = np.asarray(rgba).astype(np.float32) / 255
    a = np.roll(a, (round(dy), round(dx)), (0, 1)) if (dx or dy) else a
    al = a[..., 3:4] * op
    return base * (1 - al) + a[..., :3] * 255 * al


class Plates:
    def __init__(s, src, W, H):
        s.dir, s.W, s.H = src, W, H
        s.have = sorted(int(n[2:6]) for n in os.listdir(src) if re.fullmatch(r'e_\d{4}\.png', n))
        s.cache = {}
    def get(s, f):
        n = min(s.have, key=lambda x: (abs(x - f), x))
        if n not in s.cache:
            im = Image.open(os.path.join(s.dir, 'e_%04d.png' % n)).convert('RGBA')
            if im.size != (s.W, s.H): im = im.resize((s.W, s.H), Image.LANCZOS)
            a = np.asarray(im).astype(np.float32) / 255
            al = a[..., 3:4]; obj = np.clip((al[..., 0] - 0.9) / 0.1, 0, 1)             # soft matte of the wood itself (the shadow is below 0.9)
            pg = Image.open(os.path.join(s.dir, 'e_%04d_page.png' % n)).convert('RGB')     # flattened by timbers.flatten at full size
            if pg.size != (s.W, s.H): pg = pg.resize((s.W, s.H), Image.LANCZOS)
            rgb = np.asarray(pg).astype(np.float32)
            if len(s.cache) > 6: s.cache.pop(next(iter(s.cache)))
            s.cache[n] = (rgb, obj)
        return s.cache[n]


def dust(rgb, obj_now, piece, age, W):
    """A breath of dust squeezed out along the line where a timber has just met the ground. piece = that timber's mask at landing."""
    if age < 0 or age > 22: return rgb
    m = piece > 0.5
    below = np.zeros_like(m); below[:-1] = m[1:]
    edge = m & ~below                                             # bottom outline = the contact line in this view
    t = age / 22.0
    im = Image.fromarray((edge * 255).astype('uint8'))
    im = im.filter(ImageFilter.MaxFilter(7)).filter(ImageFilter.GaussianBlur(W * (0.005 + 0.02 * t)))
    d = np.asarray(im).astype(np.float32) / 255
    d = np.roll(d, -round(W * 0.004 * t), 0)
    d = np.clip(d * 3.0, 0, 1) * 0.7 * (1 - t) ** 1.3 * min(1.0, age / 1.5 + 0.4)
    out = rgb * (1 - d[..., None]) + np.array((198, 178, 150), np.float32) * d[..., None]
    o = obj_now[..., None]
    return out * (1 - o) + rgb * o                                # the wood stays in front of its own dust


def shift(img, dx, dy):
    """Sub-frame slide of a full canvas, page colour coming in behind."""
    im = Image.fromarray(np.clip(img + 0.5, 0, 255).astype('uint8'))
    return np.asarray(im.transform(im.size, Image.AFFINE, (1, 0, -dx, 0, 1, -dy), Image.BICUBIC, fillcolor=tuple(int(c) for c in PAGE))).astype(np.float32)


def zoom(img, sc, cx, cy, W, H):
    """Scale a canvas about the frame centre and put that centre at (cx, cy)."""
    im = Image.fromarray(np.clip(img + 0.5, 0, 255).astype('uint8'))
    a = 1 / sc
    return np.asarray(im.transform((W, H), Image.AFFINE, (a, 0, W / 2 - a * cx, 0, a, H / 2 - a * cy), Image.BICUBIC, fillcolor=tuple(int(c) for c in PAGE))).astype(np.float32)


def timber_frame(P, f, W):
    rgb, obj = P.get(f)
    pu = P.get(LAND_U)[1]
    rgb = dust(rgb, obj, pu, f - LAND_U, W)
    if f >= LAND_B and f - LAND_B <= 22:
        pb = np.clip(P.get(LAND_B)[1] - pu, 0, 1)
        rgb = dust(rgb, obj, pb, f - LAND_B, W)
    for land, amp in ((LAND_U, 0.6), (LAND_B, 0.6), (CLOSED, 0.4)):   # the table takes the weight: two frames, a pixel or two
        k = f - land
        if k in (0, 1, 2): rgb = shift(rgb, 0, W * 0.003 * amp * (1.0, -0.4, 0.15)[k])
    return rgb


def pan(home, tim, s, W, ds=0.0):
    """One table: the home leaves to the left while the timbers come in from the right. s = 0 home, 1 timbers.
    ds = how far s moves in half a frame (the shutter): the picture is smeared sideways by that much, like a real pan."""
    dx = round(W * (1 - min(1.0, max(0.0, s))))
    c = np.empty_like(home); c[:] = PAGE
    if dx > 0: c[:, :dx] = home[:, W - dx:]
    if dx < W: c[:, dx:] = tim[:, :W - dx]
    n = int(round(abs(ds) * W))
    if n > 1:
        pad = np.concatenate([np.repeat(c[:, :1], n, 1), c, np.repeat(c[:, -1:], n, 1)], 1)
        cs = np.cumsum(pad, 1, dtype=np.float64)
        lo = n - n // 2
        c = ((cs[:, lo + n:lo + n + W] - cs[:, lo:lo + W]) / n).astype(np.float32)
    return c


def main():
    global L_END
    ap = argparse.ArgumentParser()
    ap.add_argument('--src', default='rough'); ap.add_argument('--size', default='960x640'); ap.add_argument('--lang', default='en')
    ap.add_argument('--mode', default='film'); ap.add_argument('--home', required=True); ap.add_argument('--out', required=True)
    ap.add_argument('--only', default=''); ap.add_argument('--l', default=L_END)
    a = ap.parse_args(); L_END = a.l
    W, H = (int(x) for x in a.size.split('x'))
    lang = 'none' if a.mode == 'site' else a.lang
    art = Art(W, H, lang); P = Plates(os.path.join(HERE, a.src), W, H)
    home = np.asarray(Image.open(a.home).convert('RGB').resize((W, H), Image.LANCZOS)).astype(np.float32)
    os.makedirs(a.out, exist_ok=True)
    page = np.empty((H, W, 3), np.float32); page[:] = PAGE
    wood = P.get(LAST)[0]
    flat = over(page.copy(), art.L[L_END]) if L_END in art.L else None
    HOLD = N1 + 36
    end = END if a.mode == 'film' else HOLD + 27
    want = [int(x) for x in a.only.split(',')] if a.only else range(end + 1)
    for f in want:
        if f <= LAST:
            img = timber_frame(P, f, W)
            if f < 27: img = pan(home, img, ease(f, 0, 27), W, ease(f + 0.25, 0, 27) - ease(f - 0.25, 0, 27))
        else:
            img = wood
            if flat is not None:
                c = ease(f, 166, 178); img = wood * (1 - c) + flat * c
            img = set_down(img, art, min(f, HOLD), W, H)
            if f in (N1, N1 + 1): img = shift(img, 0, W * 0.0018 * (1.0, -0.4)[f - N1])
            if art.slogan is not None:
                q = ease(f, S0, S1)
                if q > 0: img = over(img, _place(art.slogan, 0, art.sy, W, H), 0, round((1 - q) * H * 0.008), q)
            if a.mode == 'site' and f > HOLD:
                img = pan(home, img, 1 - ease(f, HOLD, HOLD + 27), W, ease(f + 0.25, HOLD, HOLD + 27) - ease(f - 0.25, HOLD, HOLD + 27))
        Image.fromarray(np.clip(img + 0.5, 0, 255).astype('uint8')).save(os.path.join(a.out, 'f_%04d.png' % f))
    print('done', a.out, end)


def _place(layer, x, y, W, H):
    c = Image.new('RGBA', (W, H), (0, 0, 0, 0)); c.paste(layer, (x, y)); return c


if __name__ == '__main__':
    main()
