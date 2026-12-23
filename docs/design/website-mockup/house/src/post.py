"""Shared finishing: a restrained lamp bloom (halation), used for stills and frames alike."""
import numpy as np
from PIL import Image, ImageFilter


def bloom(im, amount=0.22, thresh=0.80):
    a = np.asarray(im.convert('RGB')).astype(np.float32) / 255.0
    lum = a.max(axis=2)
    m = np.clip((lum - thresh) / (1 - thresh), 0, 1) ** 2
    # only warm, saturated highlights (lamps, glow, headlights) bloom; the ivory page and white walls do not
    sat = (a.max(axis=2) - a.min(axis=2))
    m *= np.clip((sat - 0.10) / 0.25, 0, 1)
    src = Image.fromarray((a * m[..., None] * 255).astype('uint8'))
    W = im.size[0]
    b = np.asarray(src.filter(ImageFilter.GaussianBlur(W * 0.012))).astype(np.float32) / 255.0
    b2 = np.asarray(src.filter(ImageFilter.GaussianBlur(W * 0.04))).astype(np.float32) / 255.0
    o = 1 - (1 - a) * (1 - amount * 1.6 * b) * (1 - amount * 1.2 * b2)
    return Image.fromarray(np.clip(o * 255 + 0.5, 0, 255).astype('uint8'))
