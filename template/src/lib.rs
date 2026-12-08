//! Product demo video built around a screen recording.
//!
//! Everything specific to a project lives in two files in the project folder:
//! - `video.json`: brand, intro, steps, shots (which parts of the recording play, at what
//!   speed, under which step), zooms, outro, colors.
//! - `timeline.json`: the marks written by the recorder (`record.mjs`), so shots refer to
//!   moments by name ("q1_asked") instead of hand-measured seconds.
//!
//! Layout: a step rail on the left (e.g. Ask, Answer, Sources) that follows the recording,
//! and the recording inside a browser window on the right. Intro and outro cards bookend it.
use fframes::{
    AnimateRuntimeInput, AudioMap, AudioTimestamp::Eof, AudioTimestamp::Second, AudioTrack,
    BreakLinesOpts, Clip, Color, Duration, FFramesContext, FFramesSyncedVideoFrame, FontQuery,
    Frame, Scene, Scenes, Svgr, TextAlign, Video,
    animation::{AnimationRuntime, Easing},
    include_media_dir,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

include_media_dir!(pub struct DemoMedia, "media", stereo);

/// Output size. Any 16:9 size works (1280x720, 3840x2160): everything is laid out on the
/// 1920x1080 grid below and scaled. Square or portrait needs a new layout.
pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;
/// The layout grid (the SVG viewBox).
const GRID_H: f32 = 1080.0;

/// The recording in `footage/` (loaded at runtime; video files cannot be embedded).
pub const FOOTAGE: &str = "raw.mp4";
const FONT: &str = "DM Sans";
const WEIGHT: u16 = 500;

// ---------------------------------------------------------------------------------------
// Configuration

#[derive(Debug, Deserialize)]
pub struct Config {
    /// Small wordmark at the top left.
    pub brand: String,
    /// Text in the browser window's address bar, e.g. "example.com".
    pub window_label: String,
    /// Recording size in pixels; the window is drawn at its aspect ratio (16:9 recommended).
    #[serde(default = "default_recording")]
    pub recording: [f32; 2],
    #[serde(default)]
    pub colors: Colors,
    pub intro: IntroCfg,
    pub steps: Vec<StepCfg>,
    /// Header above the rail when the demo has several rounds, e.g. "QUESTION" gives
    /// "QUESTION 1 OF 2". Omit for a single round.
    #[serde(default)]
    pub group_label: Option<String>,
    pub shots: Vec<ShotCfg>,
    pub outro: OutroCfg,
    #[serde(default)]
    pub music_gain_db: f32,
}

fn default_recording() -> [f32; 2] { [1280.0, 720.0] }

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub stage: String,
    pub glow: String,
    pub text: String,
    pub muted: String,
    pub dim: String,
    pub accent: String,
    pub window: String,
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            stage: "#15120f".into(),
            glow: "#2a2119".into(),
            text: "#f3eee4".into(),
            muted: "#9a9286".into(),
            dim: "#4a443c".into(),
            accent: "#c8573c".into(),
            window: "#fbf9f4".into(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct IntroCfg {
    /// One or two short lines; the last one gets the accent underline.
    pub lines: Vec<String>,
    pub subtitle: String,
    #[serde(default = "default_card_seconds")]
    pub seconds: f32,
}

#[derive(Debug, Deserialize)]
pub struct OutroCfg {
    pub eyebrow: String,
    /// Usually the URL.
    pub headline: String,
    pub line: String,
    #[serde(default = "default_card_seconds")]
    pub seconds: f32,
}

fn default_card_seconds() -> f32 { 4.8 }

#[derive(Debug, Deserialize)]
pub struct StepCfg {
    pub title: String,
    /// One short sentence, shown under the active step (wraps to two lines).
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct ShotCfg {
    /// Index into `steps` that is active during this shot.
    pub step: usize,
    /// Round number for the header (1-based).
    #[serde(default = "one")]
    pub group: u8,
    pub segments: Vec<SegmentCfg>,
    #[serde(default)]
    pub zoom: Option<Zoom>,
}

fn one() -> u8 { 1 }

#[derive(Debug, Deserialize)]
pub struct SegmentCfg {
    pub from: TimeRef,
    pub to: TimeRef,
    #[serde(default = "one_f")]
    pub speed: f32,
    /// Shown under the active step while this segment plays, e.g. "Searching 11 documents".
    #[serde(default)]
    pub status: Option<String>,
}

fn one_f() -> f32 { 1.0 }

/// A second of the recording: a number, or a mark name with an optional offset
/// ("q1_asked", "q1_asked+0.4", "answer-0.5").
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum TimeRef {
    Seconds(f64),
    Mark(String),
}

/// A slow push-in on part of the recording, in recording pixels, eased back out at the end.
#[derive(Debug, Deserialize, Clone, Copy)]
pub struct Zoom {
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_zoom")]
    pub scale: f32,
    #[serde(default = "default_zoom_start")]
    pub start: f32,
}

fn default_zoom() -> f32 { 1.28 }
fn default_zoom_start() -> f32 { 0.4 }

#[derive(Debug, Deserialize)]
pub struct Timeline {
    pub marks: HashMap<String, f64>,
    pub duration: f64,
}

impl TimeRef {
    fn resolve(&self, t: &Timeline) -> Result<f64, String> {
        match self {
            TimeRef::Seconds(s) => Ok(*s),
            TimeRef::Mark(m) => {
                let (name, offset) = match m.rfind(['+', '-']) {
                    Some(i) if m[i..].parse::<f64>().is_ok() => (&m[..i], m[i..].parse::<f64>().unwrap()),
                    _ => (m.as_str(), 0.0),
                };
                if name == "end" && !t.marks.contains_key("end") {
                    return Ok(t.duration + offset);
                }
                t.marks
                    .get(name)
                    .map(|s| s + offset)
                    .ok_or_else(|| format!("timeline.json has no mark \"{name}\" (marks: {:?})", t.marks.keys().collect::<Vec<_>>()))
            }
        }
    }
}

static CONFIG: OnceLock<Config> = OnceLock::new();
fn cfg() -> &'static Config { CONFIG.get().expect("demo_video::init not called") }

// ---------------------------------------------------------------------------------------
// Layout

const LEFT: f32 = 120.0;
const CARD_X: f32 = 600.0;
const CARD_W: f32 = 1200.0;
const BAR_H: f32 = 48.0;
fn screen_h() -> f32 { CARD_W * cfg().recording[1] / cfg().recording[0] }
fn card_y() -> f32 { ((GRID_H - screen_h() - BAR_H) / 2.0).round() }
fn screen_y() -> f32 { card_y() + BAR_H }
fn screen_scale() -> f32 { CARD_W / cfg().recording[0] }

fn step_y(i: usize) -> f32 {
    let n = cfg().steps.len().max(1);
    let gap = if n <= 3 { 180.0 } else { 150.0 };
    let top = 580.0 - gap * (n - 1) as f32 / 2.0;
    top + gap * i as f32
}

static EASE: LazyLock<AnimationRuntime> = LazyLock::new(|| AnimationRuntime::new(0.5, &Easing::EaseOut));
static EASE_IN: LazyLock<AnimationRuntime> = LazyLock::new(|| AnimationRuntime::new(0.3, &Easing::EaseIn));
static CAMERA_IN: LazyLock<AnimationRuntime> = LazyLock::new(|| AnimationRuntime::new(1.4, &Easing::EaseInOut));
static CAMERA_OUT: LazyLock<AnimationRuntime> = LazyLock::new(|| AnimationRuntime::new(0.6, &Easing::EaseInOut));
static SPRING: LazyLock<AnimationRuntime> = LazyLock::new(|| {
    AnimationRuntime::new(3.0, &Easing::Spring { mass: 1.0, stiffness: 150.0, damping: 18.0 })
});

fn run(frame: &Frame, start: f32, runtime: &AnimationRuntime) -> f32 {
    frame.animate_runtime(AnimateRuntimeInput { on_second: start, from: 0.0, to: 1.0, animation_runtime: runtime })
}
fn ease(frame: &Frame, start: f32) -> f32 { run(frame, start, &EASE) }
fn spring(frame: &Frame, start: f32) -> f32 { run(frame, start, &SPRING) }
fn lerp(a: f32, b: f32, p: f32) -> f32 { a + (b - a) * p }

/// Largest font size up to `preferred` at which `text` fits `max_width`.
fn fit<'a>(frame: &mut Frame, ctx: &FFramesContext<'a, '_>, text: &'a str, preferred: usize, max_width: usize) -> usize {
    let mut size = preferred;
    loop {
        let font = FontQuery { family: FONT, size, weight: WEIGHT, ..Default::default() };
        match frame.text_width(ctx, font, text) {
            Some(w) if w > max_width && size > 32 => size -= 4,
            _ => return size,
        }
    }
}

/// The browser window with whatever is on its screen.
fn window<'a>(screen: Svgr<'a>) -> Svgr<'a> {
    let c = &cfg().colors;
    let (cy, sy, sh) = (card_y(), screen_y(), screen_h());
    fframes::svgr!(<g>
        <defs>
            <clipPath id="screen">
                <rect x={CARD_X} y={sy} width={CARD_W} height={sh - 30.0} />
                <rect x={CARD_X} y={sy} width={CARD_W} height={sh} rx="18" />
            </clipPath>
            <filter id="shadow" x="-10%" y="-10%" width="120%" height="135%">
                <feDropShadow dx="0" dy="28" stdDeviation="36" flood-color="#000000" flood-opacity="0.55" />
            </filter>
        </defs>
        <rect x={CARD_X} y={cy} width={CARD_W} height={sh + BAR_H} rx="18" fill={c.window.as_str()} filter="url(#shadow)" />
        <circle cx={CARD_X + 28.0} cy={cy + 24.0} r="6" fill="#e3ddd2" />
        <circle cx={CARD_X + 50.0} cy={cy + 24.0} r="6" fill="#e3ddd2" />
        <circle cx={CARD_X + 72.0} cy={cy + 24.0} r="6" fill="#e3ddd2" />
        <text x={CARD_X + CARD_W / 2.0} y={cy + 34.0} text-anchor="middle" font-family={FONT} font-weight={WEIGHT} font-size="28" fill="#8a8378">{cfg().window_label.as_str()}</text>
        <g clip-path="url(#screen)">{screen}</g>
    </g>)
}

