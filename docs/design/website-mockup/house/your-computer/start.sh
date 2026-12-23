#!/usr/bin/env bash
# Draws the Laftly house video on this computer. Everything stays in this folder; delete the folder to remove it all.
set -e
cd "$(dirname "$(readlink -f "$0")")"
export UV_CACHE_DIR="$PWD/tools/cache" UV_PYTHON_INSTALL_DIR="$PWD/tools/python" UV_LINK_MODE=copy
if [ ! -x tools/uv ]; then
  echo "Getting the installer..."; mkdir -p tools
  curl -fsSL https://github.com/astral-sh/uv/releases/download/0.14.0/uv-x86_64-unknown-linux-gnu.tar.gz | tar xz -C tools --strip-components=1
fi
if [ ! -f tools/ready ]; then
  echo "Getting Blender, the free drawing program (a big download, once)..."
  tools/uv venv -q --clear --python 3.13 --managed-python tools/env
  tools/uv pip install -q --python tools/env/bin/python bpy==5.3.1 numpy==2.5.3 pillow
  touch tools/ready
fi
W=""; command -v systemd-inhibit >/dev/null && systemd-inhibit --what=sleep:idle true 2>/dev/null && W="systemd-inhibit --what=sleep:idle --who=Laftly --why=Drawing"
echo "Working. Leave this window open. Ctrl+C stops it; run the same line again to carry on."
exec $W nice -n 10 tools/env/bin/python -u src/run.py
