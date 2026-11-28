import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { setImmediate } from "node:timers/promises";
import { test } from "node:test";

const workspace = new URL("../src/", import.meta.url);
const css = readFileSync(new URL("style.css", workspace), "utf8");
const browser = (host, properties = {}) => {
  globalThis.document = Object.assign(new EventTarget(), {
    hidden: false, querySelectorAll: () => [host], ...properties,
  });
  globalThis.window = new EventTarget();
};

for (const [index, scheme] of ["dark", "light"].entries()) {
  test(`unthemed widgets receive the CSS ${scheme} palette`, async () => {
    let capture;
    const mounted = new Promise(resolve => { capture = resolve; });
    globalThis.captureTheme = capture;
    browser({
      dataset: {
        widgetId: "example", widgetAssetBase: "/assets/example/", widgetMountMode: "eager",
        widgetRequires: "", widgetWasm: "",
        widgetEntry: "data:text/javascript,export function mount(host,ctx){captureTheme(ctx.theme);return {unmount(){}}}",
      },
      classList: { add() {}, remove() {} },
      querySelector: () => ({ textContent: "{}", addEventListener() {}, replaceChildren() {} }),
    }, { baseURI: "https://example.test/", documentElement: { dataset: { theme: scheme } } });
    globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
    globalThis.getComputedStyle = () => ({ getPropertyValue: () => "" });
    globalThis.MutationObserver = class { observe() {} };
    await import(new URL(`bricks/widget/loader.mjs?${scheme}`, workspace));
    const theme = await mounted;
    assert.equal(theme.scheme, scheme);
    const names = ["paper", "surface", "ink", "ink-soft", "line", "accent", "accent-soft", "secondary"];
    for (const name of names) {
      const values = [...css.matchAll(new RegExp(`--pp-default-${name}: (#[0-9a-f]{6});`, "g"))];
      const key = name.replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());
      assert.equal(theme[key], values[index][1]);
    }
    const interactiveRules = css.slice(css.indexOf(":is(.pp-widget-section"));
    assert.doesNotMatch(interactiveRules, new RegExp(`var\\(--pp-(?:${names.join("|")})\\)`));
  });
}

function widget(mountBody) {
  const fallback = { hidden: false };
  const stage = { hidden: true, replaceChildren() {} };
  const button = Object.assign(new EventTarget(), { disabled: false, textContent: "Launch" });
  const status = { hidden: true };
  const nodes = { fallback, stage, launch: button, status, props: { textContent: "{}" } };
  browser({
    dataset: {
      widgetId: "example", widgetAssetBase: "/assets/example/", widgetMountMode: "click",
      widgetRequires: "", widgetWasm: "",
      widgetEntry: `data:text/javascript,${encodeURIComponent(`export function mount() { ${mountBody} }`)}`,
    },
    classList: { add() {}, remove() {} },
    querySelector: selector => nodes[selector.slice(".pp-widget-".length)],
  }, { baseURI: "https://example.test/", documentElement: { dataset: { theme: "dark" } } });
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
  globalThis.getComputedStyle = () => ({
    getPropertyValue: token => token === "--pp-accent" ? document.documentElement.dataset.palette ?? "" : "",
  });
  return { fallback, stage, button, status };
}

for (const [index, body] of ["", "return {}", "return { unmount() {}, onVisibilityChange: true }"].entries()) {
  test(`widget recovers from invalid lifecycle handle ${index + 1}`, async t => {
    const { fallback, stage, button, status } = widget(body);
    globalThis.MutationObserver = class { observe() {} };
    let logged;
    t.mock.method(console, "error", (_, error) => { logged = error; });
    await import(new URL(`bricks/widget/loader.mjs?invalid=${index}`, workspace));
    button.dispatchEvent(new Event("click"));
    await setImmediate();
    assert.equal(fallback.hidden, false);
    assert.equal(stage.hidden, true);
    assert.equal(button.disabled, false);
    assert.equal(button.textContent, "Retry interactive view");
    assert.equal(status.hidden, false);
    assert.match(status.textContent, /could not be loaded/);
    assert.ok(logged instanceof TypeError);
  });
}

test("widget notifies the mounted handle when the broker palette changes", async t => {
  const { button, stage } = widget("return { unmount() {}, onThemeChange(theme) { capturePalette(theme.accent); } }");
  let observedMutation, accent;
  globalThis.capturePalette = value => { accent = value; };
  t.after(() => { delete globalThis.capturePalette; });
  globalThis.MutationObserver = class {
    constructor(callback) { this.callback = callback; }
    observe(target, options) {
      observedMutation = (name, value) => {
        target.dataset[name] = value;
        if (options.attributeFilter.includes(`data-${name}`)) this.callback();
      };
    }
  };
  await import(new URL("bricks/widget/loader.mjs?palette", workspace));
  button.dispatchEvent(new Event("click"));
  await setImmediate();
  assert.equal(stage.hidden, false);
  observedMutation("palette", "#abc");
  assert.equal(accent, "#abc");
});

