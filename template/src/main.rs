#[cfg(all(
    not(test),
    feature = "dynamic-linking",
    any(target_os = "macos", target_os = "linux"), not(target_feature = "crt-static"),
))]
use fframes_dylib as _;
use demo_video::{Config, DemoMedia, DemoVideo, HEIGHT, Timeline, WIDTH};
use fframes::{CombinedMediaProvider, EncoderOptions, MediaDirectory, MediaProvider, RenderOptions, StaticMediaProvider, cli};
use fframes_skia_renderer::{
    SkiaFFramesRenderer, SkiaPipelineConcurrencyPolicy, SkiaPipelineConfig, metal::SkiaMetalCtx,
};
use fframes::cli::clap; // the derive below expands to `clap::...`
use std::process::ExitCode;

/// This video has no flags of its own; everything is in video.json.
#[derive(Debug, clap::Args)]
struct NoFlags {}

const DIR: &str = env!("CARGO_MANIFEST_DIR");

fn read<T: serde::de::DeserializeOwned>(file: &str) -> Result<T, String> {
    let path = format!("{DIR}/{file}");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}

fn main() -> ExitCode {
    let args = cli::parse::<NoFlags>();

    // video.json (what to show) and timeline.json (marks from the recorder) are read at
    // startup, so editing them needs no rebuild.
    let loaded = read::<Config>("video.json").and_then(|c| read::<Timeline>("timeline.json").map(|t| (c, t)));
    let (config, timeline) = match loaded {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = demo_video::init(config, &timeline) {
        eprintln!("error in video.json: {e}");
        return ExitCode::from(2);
    }

    let static_media = DemoMedia::prepare().expect("media");
    // Video files cannot be embedded: the recording loads from footage/ at runtime.
    let footage_dir = MediaDirectory::read_folder(format!("{DIR}/footage")).expect("footage folder");
    let footage = footage_dir.process_media_source().expect("footage");
    let media = CombinedMediaProvider::from([&static_media as &dyn MediaProvider, &footage]);
    let video = DemoVideo::new(&static_media, &timeline);
    let gpu = SkiaMetalCtx::new(WIDTH, HEIGHT).expect("GPU context");

    cli::new(
        &video,
        RenderOptions {
            media: Some(&media),
            video_encoder_options: EncoderOptions {
                preferred_encoder: Some("libx264"),
                codec_params: Some(&[("crf", "20"), ("preset", "medium"), ("tune", "animation")]),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .args(args)
    .backend(
        SkiaFFramesRenderer::new_metal(
            &gpu,
            SkiaPipelineConfig { concurrency_policy: SkiaPipelineConcurrencyPolicy::MaxPerformance, ..Default::default() },
        )
        .expect("skia renderer"),
    )
    .preview(fframes_native_player::cli_preview)
    .default_output("out.mp4")
    .run()
}
