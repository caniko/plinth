import { expect, test, type Locator, type Page } from "@playwright/test";

const widget = (page: Page, id: string) => page.locator(`[data-widget-id="${id}"]`);
const launch = (host: Locator) => host.locator(".pp-widget-launch");
const stage = (host: Locator) => host.locator(".pp-widget-stage");
const entry = (id: string) => new RegExp(`/assets/widgets/${id}/[^/]+/index\\.js(?:\\?|$)`);

async function expectMounted(host: Locator) {
  await expect(host.getByRole("img", { name: "Mounted widget" })).toBeVisible();
  await expect(host.locator(".pp-widget-fallback")).toBeHidden();
  await expect(host.locator('[role="status"]')).toBeEmpty();
}

async function expectWidth(host: Locator) {
  const { scrollWidth, innerWidth, width, height } = await host.evaluate(element => {
    const { width, height } = element.getBoundingClientRect();
    return { scrollWidth: document.documentElement.scrollWidth, innerWidth: window.innerWidth, width, height };
  });
  expect(scrollWidth).toBeLessThanOrEqual(innerWidth);
  expect(width).toBeLessThanOrEqual(innerWidth);
  expect(height).toBeGreaterThanOrEqual(540);
}

test("visible widget auto-mounts and clears its loading message", async ({ page }) => {
  const { promise: ready, resolve: release } = Promise.withResolvers<void>();
  await page.route(entry("visible-demo"), async route => {
    await ready;
    await route.continue();
  });
  const host = widget(page, "visible-demo");
  try {
    await page.goto("/");
    await expect(host.getByRole("status")).toHaveText("Loading interactive view…");
  } finally {
    release();
  }
  await expectMounted(host);
});

for (const activation of ["click", "Enter", "Space"] as const) {
  test(`manual ${activation} mounts and moves focus to the stage`, async ({ page }) => {
    await page.goto("/");
    const host = widget(page, "click-demo");
    const button = launch(host);
    await expect(stage(host)).toBeHidden();
    await expect(button).toBeEnabled();
    if (activation === "click") {
      await button.click();
    } else {
      await button.focus();
      await page.keyboard.press(activation);
    }
    await expectMounted(host);
    await expect(stage(host)).toBeFocused();
  });
}

test("a failed import restores the poster and focus; Reload to retry reloads and mounts", async ({ page }) => {
  const url = entry("click-demo");
  await page.route(url, route => route.abort());
  await page.goto("/");
  const host = widget(page, "click-demo");
  await launch(host).click();
  await expect(host.getByRole("status")).toHaveText("The interactive view could not be loaded.");
  await expect(host.getByRole("img", { name: "Widget preview" })).toBeVisible();
  await expect(stage(host)).toBeHidden();
  const reload = host.getByRole("button", { name: "Reload to retry" });
  await expect(reload).toBeEnabled();
  await expect(reload).toBeFocused();
  await page.unroute(url);
  await Promise.all([page.waitForNavigation(), reload.click()]);
  await launch(host).click();
  await expectMounted(host);
  await expect(stage(host)).toBeFocused();
});

test("a failed mount restores the poster and focus; Retry mounts in place", async ({ page }) => {
  await page.goto("/");
  await page.evaluate(() => { (globalThis as Record<string, unknown>).__plinthFailMountOnce = "click-demo"; });
  const host = widget(page, "click-demo");
  await launch(host).click();
  await expect(host.getByRole("status")).toHaveText("The interactive view could not be loaded.");
  await expect(host.getByRole("img", { name: "Widget preview" })).toBeVisible();
  await expect(stage(host)).toBeHidden();
  const retry = host.getByRole("button", { name: "Retry interactive view" });
  await expect(retry).toBeEnabled();
  await expect(retry).toBeFocused();
  await retry.click();
  await expectMounted(host);
  await expect(stage(host)).toBeFocused();
});

test("WebGL 2 widget fits before and after mount", async ({ page }) => {
  await page.goto("/graphics/");
  const host = widget(page, "webgl-demo");
  await expect(host.getByRole("img", { name: "Graphics preview" })).toBeVisible();
  await expectWidth(host);
  await launch(host).click();
  await expectMounted(host);
  await expectWidth(host);
});

for (const [label, capability] of [
  ["WebGL 2", "WebGL 2"],
  ["WebAssembly", "WebAssembly"],
  ["WebGPU", "WebGPU"],
  ["WebGPU (no adapter)", "WebGPU"],
] as const) {
  test(`unavailable ${label} leaves a static fallback without fetching the widget`, async ({ page }) => {
    await page.addInitScript(mode => {
      if (mode === "WebAssembly") {
        Object.defineProperty(window, "WebAssembly", { value: undefined });
      } else if (mode === "WebGPU") {
        Object.defineProperty(navigator, "gpu", { value: undefined });
      } else if (mode === "WebGPU (no adapter)") {
        Object.defineProperty(navigator, "gpu", { value: { requestAdapter: async () => null } });
      } else {
        const getContext = HTMLCanvasElement.prototype.getContext;
        Object.defineProperty(HTMLCanvasElement.prototype, "getContext", {
          value(this: HTMLCanvasElement, type: string, ...args: unknown[]) {
            return type === "webgl2" ? null : Reflect.apply(getContext, this, [type, ...args]);
          },
        });
      }
    }, label);
    const requests: string[] = [];
    page.on("request", request => {
      if (new URL(request.url()).pathname.startsWith("/assets/widgets/")) requests.push(request.url());
    });
    await page.goto(capability === "WebAssembly" ? "/" : "/graphics/");
    const host = widget(page, capability === "WebAssembly" ? "visible-demo" : capability === "WebGPU" ? "webgpu-demo" : "webgl-demo");
    await expect(host.getByRole("status")).toHaveText(`This interactive view requires ${capability}, which is unavailable in this browser.`);
    await expect(host.locator(".pp-widget-fallback")).toBeVisible();
    await expect(launch(host)).toBeDisabled();
    await expect(launch(host)).toBeHidden();
    await expect(host.getByRole("button", { name: /Retry|Reload/ })).toHaveCount(0);
    if (capability === "WebGL 2") {
      await expect(host.getByRole("img", { name: "Graphics preview" })).toBeVisible();
      await expect(host.getByText("Static graphics fallback")).toBeVisible();
      await expectWidth(host);
    }
    expect(requests).toEqual([]);
  });
}

