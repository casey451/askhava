#!/bin/bash
# Split with Casey's computer: stills here first, then the car clip. Resumable.
cd /tmp/claude-0/s/471770139541/scratchpad/hero4/src || exit 1
exec 9>../wip/render.lock; flock -n 9 || { echo already running; exit 0; }
end=$((SECONDS+6900))
run() { left=$((end-SECONDS)); [ $left -lt 120 ] && return 1; timeout $left "$@" >> ../wip/story_final.log 2>&1; }
mkdir -p ../wip/stills_done
for j in $(tr ',' ' ' < ../wip/stills2.jobs) $(tr ',' ' ' < ../wip/pairs.jobs); do
  m=../wip/stills_done/$(echo $j | cut -d: -f1,2 | tr : _); [ -f $m ] && continue
  run python3 -u stage.py --jobs $j || { echo "not finished, run again"; exit; }; touch $m
done
run python3 -u story.py --res 1200x800 --spp 28 --step 1 --clips 06_carin && echo ALL DONE || echo "not finished, run again"
