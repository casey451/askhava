"""Story frames -> clips named exactly as the final ones, plus one joined film.
  python3 encode_story.py --animatic     # ../frames_animatic (15 fps) -> ../web/animatic/*.mp4 + story_animatic.mp4
  python3 encode_story.py                # ../frames_story (30 fps)    -> ../web/story/*_d.mp4 (960x640), *_m.mp4 (600x400), .webm, posters
H.264 High@4.0 yuv420p, key frame first and every half second, no audio, faststart. Loops hold whole periods (frame N is not repeated)."""
import os, sys, glob, subprocess, shutil, tempfile, json, argparse
HERE = os.path.dirname(os.path.abspath(__file__))
COL = ['-color_primaries', 'bt709', '-color_trc', 'bt709', '-colorspace', 'bt709', '-color_range', 'tv']


def run(cmd):
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def enc(files, out, size, fps, crf, codec='h264'):
    tmp = tempfile.mkdtemp(dir=os.path.join(HERE, '..', 'wip'))
    for i, f in enumerate(files):
        os.symlink(os.path.abspath(f), os.path.join(tmp, '%04d.png' % i))
    vf = 'scale=%d:%d:flags=lanczos+accurate_rnd+full_chroma_int:in_range=pc:out_range=tv:out_color_matrix=bt709,format=yuv420p' % size
    g = str(max(1, fps // 2))
    if codec == 'h264':
        c = ['-c:v', 'libx264', '-profile:v', 'high', '-level', '4.0', '-preset', 'veryslow', '-crf', str(crf), '-g', g, '-keyint_min', g,
             '-sc_threshold', '0', '-bf', '2', '-movflags', '+faststart']
    else:
        c = ['-c:v', 'libvpx-vp9', '-b:v', '0', '-crf', str(crf + 10), '-g', g, '-row-mt', '1', '-cpu-used', '1']
    run(['ffmpeg', '-y', '-framerate', str(fps), '-i', os.path.join(tmp, '%04d.png'), '-vf', vf] + c + ['-an'] + COL + [out])
    shutil.rmtree(tmp)
    return os.path.getsize(out)


def main():
    ap = argparse.ArgumentParser(); ap.add_argument('--animatic', action='store_true'); ap.add_argument('--crf', type=int, default=24)
    a = ap.parse_args()
    src = os.path.join(HERE, '..', 'frames_animatic' if a.animatic else 'frames_story')
    dst = os.path.join(HERE, '..', 'web', 'animatic' if a.animatic else 'story'); os.makedirs(dst, exist_ok=True)
    fps = 15 if a.animatic else 30
    sizes = {'': (480, 320)} if a.animatic else {'': (1200, 800), '.m': (800, 534)}
    rep, joined = {}, []
    order = lambda p: {'14': 11.5}.get(os.path.basename(p)[:2], float(os.path.basename(p)[:2]))
    for d in sorted(glob.glob(os.path.join(src, '[0-9][0-9]_*')), key=order):
        name = os.path.basename(d)
        files = sorted(glob.glob(os.path.join(d, '[0-9]*.png')))
        if not files:
            continue
        loop = name.endswith('loop')
        joined += (files * (4 if name.startswith('02') else 2) if loop else files[:-1] if not name.startswith('13') else files)
        for suf, size in sizes.items():
            b = enc(files, os.path.join(dst, name + suf + '.mp4'), size, fps, a.crf)
            rep[name + suf] = dict(frames=len(files), seconds=round(len(files) / fps, 2), mp4_bytes=b)
            if not a.animatic:
                rep[name + suf]['webm_bytes'] = enc(files, os.path.join(dst, name + suf + '.webm'), size, fps, a.crf, 'vp9')
            run(['ffmpeg', '-y', '-i', os.path.join(dst, name + suf + '.mp4'), '-frames:v', '1', '-c:v', 'libwebp', '-quality', '90', os.path.join(dst, name + suf + '.webp')])
        print(name, rep.get(name + list(sizes)[0]), flush=True)
    size = list(sizes.values())[0]
    b = enc(joined, os.path.join(dst, 'story_animatic.mp4' if a.animatic else 'story_all.mp4'), size, fps, a.crf)
    rep['joined'] = dict(frames=len(joined), seconds=round(len(joined) / fps, 2), mp4_bytes=b)
    json.dump(rep, open(os.path.join(dst, 'manifest.json'), 'w'), indent=1)
    print('joined', rep['joined'])


if __name__ == '__main__':
    main()
