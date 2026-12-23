"""Draws two test frames on the device named by LAFTLY_DEV, compares them with the reference pictures, prints one RESULT line."""
import sys; sys.argv = ['x']
import os, time
import numpy as np
from PIL import Image
import stage, story
small = os.environ.get('LAFTLY_SMALL')
res = (300, 200) if small else (1200, 800); spp = 4 if small else 28
stage.build()
clips = {c[0]: c for c in story.CLIPS}; out = os.path.abspath('../test'); os.makedirs(out, exist_ok=True)
dev = os.environ.get('LAFTLY_DEV', 'CPU'); worst = 0.0; tt = []
for name, i in (('01_pushin', 0), ('03_van', 14)):
    n, cam = clips[name][1:3]
    st = story.pose(name, i, n, cam)
    t = time.time(); stage.render(out + '/_t.png', res, spp, seed=0); tt.append(time.time() - t)
    f = '%s/%s_%s_%04d.png' % (out, dev, name, i)
    stage.finish(stage.over_page(out + '/_t.png'), f, story.hz_of(st, cam, res))
    ref = Image.open('../ref/%s_%04d.png' % (name, i)).convert('RGB').resize(res)
    d = np.abs(np.asarray(Image.open(f).convert('RGB'), float) - np.asarray(ref, float)).mean()
    worst = max(worst, d)
print('RESULT %s %.1f %.3f' % (dev, tt[-1], worst), flush=True)      # the second frame: the first one includes one-time loading
