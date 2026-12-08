#!/usr/bin/env bash
# One-time setup for the project-demo-video skill (macOS with Homebrew).
# Installs only what is missing: ffmpeg + codec libraries, Node.js, Playwright + Chromium
# (into this skill's folder), Rust, cargo-fframes, and the fframes-video skill.
# Usage: bash scripts/setup.sh
set -euo pipefail
SKILL="$(cd "$(dirname "$0")/.." && pwd)"
ok() { printf '  \033[32m✓\033[0m %s\n' "$1"; }
step() { printf '\n\033[1m%s\033[0m\n' "$1"; }

step "1/5 Homebrew packages (ffmpeg and the libraries fframes links against)"
# Apple Silicon Homebrew lives in /opt/homebrew; an old Intel copy in /usr/local may be first on PATH.
if [ "$(uname -m)" = "arm64" ] && [ -x /opt/homebrew/bin/brew ]; then BREW=/opt/homebrew/bin/brew
else BREW="$(command -v brew || true)"; fi
[ -n "$BREW" ] || { echo "Homebrew is required: https://brew.sh"; exit 1; }
eval "$("$BREW" shellenv)"
missing=()
for p in ffmpeg pkg-config x264 x265 opus nasm ninja node; do
  "$BREW" list --formula "$p" >/dev/null 2>&1 || missing+=("$p")
done
if [ ${#missing[@]} -gt 0 ]; then "$BREW" install "${missing[@]}"; fi
ok "ffmpeg $(ffmpeg -version | head -1 | cut -d' ' -f3), node $(node -v)"

step "2/5 Playwright + Chromium (for recording)"
( cd "$SKILL" && npm install --silent --no-audit --no-fund && npx --yes playwright install chromium )
ok "playwright $(node -p "require('$SKILL/node_modules/playwright/package.json').version")"

step "3/5 Rust"
if ! command -v cargo >/dev/null && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
fi
export PATH="$HOME/.cargo/bin:$PATH"
ok "$(rustc --version)"

step "4/5 cargo-fframes"
command -v cargo-fframes >/dev/null || cargo install --locked cargo-fframes
ok "cargo-fframes installed"

step "5/5 fframes-video skill (fframes API reference for Claude)"
if [ -d "$HOME/.claude/skills/fframes-video" ]; then
  ok "already installed"
else
  npx --yes skills add https://fframes.studio -g -a claude-code -y && ok "installed"
fi

printf '\nDone. If `cargo` is not found in new terminals, add this line to ~/.zshenv:\n  . "$HOME/.cargo/env"\n'
