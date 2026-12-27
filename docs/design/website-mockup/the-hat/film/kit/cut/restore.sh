#!/bin/sh
# Unpacks the film's shots into f/ so comp2.py can draw from them. Run from this folder.
set -e
mkdir -p f
for v in shots/*.mp4; do
  n=$(basename "$v" .mp4)
  if [ "$n" = e ]; then
    ffmpeg -y -v error -i "$v" -q:v 2 -start_number 1031 f/e_%04d.jpg
  else
    ffmpeg -y -v error -i "$v" -q:v 2 -start_number 0 "f/${n}_%03d.jpg"
  fi
done
