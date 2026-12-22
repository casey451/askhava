"""Builds every Laftly logo file from one set of geometry. Run: python3 build.py
Needs: fonttools, brotli, skia-pathops, pillow, cairosvg. The slogan is read from slogan.txt."""
import math, pathlib, re, sys
import cairosvg, pathops
from PIL import Image
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

HERE = pathlib.Path(__file__).resolve().parent
FONTS = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE.parents[1] / "design" / "fonts"
GREEN, IVORY, INK, WHITE, BLACK = "#245849", "#F7F5F0", "#1E2926", "#FFFFFF", "#000000"

# The mark: two timbers, as corner points with a rounding radius each, in a 446 by 399 box.
UPRIGHT = [(1, 72.4, 78.7), (198.8, -33.2, 50), (198.8, 163.3, 8), (97.8, 215.2, 15.7),
           (97.8, 293.5, 11.6), (162, 320.8, 4.2), (162, 412, 25.5), (1, 343.2, 66.5)]
BEAM = [(133, 244.9, 5), (446, 108.7, 53), (446, 251.2, 41.5), (196, 373.7, 2), (196, 293, 11), (133, 266, 5)]
W, H = 446, 399


def num(v):
    return f"{v:.2f}".rstrip("0").rstrip(".") if v else "0"


def rounded(points):
    out = []
    for i, (x, y, r) in enumerate(points):
        px, py, _ = points[i - 1]
        qx, qy, _ = points[(i + 1) % len(points)]
        a, b = math.hypot(px - x, py - y), math.hypot(qx - x, qy - y)
        u, w = ((px - x) / a, (py - y) / a), ((qx - x) / b, (qy - y) / b)
        t = r / math.tan(math.acos(u[0] * w[0] + u[1] * w[1]) / 2)
        sweep = 1 if u[0] * w[1] - u[1] * w[0] < 0 else 0
        start = (x + u[0] * t, y + u[1] * t)
        end = (x + w[0] * t, y + w[1] * t)
        out.append(f"{'L' if out else 'M'}{num(start[0])} {num(start[1])}A{num(r)} {num(r)} 0 0 {sweep} {num(end[0])} {num(end[1])}")
    return "".join(out) + "Z"


MARK = rounded(UPRIGHT) + rounded(BEAM)


def text(string, font_file, size, tracking=0.0):
    """Outlined text: path data with the baseline at y = 0, its width and its real vertical extent."""
    font = TTFont(FONTS / font_file)
    upm, cmap, hmtx, glyphs = font["head"].unitsPerEm, font.getBestCmap(), font["hmtx"], font.getGlyphSet()
    scale, x, path = size / upm, 0.0, pathops.Path()
    for ch in string:
        name = cmap[ord(ch)]
        glyphs[name].draw(TransformPen(path.getPen(glyphSet=glyphs), (scale, 0, 0, -scale, x, 0)))
        x += hmtx[name][0] * scale + tracking * size
    path.simplify(fix_winding=True)
    pen = SVGPathPen(None, ntos=num)
    path.draw(pen)
    x0, y0, x1, y1 = path.bounds
    return {"d": pen.getCommands(), "x0": x0, "x1": x1, "y0": y0, "y1": y1}


def svg(w, h, body, title, bg=None):
    back = f'<rect width="{num(w)}" height="{num(h)}" fill="{bg}"/>' if bg else ""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {num(w)} {num(h)}" role="img">'
            f"<title>{title}</title>{back}{body}</svg>\n")


def g(d, fill, x=0.0, y=0.0, s=1.0):
    return f'<path fill="{fill}" transform="translate({num(x)} {num(y)}) scale({s:.5g})" d="{d}"/>'


def save(rel, content):
    p = HERE / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(content)
    return p


def horizontal(mark, word, pad=0.0, bg=None):
    m, t = 90 / H, text("Laftly", "dm-sans-latin-700-normal.woff2", 100, -0.035)
    mw, gap = W * m, 26
    cap = 70  # DM Sans capital height at 100
    base = 45 + cap / 2
    w, h = mw + gap + t["x1"] - t["x0"], max(90, base + t["y1"])
    body = g(MARK, mark, pad, pad, m) + g(t["d"], word, pad + mw + gap - t["x0"], pad + base)
    return svg(w + 2 * pad, h + 2 * pad, body, "Laftly", bg)


def wordmark(fill):
    t = text("Laftly", "dm-sans-latin-700-normal.woff2", 100, -0.035)
    return svg(t["x1"] - t["x0"], t["y1"] - t["y0"], g(t["d"], fill, -t["x0"], -t["y0"]), "Laftly")


