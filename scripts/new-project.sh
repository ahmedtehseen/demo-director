#!/usr/bin/env bash
# Creates an fframes demo-video project from the template and a recording.
# Usage: new-project.sh <project-dir> <recording-dir>
#   <recording-dir> holds raw.mp4 and timeline.json from record.mjs.
# Re-running it refreshes footage/ and timeline.json and keeps an existing video.json.
set -euo pipefail
SKILL="$(cd "$(dirname "$0")/.." && pwd)"
PROJECT="${1:?usage: new-project.sh <project-dir> <recording-dir>}"
REC="${2:?usage: new-project.sh <project-dir> <recording-dir>}"
[ -f "$REC/raw.mp4" ] && [ -f "$REC/timeline.json" ] || { echo "error: $REC needs raw.mp4 and timeline.json" >&2; exit 1; }

mkdir -p "$PROJECT"
for f in Cargo.toml Cargo.lock build.rs src tools media OFL-DMSans.txt; do
  [ -e "$PROJECT/$f" ] || cp -R "$SKILL/template/$f" "$PROJECT/$f"
done
mkdir -p "$PROJECT/footage"
cp "$REC/raw.mp4" "$PROJECT/footage/raw.mp4"
cp "$REC/timeline.json" "$PROJECT/timeline.json"
[ -f "$PROJECT/video.json" ] || cp "$SKILL/template/video.example.json" "$PROJECT/video.json"
( cd "$PROJECT" && { [ -f media/music.wav ] && [ -f media/tick.wav ] || node tools/make-placeholder-audio.mjs; } )
echo "project ready: $PROJECT  (edit video.json, then: cd $PROJECT && cargo build --release)"
