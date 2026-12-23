"""Raw RGBA renders (../stills/raw) -> finished stills on the page colour, web-sized hero images and two layout mock-ups."""
import os, sys, glob, io
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image, ImageDraw, ImageFont

PAGE = (0xF7, 0xF5, 0xF0)
HERE = os.path.dirname(os.path.abspath(__file__))
ST = os.path.join(HERE, '..', 'stills'); WEB = os.path.join(HERE, '..', 'web')


def feather(W, H, rad=0.16, soft=0.085, wide=False):
    if wide: rad, soft = 0.05, 0.03
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    r = rad * min(W, H); s = soft * min(W, H)
    qx = np.abs(xx - (W - 1) / 2) - ((W - 1) / 2 - r); qy = np.abs(yy - (H - 1) / 2) - ((H - 1) / 2 - r)
    d = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r
    t = np.clip(-d / s, 0, 1)
    return t * t * (3 - 2 * t)


def finish(png, out):
    import post
    a = np.asarray(Image.open(png).convert('RGBA')).astype(np.float32) / 255.0
    pg = np.array(PAGE, np.float32) / 255.0
    rgb = a[..., :3] * a[..., 3:4] + pg * (1 - a[..., 3:4])
    im = post.bloom(Image.fromarray(np.clip(rgb * 255 + 0.5, 0, 255).astype('uint8')))
    b = np.asarray(im).astype(np.float32)
    fe = feather(im.size[0], im.size[1], wide=os.path.basename(png).startswith(('hero', 'home_')))[..., None]
    im = Image.fromarray(np.clip(b * fe + np.array(PAGE, np.float32) * (1 - fe) + 0.5, 0, 255).astype('uint8'))
    im.save(out)
    return im


def webp_under(im, path, budget):
    for q in range(92, 40, -2):
        buf = io.BytesIO(); im.save(buf, 'WEBP', quality=q, method=6)
        if buf.tell() <= budget:
            break
    open(path, 'wb').write(buf.getvalue())
    return q, buf.tell()


def font(size, bold=False):
    for f in ('/usr/share/fonts/truetype/dejavu/DejaVuSerif%s.ttf' % ('-Bold' if bold else ''), '/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf'):
        if os.path.exists(f):
            return ImageFont.truetype(f, size)
    return ImageFont.load_default()


def main():
    os.makedirs(WEB, exist_ok=True)
    out = {}
    for f in sorted(glob.glob(os.path.join(ST, 'raw', '*.png'))):
        n = os.path.basename(f)
        if n.endswith('_page.png'):
            continue
        out[n[:-4]] = finish(f, os.path.join(ST, n))
    # web hero images carry real alpha (model + soft shadow), so they sit on the page with no rectangle at any colour depth
    def rgba(name, size):
        raw = np.asarray(Image.open(os.path.join(ST, 'raw', name + '.png')).convert('RGBA').resize(size, Image.LANCZOS)).astype(np.float32) / 255
        C = np.asarray(out[name].resize(size, Image.LANCZOS)).astype(np.float32) / 255
        al = raw[..., 3:4] * feather(size[0], size[1], wide=True)[..., None]
        P = np.array(PAGE, np.float32) / 255
        F = np.where(al > 0.004, (C - P * (1 - al)) / np.maximum(al, 0.004), 0)
        return Image.fromarray((np.clip(np.dstack([F, al]), 0, 1) * 255 + 0.5).astype('uint8'), 'RGBA')
    for nm, size, bud in (('hero', (1200, 800), 130e3), ('hero', (720, 480), 90e3), ('home_wrong', (1200, 800), 130e3), ('home_wrong', (720, 480), 90e3)):
        tag = ('hero' if nm == 'hero' else 'wrong') + ('_d' if size[0] > 1000 else '_m')
        print(tag, webp_under(rgba(nm, size), os.path.join(WEB, tag + '.webp'), bud))
    def on_page(path, size):
        im = Image.open(path).convert('RGBA').resize(size, Image.LANCZOS)
        bg = Image.new('RGBA', size, PAGE + (255,)); bg.alpha_composite(im); return bg.convert('RGB')
    # layout mock-ups (placeholder words only, to judge the composition)
    c = Image.new('RGB', (1440, 900), PAGE)
    c.paste(on_page(os.path.join(WEB, 'hero_d.webp'), (880, 587)), (548, 170))
    dr = ImageDraw.Draw(c)
    dr.text((96, 300), 'Good work starts\nwith a good fit.', fill=(27, 43, 38), font=font(58, True), spacing=10)
    dr.text((98, 470), 'Explain the job once. Compare clear quotes\nfrom local businesses. Choose one, or none.', fill=(70, 80, 76), font=font(20), spacing=8)
    dr.rounded_rectangle((96, 560, 330, 616), 28, fill=(0x24, 0x58, 0x49)); dr.text((132, 577), 'Start with your ZIP', fill=PAGE, font=font(18))
    dr.text((96, 40), 'Laftly', fill=(0x24, 0x58, 0x49), font=font(26, True))
    c.save(os.path.join(ST, 'layout_desktop_1440x900.png'))
    p = Image.new('RGB', (780, 1688), PAGE)
    p.paste(on_page(os.path.join(WEB, 'hero_m.webp'), (780, 520)), (0, 190))
    dr = ImageDraw.Draw(p)
    dr.text((48, 50), 'Laftly', fill=(0x24, 0x58, 0x49), font=font(44, True))
    dr.text((48, 800), 'Good work starts\nwith a good fit.', fill=(27, 43, 38), font=font(72, True), spacing=12)
    dr.text((50, 1010), 'Explain the job once. Compare clear\nquotes from local businesses.\nChoose one, or none.', fill=(70, 80, 76), font=font(34), spacing=12)
    dr.rounded_rectangle((48, 1200, 732, 1310), 55, fill=(0x24, 0x58, 0x49)); dr.text((250, 1234), 'Start with your ZIP', fill=PAGE, font=font(34))
    p.save(os.path.join(ST, 'layout_phone_390x844@2x.png'))
    # contact sheet of the scenes
    names = ['heater', 'garage', 'fan', 'lamps', 'ac', 'gate']
    if all(k + '_broken' in out and k + '_fixed' in out for k in names):
        w, h = 400, 320
        out = {k: v.resize((800, 640)) if v.size != (800, 640) else v for k, v in out.items() if k.split('_')[0] in names}
        sh = Image.new('RGB', (4 * w, 3 * h), PAGE)
        for i, k in enumerate(names):
            sh.paste(out[k + '_broken'].resize((w, h), Image.LANCZOS), ((i % 2) * 2 * w, (i // 2) * h))
            sh.paste(out[k + '_fixed'].resize((w, h), Image.LANCZOS), ((i % 2) * 2 * w + w, (i // 2) * h))
        sh.save(os.path.join(ST, 'contact_sheet.png'))


if __name__ == '__main__':
    main()