def stacked(mark, word, slogan=None, soft=None, bg=None, pad=0.0):
    t = text("Laftly", "dm-sans-latin-700-normal.woff2", 100, -0.035)
    m = 120 / H
    tag = text(slogan, "gelasio-latin-500-normal.woff2", 40) if slogan else None
    tw = t["x1"] - t["x0"]
    w = max(W * m, tw, tag["x1"] - tag["x0"] if tag else 0)
    base = 120 + 28 - t["y0"]
    h = base + t["y1"]
    body = g(MARK, mark, pad + (w - W * m) / 2, pad, m) + g(t["d"], word, pad + (w - tw) / 2 - t["x0"], pad + base)
    if tag:
        tb = h + 26 - tag["y0"]
        body += g(tag["d"], soft or word, pad + (w - tag["x1"] + tag["x0"]) / 2 - tag["x0"], pad + tb)
        h = tb + tag["y1"]
    return svg(w + 2 * pad, h + 2 * pad, body, f"Laftly. {slogan}" if slogan else "Laftly", bg)


def with_slogan(mark, word, slogan, bg=None, size=(1200, 630)):
    """The logo over the slogan, centred on a canvas: the social share image."""
    t = text("Laftly", "dm-sans-latin-700-normal.woff2", 118, -0.035)
    tag = text(slogan, "gelasio-latin-500-normal.woff2", 68)
    m = 134 / H
    row = W * m + 36 + t["x1"] - t["x0"]
    x = (size[0] - row) / 2
    body = g(MARK, mark, x, 188, m) + g(t["d"], word, x + W * m + 36 - t["x0"], 296)
    body += g(tag["d"], word, (size[0] - tag["x1"] - tag["x0"]) / 2, 432)
    return svg(*size, body, f"Laftly. {slogan}", bg)


def icon(bg, fill, radius, share=0.6):
    s = 1024 * share / W
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" role="img"><title>Laftly</title>'
            f'<rect width="1024" height="1024" rx="{radius}" fill="{bg}"/>'
            + g(MARK, fill, (1024 - W * s) / 2, (1024 - H * s) / 2, s) + "</svg>\n")


def png(src, rel, width):
    out = HERE / rel
    out.parent.mkdir(parents=True, exist_ok=True)
    cairosvg.svg2png(url=str(src), write_to=str(out), output_width=width)
    Image.open(out).save(out, optimize=True)  # drops everything but the pixels
    return out


def main():
    slogan = (HERE / "slogan.txt").read_text().strip()
    looks = {"color": (GREEN, INK), "reversed": (WHITE, WHITE), "black": (BLACK, BLACK), "evergreen": (GREEN, GREEN)}
    for look, (m, w) in looks.items():
        if look != "evergreen":
            save(f"svg/laftly-logo-{look}.svg", horizontal(m, w))
            save(f"svg/laftly-logo-stacked-{look}.svg", stacked(m, w))
            save(f"svg/laftly-logo-slogan-{look}.svg", stacked(m, w, slogan))
        if look != "color":
            save(f"svg/laftly-mark-{look}.svg", svg(W, H, g(MARK, m), "Laftly"))
            save(f"svg/laftly-wordmark-{look}.svg", wordmark(w))
    save("svg/laftly-wordmark-ink.svg", wordmark(INK))
    save("svg/laftly-app-icon.svg", icon(GREEN, WHITE, 0))
    save("svg/laftly-app-icon-light.svg", icon(IVORY, GREEN, 0))
    save("svg/laftly-app-icon-rounded.svg", icon(GREEN, WHITE, 224))
    save("svg/laftly-share-image.svg", with_slogan(GREEN, INK, slogan, IVORY))
    s = HERE / "svg"
    for name, width in {"laftly-logo-color": 2000, "laftly-logo-reversed": 2000, "laftly-logo-black": 2000,
                        "laftly-logo-stacked-color": 1200, "laftly-logo-slogan-color": 1600,
                        "laftly-logo-slogan-reversed": 1600, "laftly-mark-evergreen": 1024,
                        "laftly-mark-reversed": 1024, "laftly-app-icon": 1024, "laftly-app-icon-light": 1024,
                        "laftly-share-image": 1200}.items():
        png(s / f"{name}.svg", f"png/{name}.png", width)
    for px in (180, 192, 512):
        png(s / "laftly-app-icon.svg", f"png/laftly-app-icon-{px}.png", px)
    Image.open(HERE / "png/laftly-app-icon.png").save(HERE / "png/favicon.ico", sizes=[(16, 16), (32, 32), (48, 48)])
    for name in ("laftly-logo-color", "laftly-logo-reversed", "laftly-logo-black", "laftly-logo-slogan-color",
                 "laftly-mark-evergreen"):
        out = HERE / f"pdf/{name}.pdf"
        out.parent.mkdir(exist_ok=True)
        cairosvg.svg2pdf(url=str(s / f"{name}.svg"), write_to=str(out))


if __name__ == "__main__":
    main()
