// Records a plan (see actions.mjs) in a visible Chromium window.
// Usage: node record.mjs <plan.json> <out-dir>
// Writes <out-dir>/raw.mp4 (H.264, keyframe every 0.5 s so fframes seeks fast),
//        <out-dir>/timeline.json  { "marks": { name: seconds }, "duration": seconds, "error"?: "..." },
//        <out-dir>/sheet-NN.jpg   small contact sheets, one frame per second, 8 per sheet.
// Exit code 1 when an action fails; the partial recording and marks are still written.
// The browser window is visible, except on Linux without a display (a server, CI) or with
// "headless": true in the plan; headless recordings look the same.
import { chromium } from "playwright";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { runActions } from "./actions.mjs";

const [planPath, outArg] = process.argv.slice(2);
if (!planPath || !outArg) {
  console.error("usage: node record.mjs <plan.json> <out-dir>");
  process.exit(2);
}
const plan = JSON.parse(readFileSync(planPath, "utf8"));
const out = resolve(outArg);
const rawDir = join(out, "raw-webm");
rmSync(rawDir, { recursive: true, force: true });
mkdirSync(rawDir, { recursive: true });

const [w, h] = plan.viewport ?? [1280, 720];
const noDisplay = process.platform === "linux" && !process.env.DISPLAY && !process.env.WAYLAND_DISPLAY;
const headless = plan.headless ?? noDisplay;
if (headless) console.log("recording headless (no visible window)");
const browser = await chromium.launch({ headless, slowMo: plan.slowMo ?? 60 });
const context = await browser.newContext({
  viewport: { width: w, height: h },
  recordVideo: { dir: rawDir, size: { width: w, height: h } },
  colorScheme: plan.colorScheme ?? "light",
});
const page = await context.newPage();
const t0 = Date.now(); // the video starts with the page
const marks = {};
const mark = (name) => {
  marks[name] = +((Date.now() - t0) / 1000).toFixed(3);
  console.log(`  mark ${name} @ ${marks[name]}s`);
};

let error = null;
try {
  await page.goto(plan.url, { waitUntil: "networkidle", timeout: 60000 });
  mark("loaded");
  await page.waitForTimeout(plan.settleMs ?? 1200);
  await runActions(page, plan.actions ?? [], { mark });
  await page.waitForTimeout(plan.tailMs ?? 1500);
  mark("end");
} catch (e) {
  error = String(e.message ?? e).split("\n")[0];
  console.error("ACTION FAILED:", error);
}
await context.close(); // finalizes the video
await browser.close();

const webm = join(rawDir, readdirSync(rawDir).find((f) => f.endsWith(".webm")));
const mp4 = join(out, "raw.mp4");
execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-i", webm, "-c:v", "libx264", "-preset", "medium", "-crf", "18",
  "-g", "15", "-pix_fmt", "yuv420p", "-movflags", "+faststart", mp4]);
const duration = parseFloat(execFileSync("ffprobe", ["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", mp4]).toString());

for (const f of readdirSync(out).filter((f) => /^sheet-\d+\.jpg$/.test(f))) rmSync(join(out, f));
execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-i", mp4, "-vf", "fps=1,scale=300:-1,tile=4x2", "-q:v", "8", join(out, "sheet-%02d.jpg")]);

writeFileSync(join(out, "timeline.json"), JSON.stringify({ marks, duration, ...(error ? { error } : {}) }, null, 2));
console.log(`\nraw.mp4 ${duration.toFixed(1)}s, ${Object.keys(marks).length} marks -> ${out}`);
console.log("contact sheets: sheet-01.jpg = seconds 0-7, sheet-02.jpg = 8-15, ...");
if (error) process.exit(1);