/// Recording content scaled `scale` around (`fx`, `fy`) in recording pixels.
fn screen<'a>(content: Svgr<'a>, scale: f32, fx: f32, fy: f32) -> Svgr<'a> {
    let px = CARD_X + fx * screen_scale();
    let py = screen_y() + fy * screen_scale();
    let transform = format!("translate({} {}) scale({scale})", px * (1.0 - scale), py * (1.0 - scale));
    fframes::svgr!(<g transform={transform}>{content}</g>)
}

/// The recording frame `$image` (an `ImageData`) placed on the window's screen.
macro_rules! footage_image {
    ($image:expr) => {
        fframes::svgr!(<image href={$image.href()} x={CARD_X} y={screen_y()} width={CARD_W} height={screen_h()} preserveAspectRatio="xMidYMid slice" />)
    };
}

fn still<'a>(frame: &Frame, ctx: &FFramesContext<'a, '_>, second: f64) -> Option<Svgr<'a>> {
    frame
        .video_frame_at(ctx, FOOTAGE, second, None)
        .map(|f| window(screen(footage_image!(f.into_image()), 1.0, 0.0, 0.0)))
}

// ---------------------------------------------------------------------------------------
// Step rail

struct Rail {
    group: u8,
    from_group: Option<u8>,
    step: usize,
    from: Option<usize>,
    enters: bool,
    /// (scene second, text) of a status line under the active step.
    status: Option<(f32, &'static str)>,
}

fn rail<'a>(frame: &mut Frame, ctx: &FFramesContext<'a, '_>, r: &Rail) -> Svgr<'a> {
    let c = &cfg().colors;
    let (text, muted, dim, accent, stage) = (c.text.as_str(), c.muted.as_str(), c.dim.as_str(), c.accent.as_str(), c.stage.as_str());
    // A rail with nothing to hand over from and no entrance is already settled (the outro).
    let settled = r.from.is_none() && !r.enters;
    let p = if settled { 1.0 } else { ease(frame, 0.05) };
    let entrance = |frame: &Frame, i: usize| -> (f32, f32) {
        if !r.enters { return (1.0, 0.0); }
        let start = 0.1 + i as f32 * 0.09;
        (ease(frame, start), lerp(40.0, 0.0, spring(frame, start)))
    };
    let header_y = step_y(0) - 90.0;
    let groups = cfg().shots.iter().map(|s| s.group).max().unwrap_or(1);

    let header = match (&cfg().group_label, groups > 1) {
        (Some(label), true) => {
            let label = label.as_str();
            let font = FontQuery { family: FONT, size: 28, weight: WEIGHT, ..Default::default() };
            let x = LEFT + frame.text_width(ctx, font, label).unwrap_or(150) as f32 + 4.0 * label.len() as f32 + 16.0;
            let (h_op, h_dy) = entrance(frame, 0);
            let number = match r.from_group {
                Some(old) => {
                    let q = spring(frame, 0.05);
                    fframes::svgr!(<g>
                        <g opacity={1.0 - q} transform={format!("translate(0 {})", -30.0 * q)}>
                            <text x={x} y={header_y} font-size="28" letter-spacing="4" fill={muted}>{format!("{old} OF {groups}")}</text>
                        </g>
                        <g opacity={q} transform={format!("translate(0 {})", 30.0 * (1.0 - q))}>
                            <text x={x} y={header_y} font-size="28" letter-spacing="4" fill={text}>{format!("{} OF {groups}", r.group)}</text>
                        </g>
                    </g>)
                }
                None => fframes::svgr!(<text x={x} y={header_y} font-size="28" letter-spacing="4" fill={text}>{format!("{} OF {groups}", r.group)}</text>),
            };
            fframes::svgr!(<g opacity={h_op} transform={format!("translate(0 {h_dy})")}>
                <text x={LEFT} y={header_y} font-size="28" letter-spacing="4" fill={muted}>{label}</text>
                {number}
            </g>)
        }
        _ => Svgr::empty(),
    };

    let n = cfg().steps.len();
    let len_of = |s: usize| step_y(s) - step_y(0);
    let line_len = lerp(r.from.map(len_of).unwrap_or(0.0), len_of(r.step), p).max(0.5);
    let (l_op, _) = entrance(frame, 1);

    let mut steps = Vec::new();
    for (i, s) in cfg().steps.iter().enumerate() {
        let y = step_y(i);
        let active = if i == r.step { p } else if Some(i) == r.from { 1.0 - p } else { 0.0 };
        let desc_op = if i == r.step && settled { 1.0 } else if i == r.step { ease(frame, 0.2) } else if Some(i) == r.from { 1.0 - run(frame, 0.0, &EASE_IN) } else { 0.0 };
        let desc_dy = if i == r.step && !settled { lerp(18.0, 0.0, spring(frame, 0.2)) } else { 0.0 };
        let (e_op, e_dy) = entrance(frame, i + 1);
        let font = FontQuery { family: FONT, size: 32, weight: WEIGHT, ..Default::default() };
        let lines = if desc_op > 0.0 {
            frame
                .text_break_lines(ctx, s.text.as_str(), BreakLinesOpts {
                    font, width: 380, x: (LEFT + 76.0) as i32, y: (y + 58.0) as i32, align: TextAlign::Left, fill: muted, line_height: 1.25,
                    ..Default::default()
                })
                .unwrap_or_default()
        } else {
            Svgr::empty()
        };
        let number = (i + 1).to_string();
        let title = s.title.as_str();
        steps.push(fframes::svgr!(<g opacity={e_op} transform={format!("translate(0 {e_dy})")}>
            <circle cx={LEFT + 26.0} cy={y - 14.0} r="25" fill={stage} stroke={dim} stroke-width="3" />
            <text x={LEFT + 26.0} y={y - 4.0} text-anchor="middle" font-size="28" fill={muted}>{number.clone()}</text>
            <text x={LEFT + 76.0} y={y} font-size="48" letter-spacing="-1" fill={muted}>{title}</text>
            <g opacity={active}>
                <circle cx={LEFT + 26.0} cy={y - 14.0} r="25" fill={accent} />
                <text x={LEFT + 26.0} y={y - 4.0} text-anchor="middle" font-size="28" fill={text}>{number}</text>
                <text x={LEFT + 76.0} y={y} font-size="48" letter-spacing="-1" fill={text}>{title}</text>
            </g>
            <g opacity={desc_op} transform={format!("translate(0 {desc_dy})")}>{lines}</g>
        </g>));
    }

    // A status line with three pulsing dots, under the active step's description.
    let status = r.status.map(|(from, label)| {
        let op = ease(frame, from);
        let t = frame.seconds();
        let y = step_y(r.step) + 138.0;
        let font = FontQuery { family: FONT, size: 28, weight: WEIGHT, ..Default::default() };
        let dots_x = LEFT + 76.0 + frame.text_width(ctx, font, label).unwrap_or(300) as f32 + 20.0;
        let dots: Vec<Svgr> = (0..3)
            .map(|d| {
                let phase = ((t - from) * 5.0 - d as f32 * 0.8).sin() * 0.5 + 0.5;
                fframes::svgr!(<circle cx={dots_x + d as f32 * 16.0} cy={y - 10.0} r="5" fill={accent} opacity={0.3 + 0.7 * phase} />)
            })
            .collect();
        fframes::svgr!(<g opacity={op}>
            <text x={LEFT + 76.0} y={y} font-size="28" fill={accent}>{label}</text>
            {dots}
        </g>)
    });

    fframes::svgr!(<g font-family={FONT} font-weight={WEIGHT}>
        {header}
        <g opacity={l_op}>
            <rect x={LEFT + 24.0} y={step_y(0) - 14.0} width="4" height={(step_y(n.max(1) - 1) - step_y(0)).max(0.5)} fill={dim} />
            <rect x={LEFT + 24.0} y={step_y(0) - 14.0} width="4" height={line_len} fill={accent} />
        </g>
        {steps}
        {status}
    </g>)
}

// ---------------------------------------------------------------------------------------
// Scenes

#[derive(Debug)]
struct Shot {
    name: &'static str,
    clips: Vec<Clip<'static>>,
    /// Scene second each status line appears at, with its text.
    status: Option<(f32, &'static str)>,
    group: u8,
    from_group: Option<u8>,
    step: usize,
    from: Option<usize>,
    enters: bool,
    zoom: Option<Zoom>,
}

impl Shot {
    fn seconds(&self) -> f32 { self.clips.iter().map(|c| c.seconds() as f32).sum() }
}

impl Scene for Shot {
    fn name(&self) -> &'static str { self.name }