test.describe("JavaScript disabled", () => {
  test.use({ javaScriptEnabled: false });
  test("poster and explanation remain visible and launch is disabled", async ({ page }) => {
    await page.goto("/");
    const host = widget(page, "click-demo");
    await expect(host.getByRole("img", { name: "Widget preview" })).toBeVisible();
    await expect(launch(host)).toBeDisabled();
    const explanation = host.locator("noscript > p");
    await expect(explanation).toBeVisible();
    await expect(explanation).toHaveText("JavaScript is required to launch the interactive view.");
  });
});

test("blocked loader leaves the poster visible and launch disabled", async ({ page }) => {
  await page.route("**/plinth-widget-loader.mjs", route => route.abort());
  await page.goto("/");
  const host = widget(page, "click-demo");
  await expect(host.getByRole("img", { name: "Widget preview" })).toBeVisible();
  await expect(launch(host)).toBeDisabled();
  await expect(stage(host)).toBeHidden();
});

test("pagehide unmounts and BFCache restoration reinitializes widgets", async ({ page }) => {
  await page.addInitScript(() => {
    window.addEventListener("pageshow", event => {
      document.documentElement.dataset.restoredFromCache = String(event.persisted);
    });
  });
  await page.goto("/");
  const visible = widget(page, "visible-demo");
  const manual = widget(page, "click-demo");
  await expectMounted(visible);
  await launch(manual).click();
  await expectMounted(manual);

  await page.goto("/graphics/");
  await page.goBack({ waitUntil: "commit" });

  await expect(page.locator("html")).toHaveAttribute("data-restored-from-cache", "true");
  await expect(stage(visible)).toHaveAttribute("data-aborted-on-unmount", "true");
  await expect(stage(manual)).toHaveAttribute("data-aborted-on-unmount", "true");
  await expect(manual.locator("canvas")).toHaveCount(0);
  await expect(manual.getByRole("img", { name: "Widget preview" })).toBeVisible();
  await expectMounted(visible);
  await launch(manual).click();
  await expectMounted(manual);
});

test("BFCache restore re-enables WebGPU launch when an adapter becomes available", async ({ page }) => {
  await page.addInitScript(() => {
    window.addEventListener("pageshow", event => {
      document.documentElement.dataset.restoredFromCache = String(event.persisted);
    });
    let calls = 0;
    Object.defineProperty(navigator, "gpu", {
      value: { requestAdapter: async () => (++calls === 1 ? null : {}) },
    });
  });
  await page.goto("/graphics/");
  const host = widget(page, "webgpu-demo");
  await expect(host.getByRole("status")).toHaveText("This interactive view requires WebGPU, which is unavailable in this browser.");
  await expect(launch(host)).toBeHidden();

  await page.goto("/");
  await page.goBack({ waitUntil: "commit" });

  await expect(page.locator("html")).toHaveAttribute("data-restored-from-cache", "true");
  await expect(launch(host)).toBeVisible();
  await expect(launch(host)).toBeEnabled();
  await expect(host.locator('[role="status"]')).toBeEmpty();
  await launch(host).click();
  await expectMounted(host);
});

test("BFCache restore retains Reload to retry after a throwing entry module", async ({ page }) => {
  await page.addInitScript(() => {
    window.addEventListener("pageshow", event => {
      document.documentElement.dataset.restoredFromCache = String(event.persisted);
    });
  });
  let evalRequests = 0;
  const url = entry("click-demo");
  await page.route(url, route => {
    evalRequests++;
    return route.fulfill({ contentType: "text/javascript", body: 'throw new Error("module eval failed");' });
  });
  await page.goto("/");
  const host = widget(page, "click-demo");
  await launch(host).click();
  await expect(host.getByRole("status")).toHaveText("The interactive view could not be loaded.");
  await expect(host.getByRole("button", { name: "Reload to retry" })).toBeEnabled();

  await page.goto("/graphics/");
  await page.goBack({ waitUntil: "commit" });

  await expect(page.locator("html")).toHaveAttribute("data-restored-from-cache", "true");
  await expect(host.getByRole("status")).toHaveText("The interactive view could not be loaded.");
  const reload = host.getByRole("button", { name: "Reload to retry" });
  await expect(reload).toBeVisible();
  await expect(reload).toBeEnabled();
  await expect(stage(host)).toBeHidden();
  expect(evalRequests).toBe(1);

  await page.unroute(url);
  await Promise.all([page.waitForNavigation(), reload.click()]);
  await launch(host).click();
  await expectMounted(host);
});
