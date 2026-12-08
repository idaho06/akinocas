#!/usr/bin/env bash
# Run Derive 3.14 headless in DOSBox-X (flatpak) and capture its results.
#
# Usage: derive.sh [-k KEYS] [-s SHOT.png] [-w SECONDS] [-n] INPUT.MTH
#
#   INPUT.MTH  expressions to load (Derive .MTH syntax, one per line); loaded as IN.MTH
#   -k KEYS    DOSBox-X AUTOTYPE key names typed after loading (default: "s enter",
#              i.e. Simplify the highlighted = last expression). Examples of names:
#              a..z 0..9 enter esc space tab up down left right period comma minus.
#   -s SHOT    also save a screenshot (PNG, trimmed) of the final screen
#   -w SECONDS timeout waiting for Derive's output (default 60)
#   -n         no save: type only KEYS, wait SECONDS (-w, default 60) and take the -s
#              screenshot, to see a prompt or form in the middle of a command
#
# After KEYS the script types Transfer Save Derive OUT.MTH and prints that file (the
# whole algebra window, linear syntax, with ;Simp(#n)-style annotations) to stdout.
#
# Env: DERIVE_DIR = folder holding DERIVE.EXE (default ~/tmp/dosbox/DERIV314).
# Needs: flatpak com.dosbox_x.DOSBox-X, xvfb-run, ImageMagick (only for -s).
set -euo pipefail

keys="s enter"
shot=""
timeout=60
save="t s d o u t period m t h enter"
while getopts "k:s:w:n" opt; do
  case $opt in
    k) keys=$OPTARG ;;
    s) shot=$OPTARG ;;
    w) timeout=$OPTARG ;;
    n) save="" ;;
    *) sed -n '2,22p' "$0" >&2; exit 2 ;;
  esac
done
shift $((OPTIND - 1))
[[ $# -eq 1 ]] || { sed -n '2,22p' "$0" >&2; exit 2; }
input=$1
derive_dir=${DERIVE_DIR:-$HOME/tmp/dosbox/DERIV314}
[[ -f $derive_dir/DERIVE.EXE ]] || { echo "DERIVE.EXE not found in $derive_dir" >&2; exit 1; }

work=$(mktemp -d "${TMPDIR:-/tmp}/derive.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/c"
cp -r "$derive_dir" "$work/c/DERIVE"
# DOS line endings
sed 's/\r*$/\r/' "$input" > "$work/c/DERIVE/IN.MTH"

cat > "$work/run.conf" <<EOF
[sdl]
output=surface
[dosbox]
machine=svga_s3
memsize=16
[cpu]
core=dynamic
cycles=fixed 300000
[mixer]
nosound=true
[speaker]
pcspeaker=false
[autoexec]
mount c "$work/c"
c:
cd DERIVE
autotype -w 3 -p 0.15 $keys $save
DERIVE IN.MTH
EOF

out="$work/c/DERIVE/OUT.MTH"
# Runs inside xvfb-run: start DOSBox-X, wait for OUT.MTH, screenshot, stop.
driver='
flatpak run --filesystem="$WORK" com.dosbox_x.DOSBox-X -conf "$WORK/run.conf" -nopromptfolder &
pid=$!
for ((i = 0; i < TIMEOUT * 2; i++)); do [[ -s $OUT ]] && break; sleep 0.5; done
sleep 1
import -window root "$WORK/shot.png" 2>/dev/null || true
kill $pid 2>/dev/null || true
wait $pid 2>/dev/null || true
# Killing `flatpak run` can leave DOSBox-X running inside its sandbox: stop the app too.
flatpak kill com.dosbox_x.DOSBox-X 2>/dev/null || true
'
WORK=$work OUT=$out TIMEOUT=$timeout env -u WAYLAND_DISPLAY \
  xvfb-run -a -s "-screen 0 1024x768x24" bash -c "$driver" > "$work/dosbox.log" 2>&1 || true

if [[ -n $shot && -f $work/shot.png ]]; then
  magick "$work/shot.png" -trim +repage "$shot"
fi
if [[ -z $save ]]; then
  [[ -n $shot ]] && echo "screenshot: $shot"
  exit 0
fi
if [[ ! -s $out ]]; then
  echo "Derive produced no OUT.MTH within ${timeout}s (keys: $keys)" >&2
  [[ -n $shot ]] && echo "screenshot: $shot" >&2
  exit 1
fi
tr -d '\r\032' < "$out"
