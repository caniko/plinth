const radians = Math.PI / 180;

function mount(canvas) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const art = canvas.parentElement;
  const fallback = art.querySelector(".pp-orbital-fallback");
  const hero = art.closest(".hero--editorial");
  const toggle = hero.querySelector(".company-motion-toggle");
  const factor = Number(canvas.dataset.parallaxFactor);
  const heroStyle = getComputedStyle(hero);
  const intensity = Number.parseFloat(heroStyle.getPropertyValue("--pc-motion-intensity"));
  const rawDuration = Number.parseFloat(heroStyle.getPropertyValue("--pc-motion-duration"));
  const speedScale = rawDuration > 0 ? 32 / rawDuration : 1;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const listeners = new AbortController();
  const { signal } = listeners;

  let width, height, size, x, y, heroHeight, accent, highlight, core;
  let visible = false;
  let paused = false;
  let suspended = false;
  let frame = null;
  let lastTime = null;
  let elapsed = 0;

  function draw(parallax) {
    if (!size) return;
    ctx.clearRect(0, 0, width, height);
    ctx.save();
    const offset = parallax ? factor * Math.min(Math.max(window.scrollY, 0), heroHeight) : 0;
    ctx.translate(x, y - offset);
    ctx.scale(size / 520, size / 520);
    const time = reduced.matches ? 0 : elapsed * speedScale;
    ctx.strokeStyle = accent;
    ctx.lineWidth = 1.4;
    ctx.globalAlpha = Math.min(1, .45 + intensity);
    for (let i = 0; i < 9; i++) {
      const rx = 98 + 14 * i;
      const ry = 47 + 6 * i;
      const tilt = 20 * i * radians + time * .006;
      ctx.beginPath();
      ctx.ellipse(0, 0, rx, ry, tilt, 0, 2 * Math.PI);
      ctx.stroke();
      if (i === 0 || i === 7) {
        const phase = i === 0 ? time * .23 : time * -.16;
        ctx.save();
        ctx.rotate(tilt);
        dot(rx * Math.cos(phase), ry * Math.sin(phase), 4, highlight, 12);
        ctx.restore();
      }
    }
    ctx.globalAlpha = 1;
    dot(0, 0, 5, core, 20);
    ctx.restore();
  }

  function dot(x, y, radius, color, glow) {
    ctx.save();
    ctx.fillStyle = color;
    ctx.shadowColor = color;
    ctx.shadowBlur = glow;
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, 2 * Math.PI);
    ctx.fill();
    ctx.restore();
  }

  function running() {
    return visible && !document.hidden && !paused && !reduced.matches;
  }

  function tick(now) {
    frame = null;
    if (!running()) return;
    if (lastTime !== null) elapsed += Math.min(now - lastTime, 50) / 1000;
    lastTime = now;
    draw(true);
    frame = requestAnimationFrame(tick);
  }

  function sync() {
    if (running()) {
      if (frame === null) frame = requestAnimationFrame(tick);
    } else {
      if (frame !== null) cancelAnimationFrame(frame);
      frame = null;
      lastTime = null;
    }
    toggle.hidden = reduced.matches;
    toggle.setAttribute("aria-pressed", String(paused));
    toggle.firstChild.textContent = paused ? "Resume motion " : "Pause motion ";
    toggle.lastElementChild.textContent = paused ? "▷" : "Ⅱ";
  }

  function resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const artRect = art.getBoundingClientRect();
    const fallbackRect = fallback.getBoundingClientRect();
    width = art.clientWidth;
    height = art.clientHeight;
    heroHeight = hero.offsetHeight;
    size = fallbackRect.width;
    x = fallbackRect.left - artRect.left + fallbackRect.width / 2;
    y = fallbackRect.top - artRect.top + fallbackRect.height / 2;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const style = getComputedStyle(hero);
    accent = style.getPropertyValue("--pp-orbit-accent").trim();
    highlight = style.getPropertyValue("--pp-orbit-highlight").trim();
    core = style.getPropertyValue("--pp-orbit-core").trim();
    draw(running());
    if (size && !art.hasAttribute("data-orbital-ready")) art.dataset.orbitalReady = "";
  }

  function suspend() {
    suspended = true;
    visible = false;
    visibility.disconnect();
    sizes.disconnect();
    if (frame !== null) cancelAnimationFrame(frame);
    frame = null;
    lastTime = null;
  }

  function resume() {
    if (!suspended) return;
    suspended = false;
    visibility.observe(art);
    sizes.observe(art);
    resize();
    sync();
  }

  const visibility = new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    sync();
  });
  const sizes = new ResizeObserver(resize);
  resize();
  sync();
  visibility.observe(art);
  sizes.observe(art);
  window.addEventListener("resize", resize, { signal, passive: true });
  document.addEventListener("visibilitychange", sync, { signal });
  reduced.addEventListener("change", () => { sync(); draw(running()); }, { signal });
  toggle.addEventListener("click", () => { paused = !paused; sync(); }, { signal });
  window.addEventListener("pagehide", event => {
    if (event.persisted) {
      suspend();
    } else {
      listeners.abort();
      visibility.disconnect();
      sizes.disconnect();
      if (frame !== null) cancelAnimationFrame(frame);
    }
  }, { signal });
  window.addEventListener("pageshow", event => {
    if (event.persisted) resume();
  }, { signal });
}

document.querySelectorAll(".company-orbital-canvas").forEach(mount);