    fn duration(&self) -> Duration<'_> { Duration::Seconds(self.seconds()) }

    fn audio(&self) -> AudioMap<'_> {
        // A click on the frame the next step lights up.
        AudioMap::from([AudioTrack::new("tick.wav", Second(0.05)..Eof).gain_db(-14.0)])
    }

    fn render_frame<'a>(&'a self, mut frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let rail_svg = rail(&mut frame, ctx, &Rail {
            group: self.group,
            from_group: self.from_group,
            step: self.step,
            from: self.from,
            enters: self.enters,
            status: self.status,
        });
        let Some(image) = self.clips.iter().find_map(|c| c.image(&frame, ctx)) else { return rail_svg };
        let (scale, fx, fy) = match self.zoom {
            Some(z) => {
                let zin = run(&frame, z.start, &CAMERA_IN);
                let zout = run(&frame, self.seconds() - 0.65, &CAMERA_OUT);
                (1.0 + (z.scale - 1.0) * zin * (1.0 - zout), z.x, z.y)
            }
            None => (1.0, 0.0, 0.0),
        };
        fframes::svgr!(<g>
            {rail_svg}
            {window(screen(footage_image!(image), scale, fx, fy))}
        </g>)
    }
}

#[derive(Debug)]
struct Intro {
    still_at: f64,
}

