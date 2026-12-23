"""Tests the graphics card and the processor, picks the faster one that draws the same picture, then draws the whole video clip by clip.
Safe to stop and start again: finished frames are kept. Everything it makes stays in this folder."""
import fcntl, glob, os, re, subprocess, sys, tarfile, time, json
os.chdir(os.path.dirname(os.path.abspath(__file__)))
PY = sys.executable; LOG = open('../log.txt', 'a', buffering=1)


def say(*a):
    m = time.strftime('%H:%M  ') + ' '.join(str(x) for x in a); print(m, flush=True); LOG.write(m + '\n')


def go(cmd, dev, limit=None):
    e = dict(os.environ, LAFTLY_DEV=dev); out = []
    p = subprocess.Popen([PY, '-u'] + cmd, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    t0 = time.time()
    for ln in p.stdout:
        LOG.write(ln); out.append(ln)
        if re.match(r'\d\d_\w+ \d+/\d+', ln): print('   ' + ln.strip(), end='\r', flush=True)
        if limit and time.time() - t0 > limit: p.kill()
    return p.wait(), ''.join(out)


def pack(name, files):
    """One bundle per finished clip in send/, so Claude can collect it."""
    os.makedirs('../send', exist_ok=True)
    with tarfile.open('../send/_part', 'w') as t:
        for f in files: t.add(f, name + '/' + os.path.basename(f))
    os.replace('../send/_part', '../send/' + name + '.tar')


lock = open('../lock', 'w')
try: fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
except OSError: print('Already drawing in another window. You can close this one.'); sys.exit(0)
pick = None
if os.path.exists('../device.json'):
    pick = json.load(open('../device.json'))
else:
    good = []
    for dev in ('OPTIX', 'CUDA', 'HIP', 'CPU'):
        if dev == 'CUDA' and any(g[0] == 'OPTIX' for g in good): continue
        say('testing', 'the processor' if dev == 'CPU' else 'the graphics card (%s)' % dev, '...')
        rc, out = go(['probe.py'], dev, 1500)
        m = re.search(r'RESULT (\w+) ([\d.]+) ([\d.]+)', out)
        if not m: say('  not usable'); continue
        sec, diff = float(m[2]), float(m[3])
        say('  %.0f seconds a frame, picture difference %.2f of 255' % (sec, diff))
        if diff < (99 if os.environ.get('LAFTLY_SMALL') else 1.5): good.append((dev, sec, diff))
    if not good: say('Nothing here draws the same picture. Stopped; Claude will look at the log.'); sys.exit(1)
    pick = min(good, key=lambda g: g[1]); json.dump(pick, open('../device.json', 'w'))
say('Using', pick[0], '- %.0f seconds a frame' % pick[1])
if pick[1] > 75: say('Slower than the machine already drawing. Stopped; nothing more to do here.'); sys.exit(0)
if os.environ.get('LAFTLY_SMALL'): sys.exit(0)
import ast
src = open('story.py').read(); names = re.findall(r"\('(\d\d_\w+)',\s*\d+,", src[src.index('CLIPS'):src.index('START')])
FR = os.path.abspath('../frames2'); os.makedirs('../done2', exist_ok=True); os.makedirs('../stills/raw', exist_ok=True)
first = ['06_carin', '12_finale', '13_idle_loop', '14_fix_gate']      # not drawn elsewhere yet
for nm in first + [n for n in names if n not in first]:
    if os.path.exists('../done2/' + nm): continue
    say('drawing', nm)
    for _ in range(3):
        rc, out = go(['story.py', '--res', '1200x800', '--spp', '28', '--root', FR, '--clips', nm], pick[0])
        if rc == 0: pack(nm, sorted(glob.glob(FR + '/' + nm + '/[0-9]*.png'))); open('../done2/' + nm, 'w').close(); break
    else: say('  trouble with', nm, '- moving on')
for f in ('stills2.jobs', 'pairs.jobs'):
    for j in open('../wip/' + f).read().replace('\n', ',').split(','):
        if not j.strip(): continue
        mk = '../done2/still_' + '_'.join(j.split(':')[:2])
        if os.path.exists(mk): continue
        say('drawing picture', j.split(':')[0], j.split(':')[1])
        if go(['stage.py', '--jobs', j.strip()], pick[0])[0] == 0: open(mk, 'w').close()
if glob.glob('../stills/raw/*.png'): pack('stills', sorted(glob.glob('../stills/raw/*.png')))
left = [n for n in names if not os.path.exists('../done2/' + n)]
say('ALL DONE. You can close this window.' if not left else 'Finished except ' + ', '.join(left) + '. Run it again.')
