---
name: demo-director
description: Make a polished demo video (MP4 with intro, step captions, music and end card) of the user's web project - records the live site with Playwright, then edits it with fframes into a step-by-step product demo, at the size, length and format the user asks for. Use when the user asks for a demo video, product demo, walkthrough, promo or showcase video of a project, site or app, or invokes /demo-director.
---

# Demo Director

Two stages, each driven by one JSON file you write:

1. **Record**: `plan.json` lists browser actions (click, type, wait, scroll). `scripts/record.mjs`
   plays them in a visible Chromium window and saves `raw.mp4` plus `timeline.json`: named
   **marks** (seconds into the recording) such as `q1_asked` or `q1_answer`.
2. **Edit**: `video.json` says what the video shows: intro text, a rail of 2-4 steps (e.g. Ask,
   Answer, Sources), shots made of recording segments referenced by mark name with their
   speed, zooms, status lines and the end card. A reusable fframes project (`template/`)
   renders it. Nothing is measured by hand, so a new recording only needs a re-render.

The result looks like: intro title -> browser window slides in -> step rail on the left
follows the recording (slow parts sped up, zoom on details) -> end card with the URL.
`template/plan.example.json` and `template/video.example.json` are a complete, working
example (an AI portfolio assistant: ask a question, get a grounded answer, open sources).

SKILL = the folder of this file. Paths below use `$SKILL`.

## 0. Prerequisites (check once per machine)

```bash
ls $SKILL/node_modules/playwright >/dev/null && ffmpeg -version | head -1 && ls ~/.cargo/bin/cargo-fframes
```

If anything is missing, run `bash $SKILL/scripts/setup.sh` (macOS with Homebrew, or Linux with
apt or pacman, which asks for sudo; it installs
only what is missing: ffmpeg and codec libraries, Node, Playwright + Chromium into `$SKILL`,
Rust, cargo-fframes, the fframes-video skill). If `cargo` is not on PATH, prefix commands with
`PATH="$HOME/.cargo/bin:$PATH"`. The `fframes-video` skill documents the fframes API in depth;
load it before changing the template's Rust code.

Rendering uses the GPU (Metal on macOS, Vulkan on Linux, picked at build time). On a machine
without a GPU or Vulkan driver (servers, CI, containers), add `--renderer skia-cpu` to every
`$B ...` command below: same output, slower.

## 1. Brief (ask only for what is missing)

- The project URL, and what the viewer should see it do (the 1-3 flows worth showing).
- Where it will be shown and the requirements the user gives in the chat: size or aspect
  ratio, length, file-size limit, anything the platform needs. Use what they say; ask only when
  it changes the result. With nothing given: 16:9 1920x1080, 30-45 s.
- Anything that limits recording: a login (ask the user for a demo account; never guess
  credentials), rate limits or daily quotas (record once, probe without submitting), data
  that must not be shown.
- Intro and end-card wording. Propose it from what the site itself says and confirm it.
  Never invent product facts, numbers, client names or results.

Work in `<where the user is>/demo-video/<project-name>/` unless told otherwise:
`plan.json`, `recording/`, `video/` (the fframes project), and the final `<name>-demo.mp4`.

## 2. Explore the site

```bash
node $SKILL/scripts/probe.mjs <url>                 # buttons, inputs, links, scroll containers + probe.jpg
node $SKILL/scripts/probe.mjs <url> plan.json       # same, after running plan.json's actions (headless, no video)
```

Use it to pick robust targets (role + name first, then visible text, then CSS selectors) and
to find **scroll containers**: many apps scroll an inner panel, not the window, so the mouse
wheel does nothing; `scrollTo` handles that by scrolling the element's nearest scrollable
ancestor. Probing with a plan that submits a form spends quota: stop the plan before the
submit while exploring.

## 3. Write plan.json and record

Actions are documented at the top of `scripts/actions.mjs`. Rules that make good footage:

- Viewport 1280x720 (the template expects 16:9).
- Put a `mark` at every moment the edit needs: before typing (`markBefore`), on submit, when
  the result has fully arrived, when each detail opens, and at the end of each section.
  Name them by section: `q1_typing`, `q1_asked`, `q1_answer`, `q1_sources`, `q1_done`.
- A result that replaces an older one on screen: `snapshot` the container before acting and
  `waitChange` after, otherwise the old result is mistaken for the new one. Then
  `waitStable` so streaming text has finished before the `*_answer` mark.
- Pause for the viewer (`wait` 3000-3500 ms) after anything worth reading; the edit can speed
  it up but cannot slow down what was never shown.
- Use `scrollTo` to bring results and opened details into view; `scrollTop` before the next
  section so it does not start on a half-scrolled page.

