// Shared Playwright action runner for probe.mjs and record.mjs.
//
// A plan is JSON: { "url": "...", "viewport": [1280, 720], "actions": [ ... ] }.
// Targets (T): { "role": "button", "name": "Ask question" } | { "text": "Grounded Answer" }
//              | { "selector": ".source-list button", "nth": 0 } | { "placeholder": "..." } | { "label": "..." }
//              Add "last": true to take the last match instead of the first.
// Actions ("do"):
//   goto {url}                      click {target}                 hover {target}
//   type {target, text, delay=45, clear=true}                      press {key}
//   wait {ms}                       waitFor {target | js, timeout=30000}
//   snapshot {selector, as}         waitChange {selector, from, timeout=60000, and?: js}
//   waitStable {selector="body", ms=2000, timeout=60000}
//   scrollTo {target, offset=120}   scrollTop {selector?}          mark {name}
// Every action accepts "mark": "name" (time recorded after it finishes) and
// "markBefore": "name" (recorded before it starts).

export function locate(page, t) {
  if (!t) throw new Error("action needs a target");
  let loc;
  if (t.role) loc = page.getByRole(t.role, t.name ? { name: t.name, exact: !!t.exact } : {});
  else if (t.text) loc = page.getByText(t.text, { exact: !!t.exact });
  else if (t.placeholder) loc = page.getByPlaceholder(t.placeholder);
  else if (t.label) loc = page.getByLabel(t.label);
  else if (t.selector) loc = page.locator(t.selector);
  else throw new Error("unknown target " + JSON.stringify(t));
  if (t.last) return loc.last();
  return loc.nth(t.nth ?? 0);
}

// Smoothly scroll the element's nearest scrollable ancestor (or the window) so the element
// sits `offset` px below the top of that container.
async function smoothScroll(page, handle, offset) {
  await handle.evaluate(async (el, offset) => {
    const scrollable = (n) => {
      for (let p = n.parentElement; p; p = p.parentElement) {
        const s = getComputedStyle(p);
        if (/(auto|scroll)/.test(s.overflowY) && p.scrollHeight > p.clientHeight) return p;
      }
      return document.scrollingElement;
    };
    const box = scrollable(el);
    const isRoot = box === document.scrollingElement;
    const top = isRoot ? 0 : box.getBoundingClientRect().top;
    const start = box.scrollTop;
    const end = Math.max(0, Math.min(start + el.getBoundingClientRect().top - top - offset, box.scrollHeight - box.clientHeight));
    for (let i = 1; i <= 40; i++) {
      const t = i / 40;
      box.scrollTop = start + (end - start) * (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2);
      await new Promise((r) => setTimeout(r, 18));
    }
  }, offset);
}

export async function runActions(page, actions, { mark = () => {}, log = console.log } = {}) {
  const snapshots = {};
  for (const [i, a] of actions.entries()) {
    log(`[${i}] ${a.do}${a.mark ? ` (mark ${a.mark})` : ""}`);
    if (a.markBefore) mark(a.markBefore);
    switch (a.do) {
      case "goto":
        await page.goto(a.url, { waitUntil: "networkidle", timeout: a.timeout ?? 60000 });
        break;
      case "click": {
        const el = locate(page, a.target);
        await el.scrollIntoViewIfNeeded();
        const bb = await el.boundingBox();
        if (bb) await page.mouse.move(bb.x + bb.width / 2, bb.y + bb.height / 2, { steps: 15 });
        await page.waitForTimeout(250);
        await el.click();
        break;
      }
      case "hover": {
        const bb = await locate(page, a.target).boundingBox();
        if (bb) await page.mouse.move(bb.x + bb.width / 2, bb.y + bb.height / 2, { steps: 15 });
        break;
      }
      case "type": {
        const el = locate(page, a.target);
        await el.click();
        if (a.clear !== false) await el.fill("");
        await el.pressSequentially(a.text, { delay: a.delay ?? 45 });
        break;
      }
      case "press":
        await page.keyboard.press(a.key);
        break;
      case "wait":
        await page.waitForTimeout(a.ms);
        break;
      case "waitFor":
        if (a.js) await page.waitForFunction(a.js, null, { timeout: a.timeout ?? 30000 });
        else await locate(page, a.target).waitFor({ state: a.state ?? "visible", timeout: a.timeout ?? 30000 });
        break;
      case "snapshot":
        snapshots[a.as] = await page.locator(a.selector ?? "body").first().innerText();
        break;
      case "waitChange":
        // Waits until the text differs from a snapshot (so an old result on screen is not
        // mistaken for the new one), and optionally until `and` (a JS expression) is true.
        await page.waitForFunction(
          ({ sel, before, and }) => {
            const el = document.querySelector(sel);
            return el && el.innerText !== before && (!and || (0, eval)(and));
          },
          { sel: a.selector ?? "body", before: snapshots[a.from], and: a.and },
          { timeout: a.timeout ?? 60000 },
        );
        break;
      case "waitStable": {
        const loc = page.locator(a.selector ?? "body").first();
        const need = a.ms ?? 2000;
        const deadline = Date.now() + (a.timeout ?? 60000);
        let prev = await loc.innerText();
        let stable = 0;
        while (stable < need && Date.now() < deadline) {
          await page.waitForTimeout(250);
          const cur = await loc.innerText();
          stable = cur === prev ? stable + 250 : 0;
          prev = cur;
        }
        break;
      }
      case "scrollTo":
        await smoothScroll(page, await locate(page, a.target).elementHandle(), a.offset ?? 120);
        break;
      case "scrollTop": {
        const sel = a.selector ?? null;
        await page.evaluate(async (sel) => {
          const box = sel ? document.querySelector(sel) : document.scrollingElement;
          if (!box) return;
          const start = box.scrollTop;
          for (let i = 1; i <= 30; i++) {
            const t = i / 30;
            box.scrollTop = start * (1 - (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2));
            await new Promise((r) => setTimeout(r, 18));
          }
        }, sel);
        break;
      }
      case "mark":
        break;
      default:
        throw new Error(`unknown action "${a.do}" at index ${i}`);
    }
    if (a.do === "mark") mark(a.name);
    if (a.mark) mark(a.mark);
  }
}
