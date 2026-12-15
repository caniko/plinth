(() => {
  const root = document.body;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const controls = document.querySelectorAll(".company-hero:not(.hero--editorial) .company-motion-toggle");
  let paused = false;
  function updateMotion() {
    const state = root.dataset.motionEnabled !== "true" ? "off" : reduced.matches ? "reduced" : paused ? "paused" : document.hidden ? "hidden" : "playing";
    root.dataset.motionState = state;
    for (const control of controls) {
      control.hidden = state === "off" || state === "reduced";
      control.setAttribute("aria-pressed", String(paused));
      // Keep the glyph in its aria-hidden span so it is never announced.
      control.firstChild.textContent = paused ? "Resume motion " : "Pause motion ";
      control.lastElementChild.textContent = paused ? "▷" : "Ⅱ";
    }
  }
  for (const control of controls) control.addEventListener("click", () => { paused = !paused; updateMotion(); });
  reduced.addEventListener("change", updateMotion);
  document.addEventListener("visibilitychange", updateMotion);
  updateMotion();
  root.dataset.companyReady = "true";
})();
