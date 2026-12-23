#!/bin/bash
# Draw and finish the Laftly film ending (two timbers make the L of "Laftly"). Run from this folder.
#   ./make_ending.sh                       this machine's processor
#   LAFTLY_DEV=OPTIX ./make_ending.sh      the NVIDIA card (restarts, then falls back to the processor by itself if the card runs out of memory, as timbers.py does)
#   LAFTLY_SRC=/path/to/laftly-video/src   if timbers.py is not in ../hero4/src
#   HOME_FRAME=/path/to/last_frame_of_12_finale.png   the picture the ending leaves from (default: last frame of the present film)
#   L_END=wood|ink|green                   what the L is in the last frame (default wood)
# Resumable: finished frames are skipped. One Blender at a time (it waits for render.lock when that file exists).
set -e
cd "$(dirname "$0")"
LOCK=../hero4/wip/render.lock
if [ -e "$LOCK" ] && command -v flock >/dev/null; then RUN="flock $LOCK"; else RUN=""; fi
$RUN python3 -u ending.py --res 1200x800 --spp 96 --out frames
HOME_FRAME=${HOME_FRAME:-wip/home_last.png}
L_END=${L_END:-wood}
mkdir -p final
for L in en es none; do
  python3 ending_post.py --src frames --size 1200x800 --lang $L --l $L_END --home "$HOME_FRAME" --out final/c_$L
  ffmpeg -v error -y -framerate 30 -i final/c_$L/f_%04d.png -vf "tpad=stop_mode=clone:stop_duration=3" -c:v libx264 -crf 16 -preset slow -pix_fmt yuv420p -movflags +faststart final/15_ending_$L.mp4
  cp final/c_$L/f_0180.png final/ending_still_$L.png
done
python3 ending_post.py --src frames --size 1200x800 --mode site --l $L_END --home "$HOME_FRAME" --out final/c_site
ffmpeg -v error -y -framerate 30 -i final/c_site/f_%04d.png -c:v libx264 -crf 18 -preset slow -pix_fmt yuv420p -movflags +faststart final/15_ending_site.mp4
echo "done: final/15_ending_en.mp4  final/15_ending_es.mp4  final/15_ending_none.mp4  final/15_ending_site.mp4  final/ending_still_*.png"
