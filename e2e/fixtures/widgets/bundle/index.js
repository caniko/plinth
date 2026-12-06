export function mount(stage, { id, signal }) {
  if (globalThis.__plinthFailMountOnce === id) {
    globalThis.__plinthFailMountOnce = null;
    throw new Error("Transient mount failure");
  }
  const canvas = document.createElement("canvas");
  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-label", "Mounted widget");
  if (id === "webgl-demo") {
    const gl = canvas.getContext("webgl2");
    gl.clearColor(0, 0.5, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
  }
  stage.append(canvas);
  return {
    unmount() {
      stage.dataset.abortedOnUnmount = String(signal.aborted);
      canvas.remove();
    },
  };
}
