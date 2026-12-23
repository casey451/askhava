#!/bin/bash
# Resumable long render. Every other frame first (a complete 15 fps film), then the rest. Re-run until it prints ALL DONE.
cd /tmp/claude-0/s/471770139541/scratchpad/hero4/src || exit 1
exec 9>../wip/render.lock; flock -n 9 || { echo already running; exit 0; }
python3 - <<'P'
import glob,os
from PIL import Image
for f in glob.glob('../frames_story/*/*.png'):
    try: Image.open(f).load()
    except Exception: print('bad',f); os.remove(f)
P
end=$((SECONDS+6900))
run() { left=$((end-SECONDS)); [ $left -lt 120 ] && return 1; timeout $left "$@" >> ../wip/story_final.log 2>&1; }
mkdir -p ../wip/stills_done
stills() {   # each still once, with the marks in; skipped when its marker exists
  for j in $(tr ',' ' ' < ../wip/stills2.jobs) $(tr ',' ' ' < ../wip/pairs.jobs); do
    m=../wip/stills_done/$(echo $j | cut -d: -f1,2 | tr : _); [ -f $m ] && continue
    run python3 -u stage.py --jobs $j || return 1; touch $m
  done; }
run python3 -u story.py --res 1200x800 --spp 28 --step 2 && stills && run python3 -u story.py --res 1200x800 --spp 28 --step 1 && echo ALL DONE || echo "not finished, run again"
echo frames: $(ls ../frames_story/*/0*.png | wc -l)
