"""Frames -> web clips. For each scene:
  NN_in    = turn-in + goes-wrong (frames of `in` then `brk`)     NN_loopB = broken loop
  NN_fix   = put right                                             NN_loopF = running loop (fan, ac only)
  NN_out   = the turn-in played backwards (same pixels, so home is reached exactly)
Each as H.264 High@4.0 yuv420p 30 fps MP4 (hardware-decoded everywhere) and VP9 WebM, desktop 800x640 and phone 640x512,
key frame first and every 15 frames, no audio, faststart; plus a poster that is the decoded first frame.
Quality is the highest CRF-quality that fits the byte budget (binary search).

  python3 encode.py            # all scenes found in ../frames  ->  ../web/
"""
import os, sys, glob, subprocess, shutil, json, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
FR = os.path.join(HERE, '..', 'frames'); WEB = os.path.join(HERE, '..', 'web')
SIZES = {'d': (800, 640), 'm': (640, 512)}
ORDER = ['heater', 'garage', 'fan', 'lamps', 'ac', 'gate']
BUDGET = {  # bytes, per size
    'd': dict(in_first=400e3, in_=300e3, loopB=160e3, fix=260e3, loopF=140e3, out=220e3),
    'm': dict(in_first=400e3, in_=230e3, loopB=110e3, fix=180e3, loopF=100e3, out=170e3),
}
COL = ['-color_primaries', 'bt709', '-color_trc', 'bt709', '-colorspace', 'bt709', '-color_range', 'tv']


def run(cmd):
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def frames_of(scene, clip):
    return sorted(glob.glob(os.path.join(FR, scene, clip, '[0-9]*.png')))


def stage_list(files, tmp):
    for f in glob.glob(os.path.join(tmp, '*.png')):
        os.remove(f)
    for i, f in enumerate(files):
        os.symlink(os.path.abspath(f), os.path.join(tmp, '%04d.png' % i))


def vf(size):
    w, h = size
    return 'scale=%d:%d:flags=lanczos+accurate_rnd+full_chroma_int:in_range=pc:out_range=tv:out_color_matrix=bt709,format=yuv420p' % (w, h)


def h264(tmp, out, size, crf):
    run(['ffmpeg', '-y', '-framerate', '30', '-i', os.path.join(tmp, '%04d.png'), '-vf', vf(size), '-c:v', 'libx264', '-profile:v', 'high',
         '-level', '4.0', '-preset', 'veryslow', '-crf', str(crf), '-g', '15', '-keyint_min', '15', '-sc_threshold', '0', '-bf', '2',
         '-x264-params', 'open-gop=0:aq-mode=3:deblock=-1,-1', '-an', '-movflags', '+faststart'] + COL + [out])


def vp9(tmp, out, size, crf):
    run(['ffmpeg', '-y', '-framerate', '30', '-i', os.path.join(tmp, '%04d.png'), '-vf', vf(size), '-c:v', 'libvpx-vp9', '-b:v', '0',
         '-crf', str(crf), '-g', '15', '-row-mt', '1', '-deadline', 'good', '-cpu-used', '1', '-an'] + COL + [out])


def fit(fn, tmp, out, size, budget, lo, hi):
    """lowest CRF (best quality) whose file fits the budget"""
    best = None
    while lo <= hi:
        mid = (lo + hi) // 2
        fn(tmp, out + '.try', size, mid)
        if os.path.getsize(out + '.try') <= budget:
            best = mid; shutil.copy(out + '.try', out); hi = mid - 1
        else:
            lo = mid + 1
    if best is None:
        fn(tmp, out, size, hi + 6); best = hi + 6
    if os.path.exists(out + '.try'):
        os.remove(out + '.try')
    return best, os.path.getsize(out)


def main():
    os.makedirs(WEB, exist_ok=True)
    tmp = tempfile.mkdtemp(dir=os.path.join(HERE, '..', 'wip'))
    report = {}
    for n, scene in enumerate(ORDER, 1):
        fin, fbrk = frames_of(scene, 'in'), frames_of(scene, 'brk')
        if not fin:
            continue
        sets = {'in': fin + fbrk[1:], 'loopB': frames_of(scene, 'loopB'), 'fix': frames_of(scene, 'fix'),
                'loopF': frames_of(scene, 'loopF'), 'out': fin[::-1]}
        for clip, files in sets.items():
            if not files:
                continue
            stage_list(files, tmp)
            for sk, size in SIZES.items():
                key = 'in_first' if (clip == 'in' and n == 1) else ('in_' if clip == 'in' else clip)
                base = os.path.join(WEB, '%02d_%s_%s_%s' % (n, scene, clip, sk))
                q1, b1 = fit(h264, tmp, base + '.mp4', size, BUDGET[sk][key], 17, 34)
                q2, b2 = fit(vp9, tmp, base + '.webm', size, BUDGET[sk][key] * 0.8, 20, 48)
                # poster = the decoded first frame of the mp4 (so still and video match to the pixel)
                run(['ffmpeg', '-y', '-i', base + '.mp4', '-frames:v', '1', '-c:v', 'libwebp', '-quality', '90', base + '.webp'])
                report[os.path.basename(base)] = dict(frames=len(files), seconds=round(len(files) / 30, 2), mp4=b1, crf=q1, webm=b2, vp9_crf=q2)
                print(os.path.basename(base), report[os.path.basename(base)], flush=True)
    json.dump(report, open(os.path.join(WEB, 'manifest.json'), 'w'), indent=1)
    shutil.rmtree(tmp)


if __name__ == '__main__':
    main()