impl Scene for Intro {
    fn duration(&self) -> Duration<'_> { Duration::Seconds(cfg().intro.seconds) }

    fn render_frame<'a>(&'a self, mut frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let c = &cfg().colors;
        let intro = &cfg().intro;
        let secs = intro.seconds;
        let exit = run(&frame, secs - 1.25, &EASE_IN);
        let draw = run(&frame, 1.05, &CAMERA_IN);
        let window_x = lerp(1500.0, 0.0, spring(&frame, secs - 1.1));
        let still = still(&frame, ctx, self.still_at);

        let longest = intro.lines.iter().max_by_key(|l| l.len()).map(String::as_str).unwrap_or("");
        let size = fit(&mut frame, ctx, longest, 140, 1680);
        let last = intro.lines.len().saturating_sub(1);
        let mut lines = Vec::new();
        for (i, line) in intro.lines.iter().enumerate() {
            let start = 0.25 + i as f32 * 0.12;
            let y = 470.0 + i as f32 * (size as f32 * 1.07);
            let underline = if i == last {
                let font = FontQuery { family: FONT, size, weight: WEIGHT, ..Default::default() };
                let w = frame.text_width(ctx, font, line).unwrap_or(500) as f32;
                fframes::svgr!(<rect x={LEFT + 4.0} y={y + 32.0} width={(w * draw).max(0.5)} height="8" rx="4" fill={c.accent.as_str()} />)
            } else {
                Svgr::empty()
            };
            lines.push(fframes::svgr!(<g opacity={ease(&frame, start)} transform={format!("translate(0 {})", lerp(70.0, 0.0, spring(&frame, start)))}>
                <text x={LEFT} y={y} font-size={size} letter-spacing="-4" fill={c.text.as_str()}>{line.as_str()}</text>
                {underline}
            </g>));
        }
        let sub_y = 470.0 + intro.lines.len() as f32 * (size as f32 * 1.07) + 30.0;
        let sub_size = fit(&mut frame, ctx, intro.subtitle.as_str(), 44, 1680);

