# Demo Director

<p align="center">
  <a href="https://github.com/ahmedtehseen/demo-director/releases/download/v1.0.0/demo-director-example.mp4">
    <img src="https://raw.githubusercontent.com/ahmedtehseen/demo-director/assets/demo-director.gif" width="800" alt="Example video made with Demo Director: an intro title, then the recorded site in a browser window next to an Ask, Answer, Sources step rail, zooming in on the cited sources">
  </a>
  <br>
  <sub>Made with Demo Director from a recording of <a href="https://streamwise.tehseenahmed.me">streamwise.tehseenahmed.me</a>. <a href="https://github.com/ahmedtehseen/demo-director/releases/download/v1.0.0/demo-director-example.mp4">Watch the full 35-second video with sound</a>.</sub>
</p>

A [Claude Code](https://claude.com/claude-code) skill that turns a live web project into a polished demo video. Tell Claude in the chat where the video is going and any requirements (size or aspect ratio, length, file-size limit). It adapts the video to fit.

Give it a URL and say what to show. Claude then:

1. **Explores** the site to find the buttons, inputs and scroll panels it needs.
2. **Records** the flow in a real Chromium window using [Playwright](https://playwright.dev), following a JSON plan of clicks, typing, waits and scrolls. It saves named timing marks such as `q1_asked` and `q1_answer`.
3. **Edits** the recording with [fframes](https://fframes.studio):
   - an animated intro title
   - the recording inside a browser window
   - a step rail (for example Ask → Answer → Sources) that follows the recording
   - slow parts sped up and zooms on small details
   - an end card with the URL
   - music
4. **Delivers** an H.264/AAC MP4 at the size and length you asked for (16:9 1920×1080 if you don't say).

Cut points come from the marks, never from hand-measured timestamps, so a new recording only needs a re-render.

## Requirements

- **macOS** (Apple Silicon or Intel) with [Homebrew](https://brew.sh), or **Linux** with `apt` (Debian, Ubuntu) or `pacman` (Arch)
- [Claude Code](https://claude.com/claude-code)
- Linux only: Node.js 18 or newer (macOS gets it from Homebrew)

Rendering runs on the GPU: Metal on macOS, Vulkan on Linux. The platform is picked automatically. On a machine without a GPU, such as a server or CI, add `--renderer skia-cpu` to the video commands. On Linux without a display, the site is recorded headless, with no visible browser window.

The setup script installs everything else:

| Tool | Used for |
| --- | --- |
| ffmpeg, codec and build libraries (x264, x265, opus, nasm, ninja, clang on Linux, Vulkan loader on Linux) | video encoding; libraries fframes links against |
| Node.js + Playwright + Chromium | exploring and recording the site |
| Rust + `cargo-fframes` | building and rendering the video |
| [`fframes-video`](https://fframes.studio) skill | fframes API reference for Claude |

## Install

```bash
# 1. Install the skill for Claude Code
npx skills add ahmedtehseen/demo-director -g -a claude-code -y

# 2. Install the prerequisites (skips anything already installed)
bash ~/.claude/skills/demo-director/scripts/setup.sh
```

On Linux the script asks for `sudo` to install system packages.

If `cargo` isn't found in new terminals afterwards, add this line to `~/.zshenv` (zsh) or `~/.bashrc` (bash):

```sh
. "$HOME/.cargo/env"
```

Start a new Claude Code session so the skill loads.

## Use

In Claude Code:

```
/demo-director make a demo of https://my-project.com: sign up, create a board, invite a teammate
```

Or just ask: *"make a 30-second demo video of my-project.com"*. Add any size, length or platform requirements in the same message or later in the chat.

Claude asks only for what's missing, such as a demo login, rate limits, or the intro and end-card wording. It works in `./demo-video/<project>/`:

```
plan.json          what to do in the browser
recording/         raw.mp4, timeline.json (marks), contact sheets
video/             the fframes project; video.json holds the wording, steps, shots and colors
<project>-demo.mp4 the final video
```

The first video build takes about 1–2 minutes. After that, changes to `video.json` re-render without rebuilding.

## Customize

- **Music:** the default music and click sounds are generated placeholders. Replace `video/media/music.wav` with your own track and re-render. To use a track for every future video, put it at `template/media/music.wav` in this skill.
- **Colors:** set `colors.accent` and the other colors in `video.json` to match the product's brand.
- **Example:** `template/plan.example.json` and `template/video.example.json` are a complete, working example. They show a portfolio Q&A assistant: ask a question, get a grounded answer, open the cited sources.

## Files

```
SKILL.md                 instructions Claude follows
scripts/setup.sh         one-time prerequisite installer
scripts/probe.mjs        lists a page's buttons, inputs and scroll containers
scripts/record.mjs       records a plan, writes raw.mp4 + timeline.json + contact sheets
scripts/actions.mjs      the plan actions (click, type, waitChange, scrollTo, mark, ...)
scripts/new-project.sh   creates a video project from the template and a recording
template/                the fframes project (Rust) plus example plan and video config
```

## License

MIT. DM Sans (`template/media/DMSans-Medium.ttf`) is under the SIL Open Font License (`template/OFL-DMSans.txt`).