const nexus = new URL("bricks/nexus_highlights/highlights.mjs", workspace);
const emptyHighlights = {
  schema_version: 1, generated_at: "2026-11-28T12:00:00Z",
  portfolio: { published_findings: 0, audit_bundles_published: 0 },
  tracks: { sorrel: { published_count: 0 }, phemus: { published_count: 0 } },
  recent: [],
};
function highlights(dataset) {
  const pending = { hidden: false };
  const live = { hidden: true, replaceChildren() {} };
  browser({
    dataset: { endpoint: "/live", snapshotUrl: "/snapshot", track: "all", ...dataset },
    querySelector: selector => selector === ".pp-nexus-pending" ? pending : live,
  });
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: { onLine: true } });
  return { pending, live };
}

for (const [label, data] of Object.entries({
  "missing tracks": { ...emptyHighlights, tracks: undefined },
  "missing portfolio": { ...emptyHighlights, portfolio: undefined },
  "blank generated_at": { ...emptyHighlights, generated_at: "  " },
  "missing published_count": {
    ...emptyHighlights, tracks: { ...emptyHighlights.tracks, sorrel: {} },
    recent: [{ track: "sorrel", title: "Unpublished" }],
  },
  "missing track count with empty recent": {
    ...emptyHighlights, tracks: { ...emptyHighlights.tracks, sorrel: {} },
    recent: [],
  },
  "null recent item": {
    ...emptyHighlights, recent: [null],
  },
  "zero published_count": {
    ...emptyHighlights, recent: [{ track: "sorrel", title: "Unpublished" }],
  },
  "valid empty": emptyHighlights,
})) {
  test(`Nexus validates highlights payload: ${label}`, async t => {
    const { pending, live } = highlights({});
    const calls = [];
    t.mock.method(globalThis, "fetch", async url => {
      calls.push(url);
      return { ok: true, json: async () => url === "/live" ? data : emptyHighlights };
    });
    await import(`${nexus}?payload=${encodeURIComponent(label)}`);
    await setImmediate();
    assert.deepEqual(calls, data === emptyHighlights ? ["/live"] : ["/live", "/snapshot"]);
    assert.equal(pending.hidden, false);
    assert.equal(live.hidden, true);
  });
}

for (const [protocol, expected] of [["https", "wss"], ["http", "ws"]]) {
  test(`root-relative Nexus socket resolves to ${expected}`, async () => {
    highlights({ wsEndpoint: "/highlights/ws?format=bin&track=all" });
    window.location = new URL(`${protocol}://example.test:1234/site/`);
    let opened;
    globalThis.WebSocket = class extends EventTarget {
      constructor(url) { super(); opened = url.href; }
      close() {}
    };
    await import(`${nexus}?${protocol}`);
    window.dispatchEvent(new Event("pagehide"));
    assert.equal(opened, `${expected}://example.test:1234/highlights/ws?format=json&track=all`);
  });
}

for (const phase of ["headers", "body", "hidden", "pagehide"]) {
  test(`Nexus handles a live HTTP stall: ${phase}`, async t => {
    highlights({});
    const calls = [];
    const timers = new Set();
    let liveSignal;
    t.mock.method(globalThis, "setTimeout", callback => (timers.add(callback), callback));
    t.mock.method(globalThis, "clearTimeout", callback => timers.delete(callback));
    t.mock.method(globalThis, "fetch", (url, { signal }) => {
      calls.push(url);
      if (url === "/snapshot") return Promise.resolve({ ok: true, json: async () => emptyHighlights });
      liveSignal = signal;
      const stall = () => new Promise((_, reject) => {
        signal.addEventListener("abort", () => reject(signal.reason), { once: true });
      });
      return phase === "headers" ? stall() : Promise.resolve({ ok: true, json: stall });
    });
    await import(`${nexus}?${phase}`);
    assert.deepEqual(calls, ["/live"]);
    assert.equal(timers.size, 1);
    if (phase === "hidden") {
      document.hidden = true;
      document.dispatchEvent(new Event("visibilitychange"));
    } else if (phase === "pagehide") {
      window.dispatchEvent(new Event("pagehide"));
    } else {
      [...timers][0]();
    }
    assert.equal(liveSignal.aborted, true);
    await setImmediate();
    assert.deepEqual(calls, phase === "headers" || phase === "body" ? ["/live", "/snapshot"] : ["/live"]);
    assert.equal(timers.size, 0);
  });
}

test("Nexus aborts non-2xx response bodies before snapshot fallback", async t => {
  highlights({});
  const calls = [];
  const timers = new Set();
  let liveSignal;
  let cancelled = false;
  t.mock.method(globalThis, "setTimeout", callback => (timers.add(callback), callback));
  t.mock.method(globalThis, "clearTimeout", callback => timers.delete(callback));
  t.mock.method(globalThis, "fetch", async (url, { signal }) => {
    calls.push(url);
    if (url === "/snapshot") return { ok: true, json: async () => emptyHighlights };
    liveSignal = signal;
    const body = new ReadableStream({ cancel() { cancelled = true; } });
    signal.addEventListener("abort", () => body.cancel(), { once: true });
    return { ok: false, status: 503, body };
  });
  await import(`${nexus}?non-2xx`);
  await setImmediate();
  assert.deepEqual(calls, ["/live", "/snapshot"]);
  assert.equal(liveSignal.aborted, true);
  assert.equal(cancelled, true);
  assert.equal(timers.size, 0);
});
