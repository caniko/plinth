(() => {
  const root = document.body;
  const menu = root.querySelector(".company-menu");
  const navigation = root.querySelector(".company-nav-links");
  if (!menu || !navigation) return;
  const wide = matchMedia(`(min-width: ${root.dataset.navBreakpoint}px)`);
  let open = false;
  function updateMenu() {
    menu.hidden = wide.matches;
    navigation.hidden = !wide.matches && !open;
    menu.setAttribute("aria-expanded", String(!wide.matches && open));
    menu.textContent = open ? "Close" : "Menu";
  }
  menu.addEventListener("click", () => { open = !open; updateMenu(); });
  navigation.addEventListener("click", event => {
    if (event.target.closest("a") && open) { open = false; updateMenu(); }
  });
  document.addEventListener("keydown", event => {
    if (event.key === "Escape" && open) { open = false; updateMenu(); menu.focus(); }
  });
  wide.addEventListener("change", () => { open = false; updateMenu(); });
  updateMenu();
  root.dataset.companyReady = "true";
})();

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
})();
