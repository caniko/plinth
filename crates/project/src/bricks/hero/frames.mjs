const reduced = matchMedia("(prefers-reduced-motion: reduce)");

function enhance(stage) {
  const figures = [...stage.querySelectorAll(":scope > figure")];
  const controls = document.createElement("div");
  controls.className = "pp-frame-controls";
  controls.setAttribute("role", "group");
  controls.setAttribute("aria-label", "Choose a figure");
  const status = document.createElement("span");
  status.setAttribute("role", "status");
  let selected = 0;
  let introduced = false;
  let visible = false;

  function settle() {
    stage.removeAttribute("data-frame-motion");
  }
  function updateMotion() {
    if (!visible || document.hidden || reduced.matches) settle();
    else if (!introduced) stage.dataset.frameMotion = "intro";
    if (visible && !document.hidden) introduced = true;
  }
  function select(index) {
    introduced = true;
    settle();
    if (index === selected) return;
    if (visible && !document.hidden && !reduced.matches) stage.dataset.frameMotion = "change";
    figures[selected].hidden = true;
    buttons[selected].setAttribute("aria-pressed", "false");
    selected = index;
    figures[index].hidden = false;
    buttons[index].setAttribute("aria-pressed", "true");
    status.textContent = figures[index].querySelector("figcaption p").textContent;
  }

  const buttons = figures.map((figure, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = figure.querySelector("figcaption strong").textContent;
    button.setAttribute("aria-pressed", String(index === selected));
    button.addEventListener("click", () => select(index));
    button.addEventListener("keydown", event => {
      if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
      let next;
      switch (event.key) {
        case "ArrowLeft": case "ArrowUp": next = (index + figures.length - 1) % figures.length; break;
        case "ArrowRight": case "ArrowDown": next = (index + 1) % figures.length; break;
        case "Home": next = 0; break;
        case "End": next = figures.length - 1; break;
        default: return;
      }
      event.preventDefault();
      select(next);
      buttons[next].focus();
    });
    const image = figure.querySelector("img");
    function unavailable() {
      image.replaceWith(`Image unavailable. ${image.alt}`);
    }
    if (image.complete && !image.naturalWidth) unavailable();
    else image.addEventListener("error", unavailable, { once: true });
    return button;
  });

  const observer = new IntersectionObserver(entries => {
    visible = entries.at(-1).isIntersecting;
    updateMotion();
  });
  observer.observe(stage);
  document.addEventListener("visibilitychange", updateMotion);
  reduced.addEventListener("change", updateMotion);
  controls.append(...buttons);
  figures.forEach((figure, index) => { figure.hidden = index !== selected; });
  stage.prepend(controls, status);
}

for (const stage of document.querySelectorAll("[data-plinth-frames]")) enhance(stage);
