"""Flat finishing for the ending: the pan off the home, the dust, the settle, wood to evergreen, the word and the slogan.

  python3 ending_post.py --src rough  --size 960x640  --lang en   --home wip/home_last.png --out wip/c_en
  python3 ending_post.py --src frames --size 1200x800 --lang es   --home <last frame of 12_finale> --out final/c_es
  --lang none  = mark only, no word, no slogan (text-free master: a page can set real text over it)
  --mode site  = mark only, held 1.2 s, then the same pan back to the home (the page's version)

Reads e_NNNN.png (RGBA, shadow in alpha) from --src; missing frames use the nearest one (the rough has every 2nd).
Writes PNG frames f_NNNN.png to --out; encode with ffmpeg (see STORYBOARD.md, drawing plan).
Frame numbers are the ending's own, 30 a second: see ending.py. After 129:
 129-140 the wooden mark, held still             140-156 the wood takes the logo's evergreen
 146-168 the mark rises to its place in the logo 160-174 the word Laftly
 168-184 the slogan                              184 = the still that holds (identical to the vector logo)"""
import sys, os, re, io, argparse
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter
HERE = os.path.dirname(os.path.abspath(__file__))
PAGE = np.array((0xF7, 0xF5, 0xF0), np.float32)
GREEN, INK = '#245849', '#1E2926'
LAND_U, LAND_B, CLOSED, LAST, END = 26, 58, 112, 129, 184
C0, C1, M0, M1, W0, W1, S0, S1 = 140, 156, 146, 168, 160, 174, 168, 184     # colour, move, word, slogan
FW_M = (1 / 0.672) * 0.9 * 1.5                 # metres across the 3:2 frame (ending.py)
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


class Art:
    def __init__(s, W, H, lang):
        s.W, s.H = W, H
        src = open(STACKED).read()
        d = re.search(r'<path fill="#245849"[^>]*d="([^"]+)"', src).group(1)
        u = W / (FW_M * 446.0)                                     # pixels per unit of the mark's own drawing
        s.big = svg_png('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d"><path fill="%s" transform="translate(%f %f) scale(%f) translate(-223 -199.5)" d="%s"/></svg>'
                        % (W, H, GREEN, W / 2, H / 2, u, d), W, H)
        hl = round(0.52 * H); k = hl / 242.0; wl = round(255.5 * k)
        s.x0, s.y0 = (W - wl) // 2, round((0.125 if lang in SLOGAN else 0.2) * H)
        logo = np.asarray(svg_png(src, wl, hl)).copy()
        logo[:round(134 * k)] = 0                                  # keep the word only; the mark is the wood
        s.word = Image.fromarray(logo)
        s.sf = 0.30075 * k / u
        s.cx, s.cy = s.x0 + (60.68 + 223 * 0.30075) * k, s.y0 + 199.5 * 0.30075 * k
        s.slogan = None
        if lang in SLOGAN:
            t = SLOGAN[lang]; px = round(0.062 * H)
            im = Image.new('RGBA', (W, round(0.12 * H)), (0, 0, 0, 0)); dr = ImageDraw.Draw(im)
            f = serif(px); tw = dr.textlength(t, font=f)
            if tw > 0.7 * W:                                        # the Spanish line is longer: same measure, smaller letters
                f = serif(round(px * 0.7 * W / tw)); tw = dr.textlength(t, font=f)
            dr.text(((W - tw) / 2, 0.012 * H), t, font=f, fill=INK)
            s.slogan = im; s.sy = s.y0 + hl + round(0.05 * H)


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
    for land, amp in ((LAND_U, 1.0), (LAND_B, 1.0), (CLOSED, 0.6)):   # the table takes the weight: two frames, a pixel or two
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
    ap = argparse.ArgumentParser()
    ap.add_argument('--src', default='rough'); ap.add_argument('--size', default='960x640'); ap.add_argument('--lang', default='en')
    ap.add_argument('--mode', default='film'); ap.add_argument('--home', required=True); ap.add_argument('--out', required=True)
    ap.add_argument('--only', default='')
    a = ap.parse_args()
    W, H = (int(x) for x in a.size.split('x'))
    lang = 'none' if a.mode == 'site' else a.lang
    art = Art(W, H, lang); P = Plates(os.path.join(HERE, a.src), W, H)
    home = np.asarray(Image.open(a.home).convert('RGB').resize((W, H), Image.LANCZOS)).astype(np.float32)
    os.makedirs(a.out, exist_ok=True)
    page = np.empty((H, W, 3), np.float32); page[:] = PAGE
    flat_big = over(page.copy(), art.big)
    wood = P.get(LAST)[0]
    HOLD = C1 + 36
    end = END if a.mode == 'film' else HOLD + 27
    want = [int(x) for x in a.only.split(',')] if a.only else range(end + 1)
    for f in want:
        if f <= LAST:
            img = timber_frame(P, f, W)
            if f < 27: img = pan(home, img, ease(f, 0, 27), W, ease(f + 0.25, 0, 27) - ease(f - 0.25, 0, 27))
        else:
            c = ease(f, C0, C1)
            img = wood * (1 - c) + flat_big * c
            if a.mode == 'film' and lang in SLOGAN:
                m = ease(f, M0, M1)
                if m > 0:
                    sc = 1 + (art.sf - 1) * m
                    img = zoom(img, sc, W / 2 + (art.cx - W / 2) * m, H / 2 + (art.cy - H / 2) * m, W, H)
                w = ease(f, W0, W1)
                if w > 0: img = over(img, _place(art.word, art.x0, art.y0, W, H), 0, round((1 - w) * H * 0.012), w)
                if art.slogan is not None:
                    q = ease(f, S0, S1)
                    if q > 0: img = over(img, _place(art.slogan, 0, art.sy, W, H), 0, round((1 - q) * H * 0.008), q)
            elif f > HOLD:
                img = pan(home, flat_big, 1 - ease(f, HOLD, HOLD + 27), W, ease(f + 0.25, HOLD, HOLD + 27) - ease(f - 0.25, HOLD, HOLD + 27))
        Image.fromarray(np.clip(img + 0.5, 0, 255).astype('uint8')).save(os.path.join(a.out, 'f_%04d.png' % f))
    print('done', a.out, end)


def _place(layer, x, y, W, H):
    c = Image.new('RGBA', (W, H), (0, 0, 0, 0)); c.paste(layer, (x, y)); return c


if __name__ == '__main__':
    main()
