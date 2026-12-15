(() => {
  const nav = document.querySelector(".company-nav, .top-nav[data-nav-breakpoint]");
  const menu = nav?.querySelector(".company-menu, .pp-menu");
  const navigation = nav?.querySelector("#company-navigation");
  if (!menu || !navigation) return;
  const breakpoint = nav.dataset.navBreakpoint || document.body.dataset.navBreakpoint;
  const wide = matchMedia(`(min-width: ${breakpoint}px)`);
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
})();
