const root = document.documentElement;
const dark = matchMedia("(prefers-color-scheme: dark)");
const motion = matchMedia("(prefers-reduced-motion: reduce)");

const roles = [
  ["paper", "paper", "ui-background", "#0d1117", "#f7f6f2"],
  ["surface", "surface", "ui-surface", "#161b22", "#eeede6"],
  ["ink", "ink", "ui-foreground", "#e6edf3", "#262a25"],
  ["inkSoft", "ink-soft", "ui-foreground-muted", "#8b949e", "#62685d"],
  ["line", "line", "ui-border", "#30363d", "#d9dcd2"],
  ["accent", "accent", "ui-accent", "#58a6ff", "#3f5e45"],
  ["accentSoft", "accent-soft", "ui-accent-muted", "#58a6ff", "#e3e8dd"],
  ["secondary", "secondary", "status-success", "#3fb950", "#314a36"],
];

function readTheme(host) {
  const style = getComputedStyle(host);
  const theme = { scheme: [root.dataset.theme, root.dataset.colorScheme, style.colorScheme]
    .find(value => value === "light" || value === "dark") };
  for (const [key, name, broker] of roles) {
    theme[key] = [`--pp-${name}`, `--tb-${broker}`, `--tb-${name}`, `--pc-${name}`]
      .map(token => style.getPropertyValue(token).trim())
      .find(Boolean);
  }
  for (const [key, name, , darkColor, lightColor] of roles) {
    theme[key] ??= style.getPropertyValue(`--pp-default-${name}`).trim()
      || (theme.scheme === "light" ? lightColor : darkColor);
  }
  if (!theme.scheme) {
    // Fixed palettes can disagree with the system preference.
    try {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 1;
      const ctx = canvas.getContext("2d");
      if (ctx) {
        ctx.fillStyle = getComputedStyle(document.body).backgroundColor;
        if (theme.paper) ctx.fillStyle = theme.paper;
        ctx.fillRect(0, 0, 1, 1);
        const [r, g, b, alpha] = ctx.getImageData(0, 0, 1, 1).data;
        if (alpha === 255) theme.scheme = r * .2126 + g * .7152 + b * .0722 < 128 ? "dark" : "light";
      }
    } catch {
      // Some privacy settings disallow canvas readback.
    }
    theme.scheme ??= dark.matches ? "dark" : "light";
  }
  return theme;
}

function missingCapability(requires) {
  if (typeof WebAssembly !== "object" || typeof WebAssembly.instantiate !== "function") {
    return "WebAssembly";
  }
  if (requires.includes("webgl2")) {
    const gl = document.createElement("canvas").getContext("webgl2");
    if (!gl) return "WebGL 2";
    gl.getExtension("WEBGL_lose_context")?.loseContext();
  }
  if (requires.includes("webgpu") && (!navigator.gpu || typeof navigator.gpu.requestAdapter !== "function")) {
    return "WebGPU";
  }
}

const failedImports = new Set();

