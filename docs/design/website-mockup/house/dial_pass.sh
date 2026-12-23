#!/bin/bash
# dial colours, one process at a time; resumable; picks up newly arrived frames on the next run
cd /tmp/claude-0/s/471770139541/scratchpad/hero4/src || exit 1
exec 9>../wip/render.lock; flock 9
timeout 6900 python3 -u dialfix.py --clips 13_idle_loop,12_finale,14_fix_gate,01_pushin,11_fix_ac,10_fix_lamps,08_fix_heater,07_pullback >> ../wip/dial.log 2>&1; echo rc $?; ls ../frames_story_predial/*/ 2>/dev/null | grep -c png