        fframes::svgr!(<g font-family={FONT} font-weight={WEIGHT}>
            <g opacity={1.0 - exit} transform={format!("translate({} 0)", -60.0 * exit)}>
                {lines}
                <g opacity={ease(&frame, 1.35)} transform={format!("translate(0 {})", lerp(30.0, 0.0, spring(&frame, 1.35)))}>
                    <text x={LEFT} y={sub_y} font-size={sub_size} fill={c.muted.as_str()}>{intro.subtitle.as_str()}</text>
                </g>
            </g>
            <g transform={format!("translate({window_x} 0)")}>{still}</g>
        </g>)
    }
}

#[derive(Debug)]
struct Outro {
    still_at: f64,
    last_step: usize,
    last_group: u8,
}

impl Scene for Outro {
    fn duration(&self) -> Duration<'_> { Duration::Seconds(cfg().outro.seconds) }

    fn audio(&self) -> AudioMap<'_> {
        AudioMap::from([AudioTrack::new("tick.wav", Second(0.75)..Eof).gain_db(-12.0)])
    }

    fn render_frame<'a>(&'a self, mut frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let c = &cfg().colors;
        let o = &cfg().outro;
        let leave = run(&frame, 0.0, &CAMERA_OUT);
        let rail_svg = rail(&mut frame, ctx, &Rail {
            group: self.last_group, from_group: None, step: self.last_step, from: None, enters: false, status: None,
        });
        let still = still(&frame, ctx, self.still_at);
        let size = fit(&mut frame, ctx, o.headline.as_str(), 104, 1680);
        let font = FontQuery { family: FONT, size, weight: WEIGHT, ..Default::default() };
        let w = frame.text_width(ctx, font, o.headline.as_str()).unwrap_or(1300) as f32;
        let draw = run(&frame, 1.2, &CAMERA_IN);
        let fade = run(&frame, o.seconds - 0.6, &CAMERA_OUT);

        fframes::svgr!(<g font-family={FONT} font-weight={WEIGHT} opacity={1.0 - fade}>
            <g opacity={1.0 - leave}>{rail_svg}</g>
            <g opacity={1.0 - leave} transform={format!("translate(0 {})", 160.0 * leave)}>{still}</g>
            <g opacity={ease(&frame, 0.55)} transform={format!("translate(0 {})", lerp(40.0, 0.0, spring(&frame, 0.55)))}>
                <text x={LEFT} y="440" font-size="30" letter-spacing="5" fill={c.accent.as_str()}>{o.eyebrow.as_str()}</text>
            </g>
            <g opacity={ease(&frame, 0.7)} transform={format!("translate(0 {})", lerp(60.0, 0.0, spring(&frame, 0.7)))}>
                <text x={LEFT - 4.0} y="580" font-size={size} letter-spacing="-3" fill={c.text.as_str()}>{o.headline.as_str()}</text>
                <rect x={LEFT} y="612" width={(w * draw).max(0.5)} height="6" rx="3" fill={c.accent.as_str()} />
            </g>
            <g opacity={ease(&frame, 1.6)}>
                <text x={LEFT} y="700" font-size="44" fill={c.muted.as_str()}>{o.line.as_str()}</text>
            </g>
        </g>)
    }
}

