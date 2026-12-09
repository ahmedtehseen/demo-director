#!/usr/bin/env bash
# One-time setup for the demo-director skill. macOS (Homebrew) or Linux (apt or pacman).
# Installs only what is missing: ffmpeg + codec/build libraries, Playwright + Chromium (into
# this skill's folder), Rust, cargo-fframes, and the fframes-video skill.
# Usage: bash scripts/setup.sh
set -euo pipefail
SKILL="$(cd "$(dirname "$0")/.." && pwd)"
ok() { printf '  \033[32m✓\033[0m %s\n' "$1"; }
step() { printf '\n\033[1m%s\033[0m\n' "$1"; }
fail() { printf '\033[31m%s\033[0m\n' "$1" >&2; exit 1; }
SUDO=""; [ "$(id -u)" -ne 0 ] && command -v sudo >/dev/null && SUDO="sudo"

step "1/5 System packages (ffmpeg, codec and build libraries fframes links against)"
case "$(uname -s)" in
  Darwin)
    # Apple Silicon Homebrew lives in /opt/homebrew; an old Intel copy in /usr/local may be first on PATH.
    if [ "$(uname -m)" = "arm64" ] && [ -x /opt/homebrew/bin/brew ]; then BREW=/opt/homebrew/bin/brew
    else BREW="$(command -v brew || true)"; fi
    [ -n "$BREW" ] || fail "Homebrew is required: https://brew.sh"
    eval "$("$BREW" shellenv)"
    missing=()
    for p in ffmpeg pkg-config x264 x265 opus nasm ninja node; do
      "$BREW" list --formula "$p" >/dev/null 2>&1 || missing+=("$p")
    done
    if [ ${#missing[@]} -gt 0 ]; then "$BREW" install "${missing[@]}"; fi
    ;;
  Linux)
    if command -v apt-get >/dev/null; then
      $SUDO apt-get update -qq
      $SUDO apt-get install -y -qq build-essential curl pkg-config yasm nasm ninja-build clang libclang-dev \
        ffmpeg libx264-dev libx265-dev libopus-dev libvpx-dev libasound2-dev \
        libfontconfig1-dev libfreetype-dev libvulkan1 mesa-vulkan-drivers
    elif command -v pacman >/dev/null; then
      $SUDO pacman -S --needed --noconfirm base-devel curl pkgconf yasm nasm ninja clang \
        ffmpeg x264 x265 opus libvpx alsa-lib fontconfig freetype2 vulkan-icd-loader
    else
      fail "Unsupported Linux distribution: install the equivalents of the Debian packages in this script, then rerun."
    fi
    ;;
  *) fail "Unsupported OS: macOS and Linux only." ;;
esac
command -v node >/dev/null || fail "Node.js 18+ is required: https://nodejs.org (or nvm: https://github.com/nvm-sh/nvm)"
[ "$(node -p 'process.versions.node.split(".")[0]')" -ge 18 ] || fail "Node.js 18+ is required (found $(node -v))"
ok "ffmpeg $(ffmpeg -version | head -1 | cut -d' ' -f3), node $(node -v)"

step "2/5 Playwright + Chromium (for recording)"
( cd "$SKILL" && npm install --silent --no-audit --no-fund )
if [ "$(uname -s)" = "Linux" ]; then
  # --with-deps installs the system libraries Chromium needs (asks for sudo).
  ( cd "$SKILL" && npx --yes playwright install --with-deps chromium )
else
  ( cd "$SKILL" && npx --yes playwright install chromium )
fi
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

case "${SHELL:-}" in */zsh) RC="~/.zshenv" ;; *) RC="~/.bashrc (or ~/.profile)" ;; esac
printf '\nDone. If `cargo` is not found in new terminals, add this line to %s:\n  . "$HOME/.cargo/env"\n' "$RC"
if [ "$(uname -s)" = "Linux" ] && ! command -v vulkaninfo >/dev/null; then
  printf '\nNo GPU / Vulkan driver? Rendering still works: add `--renderer skia-cpu` to the video commands.\n'
fi
