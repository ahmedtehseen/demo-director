// Explores a page headlessly before writing a recording plan.
// Usage: node probe.mjs <url> [plan.json] [out.jpg]
// With a plan, its actions run first (no video), so you can probe a later state, e.g. after
// submitting a form. Prints buttons, links, inputs and scroll containers, and saves a small
// screenshot (default ./probe.jpg).
import { chromium } from "playwright";
import { readFileSync } from "node:fs";
import { runActions } from "./actions.mjs";

const [url, planPath, shot = "probe.jpg"] = process.argv.slice(2);
if (!url) {
  console.error("usage: node probe.mjs <url> [plan.json] [out.jpg]");
  process.exit(2);
}
const plan = planPath ? JSON.parse(readFileSync(planPath, "utf8")) : { actions: [] };
const [w, h] = plan.viewport ?? [1280, 720];
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: w, height: h } });
await page.goto(url, { waitUntil: "networkidle", timeout: 60000 });
let failed = null;
try {
  await runActions(page, plan.actions ?? [], { log: () => {} });
} catch (e) {
  failed = String(e.message ?? e).split("\n")[0];
}

const info = await page.evaluate(() => {
  const vis = (e) => !!(e.offsetWidth || e.offsetHeight || e.getClientRects().length);
  const desc = (e) => {
    const cls = typeof e.className === "string" && e.className.trim() ? "." + e.className.trim().split(/\s+/).slice(0, 2).join(".") : "";
    return `${e.tagName.toLowerCase()}${e.id ? "#" + e.id : ""}${cls}`;
  };
  const txt = (e) => (e.getAttribute("aria-label") || e.innerText || e.value || "").trim().replace(/\s+/g, " ").slice(0, 70);
  return {
    title: document.title,
    buttons: [...document.querySelectorAll("button, [role=button]")].filter(vis).map((e) => `${desc(e)}  "${txt(e)}"`),
    links: [...document.querySelectorAll("a[href]")].filter(vis).slice(0, 30).map((e) => `"${txt(e)}" -> ${e.getAttribute("href")}`),
    inputs: [...document.querySelectorAll("input, textarea, select, [contenteditable=true]")].filter(vis)
      .map((e) => `${desc(e)} type=${e.type || ""} placeholder="${e.placeholder || ""}" disabled=${!!e.disabled}`),
    scrollers: [...document.querySelectorAll("*")]
      .filter((e) => /(auto|scroll)/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight)
      .map((e) => `${desc(e)} scrollHeight=${e.scrollHeight} clientHeight=${e.clientHeight}`),
    pageHeight: document.documentElement.scrollHeight,
  };
});
await page.screenshot({ path: shot, type: "jpeg", quality: 60 });
await browser.close();

if (failed) console.log("PLAN FAILED:", failed);
console.log(`title: ${info.title}   page height: ${info.pageHeight}`);
for (const k of ["buttons", "inputs", "links", "scrollers"]) {
  console.log(`\n${k.toUpperCase()} (${info[k].length})`);
  info[k].forEach((l) => console.log("  " + l));
}
console.log(`\nscreenshot: ${shot}`);
