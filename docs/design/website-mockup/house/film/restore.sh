#!/bin/sh
# Lays the film's working files out in a new folder, so edit.py and web.py run there.  sh restore.sh /some/new/folder
set -e
H=$(cd "$(dirname "$0")" && pwd); W=$1; mkdir -p "$W/runway/film/clips" "$W/runway/film/web" "$W/runway/new" "$W/fonts"
cp "$H"/clips/*.mp4 "$W/runway/film/clips/"; cp "$H/shots.json" "$H/score.mp3" "$W/runway/film/"; cp "$H/kit/dm.ttf" "$W/fonts/"
ffmpeg -v error -y -i "$H/kit/score2t.flac" "$W/runway/film/score2t.wav"
mkdir -p "$W/runway/film/cut"; for f in logo slogan; do cp "$H/kit/cut-$f.png" "$W/runway/film/cut/$f.png"; done
cp "$H"/tools/*.py "$W/runway/"; cp "$H"/edit.py "$H"/web.py "$H"/phone.py "$H"/dark.py "$W/runway/"; cp "$H/tools/r39.py" "$W/r39.py"
cp -r "$H/../../site" "$W/site3"
sed -i "s#/tmp/claude-0/s/471770139541/scratchpad#$W#g" "$W"/runway/*.py "$W/r39.py"
echo "ready: cd $W/runway && python3 edit.py && python3 web.py"
