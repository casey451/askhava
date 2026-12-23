"""Quiet flat type for the candidate last frames: the wordmark where a look has none in the scene, and the slogan.
  python3 looks_type.py PREFIX LANG     ->  looks/<PREFIX><look>_<lang>.png for every rendered look"""
import sys, os, re, io
import numpy as np
from PIL import Image, ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, 'v1_mark'))
LOGO = os.path.join(HERE, '..', 'logo', 'svg', 'laftly-logo-color.svg')
SLOGAN = {'en': 'Good work starts with a good fit.', 'es': 'El buen trabajo empieza cuando todo encaja.'}
LU = 1.0 / (446 * 0.22556); WX, WY = 119.7, 80.0
INK, PALE = (30, 41, 38), (244, 238, 226)


def serif(px):
    ttf = os.path.join(HERE, 'wip', 'newsreader.ttf')
    if not os.path.exists(ttf):
        from fontTools.ttLib import TTFont
        f = TTFont(os.path.join(HERE, '..', 'site3', 'assets', 'fonts', 'newsreader.woff2')); f.flavor = None; f.save(ttf)
    return ImageFont.truetype(ttf, px)


def word_layer(W, H, ox, oy, u, rgb):
    import cairosvg
    d = re.findall(r'<path fill="#1E2926"[^>]*d="([^"]+)"', open(LOGO).read())[0]
    svg = '<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d"><path fill="rgb(%d,%d,%d)" transform="translate(%f %f) scale(%f)" d="%s"/></svg>' % (W, H, *rgb, ox, oy, u, d)
    return Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg.encode()))).convert('RGBA')


def slogan_layer(W, H, text, x, y, width, rgb, op=0.92, align='left'):
    px = 10; f = serif(px)
    d = ImageDraw.Draw(Image.new('RGBA', (8, 8)))
    px = max(8, round(px * width / d.textlength(text, font=f))); f = serif(px)
    im = Image.new('RGBA', (W, H), (0, 0, 0, 0)); dr = ImageDraw.Draw(im)
    tw = dr.textlength(text, font=f)
    if align == 'centre': x = x - tw / 2
    dr.text((x, y), text, font=f, fill=rgb + (round(255 * op),))
    return im


def finish(look, src, lang, W=None):
    im = Image.open(src).convert('RGB'); W, H = im.size
    dark = look.startswith('dusk'); col = PALE if dark else INK
    if look == 'sun_obl':
        u = 0.2 * W / 262.4                                   # the word is a fifth of the frame wide
        ox, oy = 0.085 * W, 0.80 * H
        lay = word_layer(W, H, ox - 6.9 * u, oy, u, col); im.paste(lay, (0, 0), lay)
        sl = slogan_layer(W, H, SLOGAN[lang], ox, oy + 9 * u, (262.4 - 6.9) * u * (1.0 if lang == 'en' else 1.22), col, 0.88)
        im.paste(sl, (0, 0), sl); return im
    fw = 382.1 * LU / 0.58; ppm = W / fw                      # the top-down lockup camera of looks.py
    cxw = (382.1 / 2 - 223 * 0.22556) * LU
    X = lambda lx: W / 2 + ((lx - 223 * 0.22556) * LU - cxw) * ppm
    Y = lambda ly: H / 2 - ((199.5 * 0.22556 - ly) * LU + 0.30) * ppm
    u = LU * ppm
    if look.endswith('top'):
        lay = word_layer(W, H, X(WX), Y(WY), u, col); im.paste(lay, (0, 0), lay)
    x0, x1 = X(WX + 6.9), X(WX + 262.4)
    sl = slogan_layer(W, H, SLOGAN[lang], x0, Y(WY + 30), (x1 - x0) * (1.0 if lang == 'en' else 1.2), col, 0.9 if dark else 0.92)
    im.paste(sl, (0, 0), sl); return im


if __name__ == '__main__':
    pre, lang = sys.argv[1], sys.argv[2]
    for look in ('sun_phys', 'sun_top', 'sun_obl', 'dusk_phys'):
        for n in ('%s%s_page.png' % (pre, look), '%s%s.png' % (pre, look)):
            p = os.path.join(HERE, 'looks', n)
            if os.path.exists(p) and not n.endswith('_page.png'):
                finish(look, p, lang).save(os.path.join(HERE, 'looks', '%sT_%s_%s.png' % (pre, look, lang))); break