// ---------------------------------------------------------------------------------------
// Video

pub struct DemoVideo<'a> {
    pub media: &'a DemoMedia,
    intro: Intro,
    shots: Vec<Shot>,
    outro: Outro,
    total: f32,
}

/// Loads the configuration and resolves every mark against the recorder's timeline.
/// Errors name the missing mark or bad field, before anything renders.
pub fn init(config: Config, timeline: &Timeline) -> Result<(), String> {
    for (i, s) in config.shots.iter().enumerate() {
        if s.step >= config.steps.len() {
            return Err(format!("shot {i}: step {} but only {} steps", s.step, config.steps.len()));
        }
        for seg in &s.segments {
            let (a, b) = (seg.from.resolve(timeline)?, seg.to.resolve(timeline)?);
            if b <= a {
                return Err(format!("shot {i}: segment {a:.2}s..{b:.2}s is empty or reversed"));
            }
        }
    }
    CONFIG.set(config).map_err(|_| "init called twice".to_string())
}

impl<'a> DemoVideo<'a> {
    pub fn new(media: &'a DemoMedia, timeline: &Timeline) -> Self {
        let c = cfg();
        let mut shots = Vec::new();
        let mut prev: Option<(usize, u8)> = None;
        for (i, s) in c.shots.iter().enumerate() {
            let mut at = 0.0_f32;
            let mut status = None;
            let clips = s
                .segments
                .iter()
                .map(|seg| {
                    let a = seg.from.resolve(timeline).unwrap();
                    let b = seg.to.resolve(timeline).unwrap();
                    let clip = Clip::new(FOOTAGE, a..b).speed(seg.speed).at(at);
                    if let (Some(text), None) = (&seg.status, status) {
                        status = Some((at, text.as_str()));
                    }
                    at += clip.seconds() as f32;
                    clip
                })
                .collect();
            shots.push(Shot {
                name: Box::leak(format!("Shot{}_step{}", i + 1, s.step + 1).into_boxed_str()),
                clips,
                status,
                group: s.group,
                from_group: prev.and_then(|(_, g)| (g != s.group).then_some(g)),
                step: s.step,
                from: prev.map(|(st, _)| st),
                enters: i == 0,
                zoom: s.zoom,
            });
            prev = Some((s.step, s.group));
        }
        let first = c.shots.first().and_then(|s| s.segments.first()).map(|g| g.from.resolve(timeline).unwrap()).unwrap_or(0.0);
        let last = c.shots.last().and_then(|s| s.segments.last()).map(|g| g.to.resolve(timeline).unwrap()).unwrap_or(0.0);
        let total = c.intro.seconds + c.outro.seconds + shots.iter().map(Shot::seconds).sum::<f32>();
        let (last_step, last_group) = prev.unwrap_or((0, 1));
        Self {
            media,
            intro: Intro { still_at: first },
            shots,
            outro: Outro { still_at: (last - 0.1).max(0.0), last_step, last_group },
            total,
        }
    }
}