```bash
node $SKILL/scripts/record.mjs plan.json recording
```

It opens a visible browser (do not close it); on Linux without a display it records headless
(force either way with `"headless": true|false` in plan.json). It writes `recording/raw.mp4`,
`recording/timeline.json` and contact sheets `recording/sheet-NN.jpg` (one frame per second,
8 per sheet). If an action fails it exits 1 and records `"error"` in timeline.json: read the
sheets to see what was on screen, fix the plan, record again. A site that stops answering
(timeouts on the wait for a result) usually means a rate limit: tell the user instead of
retrying in a loop.

Look at the contact sheets and check that each mark sits where the plan says before editing.

## 4. Build the video

```bash
$SKILL/scripts/new-project.sh video recording   # template + footage/raw.mp4 + timeline.json + placeholder music
```

Write `video/video.json` (fields documented on `Config` at the top of `template/src/lib.rs`):

- `steps`: 2-4 steps, title of 1-2 words, `text` one short sentence in the user's voice.
- `shots`: one per step change, in order. `step` is the active step's index, `group` the
  round (with `group_label` "QUESTION" the rail shows "QUESTION 1 OF 2"). `segments` are
  recording ranges by mark (`"q1_asked"`, offsets like `"q1_answer-0.5"`, or seconds) with a
  `speed`: typing 1.5-1.8, waiting for a result 5-8 (add a `status` like
  "Searching 11 documents"), reading and scrolling 1.5-2. `zoom` (recording pixels, center of
  the detail, scale ~1.25) on shots where small text matters.
- `intro.lines` 1-2 short lines (the last is underlined), `intro.subtitle` one line,
  `outro.headline` usually the URL.
- `colors` default to a warm dark stage with a terracotta accent; set `accent` (and others)
  to match the product's brand.

```bash
cd video && cargo build --release      # first build ~1-2 min; later builds are incremental
B=./target/release/demo-video          # video.json / timeline.json are read at startup: no rebuild needed for edits
$B timeline                            # scenes and durations; match the requested length (default 30-45 s)
$B inspect --pops                      # fix any error; pops inside the recording (pages changing) are expected
$B strip -n 16 --columns 4 --width 360 # contact sheet strip.png
$B audio analyze                       # about -14 LUFS; adjust "music_gain_db"
```

### Size and format

The layout is drawn on a 1920x1080 grid and scaled to the output size.

- **Another 16:9 size** (1280x720, 3840x2160): change `WIDTH` and `HEIGHT` at the top of
  `video/src/lib.rs` and rebuild. Nothing else changes. At sizes other than 1920x1080,
  `inspect` reports false "cut off by the canvas edge" warnings (it compares grid positions with
  the output size): check those frames by eye instead.
- **Square (1080x1080) or portrait (1080x1920)**: the side-by-side layout (rail left, window
  right) does not fit. Load the `fframes-video` skill and rework the layout constants and
  `rail`/`window` positions in `video/src/lib.rs` for the new grid and viewBox: for example
  the rail as a compact row above the window, and for portrait the content inside the middle 80%
  of the height, since platform UI covers the top and bottom. Record at an aspect that suits
  the target (`viewport` in plan.json, e.g. [720, 1280] for a mobile view) and set
  `recording` in video.json to match.
- **File-size limit**: raise `crf` in `video/src/main.rs` (`codec_params`; 20 by default, ~26
  halves the size), or render a smaller 16:9 size. Shorten the video if that is not enough.
- **Length**: tune segment speeds and the intro/outro `seconds`, or drop shots.

Images over a few hundred KB may not be viewable: shrink before reading, e.g.
`ffmpeg -y -loglevel error -i strip.png -vf scale=1000:-1 -q:v 8 strip.jpg`; check details with
`$B frame 12.5s -o frames` and shrink the PNG the same way.

Check in the strip: the first frame of every shot starts on the right content (not a page
still scrolling, not the previous answer); zooms frame the detail; text fits; nothing pops in
the rail or cards. Adjust marks with offsets in video.json, or re-record if the footage lacks
what is needed.

## 5. Deliver

```bash
$B render -o ../<name>-demo.mp4
ffprobe -v error -show_entries stream=codec_type,width,height,nb_frames,duration ../<name>-demo.mp4
```

The output is an H.264 + AAC MP4 at 30 fps. Check it against the brief (size, length, file
size) before handing it over.
Tell the user the path and length, that the music and clicks are generated placeholders (they
can drop their own track at `video/media/music.wav` and re-render), and offer the live
preview with sound: `cd <abs path>/video && cargo run --release -- preview 0s`.

For a quick plain version without the fframes edit (just the recording as MP4), `raw.mp4`
already is one.