function setup(host) {
  const {
    widgetId: id, widgetWasm: wasm, widgetEntry: entry, widgetAssetBase: base,
    widgetMountMode: mode, widgetRequires: requires,
  } = host.dataset;
  const fallback = host.querySelector(".pp-widget-fallback");
  const stage = host.querySelector(".pp-widget-stage");
  const button = host.querySelector(".pp-widget-launch");
  const status = host.querySelector(".pp-widget-status");
  const propsNode = host.querySelector(".pp-widget-props");
  const label = button.textContent;
  const lifecycle = new AbortController();
  const eventOptions = { signal: lifecycle.signal };
  const required = requires.split(",");
  const entryUrl = new URL(entry, document.baseURI).href;
  let controller, handle, theme, inView, reportedVisibility;
  let importFailed = failedImports.has(entryUrl);
  let autoObserver;
  const note = (text = "") => {
    status.hidden = !text;
    status.textContent = text;
  };
  const unsupported = capability => {
    button.hidden = true;
    button.disabled = true;
    note(`This interactive view requires ${capability}, which is unavailable in this browser.`);
  };
  const missing = missingCapability(required);
  if (missing) {
    unsupported(missing);
    return;
  }
  function notify(method, value) {
    try {
      handle?.[method]?.(value);
    } catch (error) {
      console.error(`Widget ${id}: ${method} failed`, error);
    }
  }
  function themeChanged() {
    if (!handle) return;
    const next = readTheme(host);
    if (Object.keys(next).some(key => next[key] !== theme[key])) {
      theme = next;
      notify("onThemeChange", next);
    }
  }
  function visibilityChanged() {
    const visible = inView && !document.hidden;
    if (handle && inView !== undefined && visible !== reportedVisibility) {
      reportedVisibility = visible;
      notify("onVisibilityChange", visible);
    }
  }
  function unmount(instance) {
    try {
      instance?.unmount?.();
    } catch (error) {
      console.error(`Widget ${id}: unmount failed`, error);
    }
  }
  function reset() {
    controller?.abort();
    unmount(handle);
    controller = handle = reportedVisibility = undefined;
    stage.hidden = true;
    stage.inert = false;
    stage.replaceChildren();
    fallback.hidden = false;
    host.classList.remove("pp-widget-mounting");
    button.disabled = lifecycle.signal.aborted;
  }
  async function launch() {
    if (importFailed) {
      window.location.reload();
      return;
    }
    if (controller || lifecycle.signal.aborted) return;
    autoObserver?.disconnect();
    const attempt = new AbortController();
    controller = attempt;
    const focus = document.activeElement === button;
    button.disabled = true;
    note("Loading interactive view…");
    let phase = "import";
    try {
      const assetBaseUrl = new URL(base, document.baseURI).href;
      const wasmUrl = wasm ? new URL(wasm, document.baseURI).href : "";
      const props = JSON.parse(propsNode.textContent);
      const module = await import(entryUrl);
      phase = "mount";
      if (attempt.signal.aborted) return;
      theme = readTheme(host);
      stage.inert = true;
      host.classList.add("pp-widget-mounting");
      const instance = await module.mount(stage, {
        id, wasmUrl, assetBaseUrl, props, theme, reducedMotion: motion.matches, signal: attempt.signal,
      });
      if (attempt.signal.aborted) {
        unmount(instance);
        return;
      }
      if (!instance || typeof instance !== "object" || typeof instance.unmount !== "function"
        || (instance.onThemeChange !== undefined && typeof instance.onThemeChange !== "function")
        || (instance.onVisibilityChange !== undefined && typeof instance.onVisibilityChange !== "function")) {
        if (typeof instance?.unmount === "function") unmount(instance);
        throw new TypeError("Widget mount() must return a lifecycle handle with unmount()");
      }
      handle = instance;
      host.classList.remove("pp-widget-mounting");
      stage.hidden = false;
      stage.inert = false;
      fallback.hidden = true;
      note();
      if (focus && (document.activeElement === document.body || document.activeElement === button)) {
        stage.tabIndex = -1;
        stage.focus({ preventScroll: true });
      }
      themeChanged();
      visibilityChanged();
    } catch (error) {
      if (attempt.signal.aborted) return;
      console.error(`Widget ${id}: mount failed`, error);
      importFailed = phase === "import";
      if (importFailed) failedImports.add(entryUrl);
      reset();
      button.textContent = importFailed ? "Reload to retry" : "Retry interactive view";
      note("The interactive view could not be loaded.");
      if (focus && document.activeElement === document.body) button.focus({ preventScroll: true });
    }
  }

  let observer, intersection;
  const activate = () => {
    if (lifecycle.signal.aborted) return;
    button.hidden = false;
    button.disabled = false;
    button.addEventListener("click", launch, eventOptions);
    if (importFailed) {
      button.textContent = "Reload to retry";
      note("The interactive view could not be loaded.");
      return;
    }
    note();
    observer = new MutationObserver(themeChanged);
    observer.observe(root, { attributes: true, attributeFilter: ["data-theme", "data-color-scheme", "data-palette", "class", "style"] });
    dark.addEventListener("change", themeChanged, eventOptions);
    document.addEventListener("visibilitychange", visibilityChanged, eventOptions);

    if ("IntersectionObserver" in window) {
      intersection = new IntersectionObserver(([item]) => {
        inView = item.isIntersecting;
        visibilityChanged();
      });
      intersection.observe(host);
      if (mode === "visible") {
        autoObserver = new IntersectionObserver(([item]) => {
          if (item.isIntersecting) launch();
        }, { rootMargin: "200px 0px" });
        autoObserver.observe(host);
      }
    } else {
      inView = true;
    }
    if (mode === "eager") launch();
  };
  window.addEventListener("pagehide", () => {
    lifecycle.abort();
    observer?.disconnect();
    intersection?.disconnect();
    autoObserver?.disconnect();
    reset();
    if (!importFailed) {
      note();
      button.textContent = label;
    }
  }, { once: true });
  if (required.includes("webgpu")) {
    Promise.resolve().then(() => navigator.gpu.requestAdapter()).then(
      adapter => {
        if (lifecycle.signal.aborted) return;
        if (adapter) activate();
        else unsupported("WebGPU");
      },
      () => { if (!lifecycle.signal.aborted) unsupported("WebGPU"); },
    );
  } else {
    activate();
  }
}

function initialize() {
  document.querySelectorAll("[data-plinth-widget]").forEach(setup);
}
initialize();
window.addEventListener("pageshow", event => {
  if (event.persisted) initialize();
});