impl std::fmt::Debug for DemoVideo<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DemoVideo").finish()
    }
}

impl Video for DemoVideo<'_> {
    const FPS: usize = 30;
    const WIDTH: usize = WIDTH;
    const HEIGHT: usize = HEIGHT;
    const BACKGROUND_COLOR: Color = Color::BLACK;

    fn duration(&self) -> Duration<'_> { Duration::Auto }

    fn audio(&self) -> AudioMap<'_> {
        // Placeholder music from tools/make-placeholder-audio.mjs, or the user's own music.wav.
        AudioMap::from([AudioTrack::new("music.wav", Second(0.0)..Second(self.total))
            .gain_db(cfg().music_gain_db)
            .fade_in(0.8)
            .fade_out(2.5)])
    }

    fn define_scenes(&self) -> Scenes<'_> {
        let mut scenes: Vec<&dyn Scene> = vec![&self.intro];
        scenes.extend(self.shots.iter().map(|s| s as &dyn Scene));
        scenes.push(&self.outro);
        Scenes::from(scenes)
    }

    fn render_frame<'a>(&'a self, frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let c = &cfg().colors;
        fframes::svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width={WIDTH} height={HEIGHT} viewBox="0 0 1920 1080">
                <defs>
                    <radialGradient id="glow" cx="0.72" cy="0.45" r="0.75">
                        <stop offset="0" stop-color={c.glow.as_str()} />
                        <stop offset="1" stop-color={c.stage.as_str()} />
                    </radialGradient>
                </defs>
                <rect width="1920" height="1080" fill="url(#glow)" />
                <g opacity={ease(&frame, 0.0)}>
                    <rect x={LEFT} y="118" width="40" height="40" rx="10" fill={c.accent.as_str()} />
                    <text x={LEFT + 58.0} y="150" font-family={FONT} font-weight={WEIGHT} font-size="34" fill={c.text.as_str()}>{cfg().brand.as_str()}</text>
                </g>
                {ctx.render_scenes(&frame)}
            </svg>
        )
    }
}
