import { test, expect, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { setTimeout as delay } from "node:timers/promises";

const URL = "http://127.0.0.1:1126/";
const go = async (page: Page) => {
  await page.route("**/api/public/v1/highlights", route => route.fulfill({ status: 503 }));
  await page.goto(URL);
};

for (const width of [390, 768, 899, 900, 1440]) {
  test(`editorial layout and disclosure agree at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await go(page);
    await expect(page.locator("body")).toHaveAttribute("data-company-ready", "true");
    const mobile = width < 900;
    await expect(page.locator("h1 br")).toHaveCount(1);
    await expect(page.locator("h1")).toHaveCSS("opacity", "1");
    const art = page.locator(".pp-orbital-fallback");
    const shell = page.locator(".hero--editorial");
    const hero = (await shell.boundingBox())!;
    const artwork = (await art.boundingBox())!;
    expect(hero.x).toBe(0);
    expect(hero.width).toBe(width);
    expect((artwork.x + artwork.width / 2) / width).toBeCloseTo(mobile ? .5 : .73, 2);
    if (mobile) {
      await expect(page.locator(".pp-editorial-art")).toHaveCSS("height", "240px");
      expect((await page.locator("h1").boundingBox())!.y).toBeGreaterThan(artwork.y + artwork.height);
    }
    const cards = page.locator(".features-grid");
    const columns = await cards.evaluate(el => getComputedStyle(el).gridTemplateColumns.split(" ").length);
    expect(columns).toBe(mobile ? 1 : 3);
    if (!mobile) {
      const heights = await cards.locator(".feature-card").evaluateAll(els => els.map(el => el.getBoundingClientRect().height));
      expect(new Set(heights).size).toBe(1);
    }
    const heading = (await page.locator("#archive h2").boundingBox())!;
    const badge = (await page.locator(".pp-nexus-badge").boundingBox())!;
    if (mobile) expect(badge.y + badge.height).toBeLessThan(heading.y);
    else expect(badge.x).toBeGreaterThan(heading.x);
    await expect(page.locator(".company-header")).toHaveCSS("position", "sticky");
    await expect(page.locator(".site-footer")).toHaveCSS("background-color", "rgb(17, 27, 48)");
    await expect(page.locator(".company-eyebrow").first()).toHaveCSS("font-family", /IBM Plex Mono/);
    const menu = page.getByRole("button", { name: "Menu" });
    if (mobile) {
      expect((await menu.boundingBox())!.height).toBeGreaterThanOrEqual(48);
      await menu.focus();
      await page.keyboard.press("Enter");
      const nav = page.getByRole("navigation").getByRole("link", { name: "Instruments" });
      expect((await nav.boundingBox())!.height).toBeGreaterThanOrEqual(48);
      await page.keyboard.press("Tab");
      await expect(nav).toBeFocused();
      await expect(nav).toHaveCSS("outline-style", "solid");
      await page.keyboard.press("Escape");
      await expect(menu).toBeFocused();
      await expect(nav).toBeHidden();
    } else {
      await expect(menu).toBeHidden();
      await expect(page.getByRole("navigation").getByRole("link", { name: "Instruments" })).toBeVisible();
    }
    if (width === 390 || width === 1440) {
      const result = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
      expect(result.violations).toEqual([]);
    }
  });
}

test("no-JS editorial page exposes art, navigation and both actions", async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false, viewport: { width: 390, height: 844 } });
  try {
    const page = await context.newPage();
    await go(page);
    await expect(page.locator(".pp-orbital-fallback")).toHaveCSS("opacity", "1");
    await expect(page.locator(".company-orbital-canvas")).toHaveCSS("opacity", "0");
    await expect(page.getByRole("navigation").getByRole("link", { name: "Instruments" })).toBeVisible();
    await expect(page.getByRole("link", { name: "Explore instruments" })).toBeVisible();
    await expect(page.getByRole("link", { name: "Browse the archive" })).toBeVisible();
    await expect(page.getByRole("region", { name: "Public highlights" })).toBeVisible();
  } finally {
    await context.close();
  }
});

test("orbital stops scheduling frames when paused, reduced or offscreen and redraws after resize", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => {
    const raf = window.requestAnimationFrame.bind(window);
    let requests = 0;
    Object.defineProperty(window, "frameRequests", { get: () => requests });
    window.requestAnimationFrame = callback => { requests++; return raf(callback); };
  });
  await go(page);
  const requests = () => page.evaluate(() => Reflect.get(window, "frameRequests") as number);
  const art = page.locator(".pp-editorial-art");
  const canvas = art.locator("canvas");
  const toggle = page.getByRole("button", { name: "Pause motion" });
  await expect(art).toHaveAttribute("data-orbital-ready", "");
  const first = await requests();
  await expect.poll(requests).toBeGreaterThan(first + 3);
  async function expectIdle() {
    const before = await requests();
    await delay(150);
    expect(await requests()).toBe(before);
  }
  await toggle.click();
  await expect(page.getByRole("button", { name: "Resume motion" })).toHaveAttribute("aria-pressed", "true");
  await expectIdle();
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(page.locator(".company-motion-toggle")).toBeHidden();
  await page.setViewportSize({ width: 900, height: 844 });
  await expect.poll(() => canvas.evaluate((el: HTMLCanvasElement) => {
    const pixel = el.getContext("2d")!.getImageData(Math.round(el.width * .73), Math.round(el.height * .52), 1, 1);
    return [...pixel.data];
  })).toEqual([248, 242, 214, 255]);
  await expectIdle();
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.getByRole("button", { name: "Resume motion" }).click();
  const resumed = await requests();
  await expect.poll(requests).toBeGreaterThan(resumed + 3);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.evaluate(() => scrollTo({ top: document.documentElement.scrollHeight, behavior: "instant" }));
  await expect(page.locator(".hero--editorial")).not.toBeInViewport();
  await expect(expectIdle).toPass({ timeout: 5000 });
  await page.evaluate(() => scrollTo({ top: 0, behavior: "instant" }));
  const offscreen = await requests();
  await expect.poll(requests).toBeGreaterThan(offscreen + 3);
});

test("missing canvas context keeps the fallback and does not disable nav", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => { HTMLCanvasElement.prototype.getContext = () => null; });
  await go(page);
  await expect(page.locator(".pp-orbital-fallback")).toHaveCSS("opacity", "1");
  await expect(page.getByRole("button", { name: "Pause motion" })).toBeHidden();
  await page.getByRole("button", { name: "Menu" }).click();
  await expect(page.getByRole("navigation").getByRole("link", { name: "Instruments" })).toBeVisible();
});
