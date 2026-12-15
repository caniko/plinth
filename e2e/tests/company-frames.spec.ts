import { test, expect, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";

const views = [
  { name: "project", port: 1127, primary: "Open SVG", secondary: "Drawings", breakpoint: 760 },
  { name: "company", port: 1128, primary: "Open Folio", secondary: "Index", breakpoint: 900 },
];

async function capture(page: Page, name: string) {
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all(document.getAnimations().map(a => a.finished));
  });
  const width = page.viewportSize()!.width;
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
  await page.screenshot({ path: `../target/company-evidence/local/frames-${name}-${width}.png`, fullPage: true });
}

for (const view of views) {
  const url = `http://127.0.0.1:${view.port}/`;
  test(`${view.name}: select, interrupt, reset and follow the visible drawing`, async ({ page }) => {
    await page.goto(url);
    const stage = page.locator("[data-plinth-frames]");
    const buttons = stage.getByRole("button");
    const visible = stage.getByRole("figure");
    await expect(buttons.first()).toHaveAttribute("aria-pressed", "true");
    await expect(visible).toHaveCount(1);
    await expect(stage).toHaveAttribute("data-frame-motion", "intro");
    await capture(page, view.name);
    const initial = await visible.boundingBox();
    await buttons.first().press("ArrowRight");
    await expect(buttons.last()).toBeFocused();
    await expect(stage.getByRole("status")).toHaveText(await visible.locator("p").innerText());
    await page.emulateMedia({ reducedMotion: "reduce" });
    await expect(stage).not.toHaveAttribute("data-frame-motion", /.+/);
    await buttons.last().press("Home");
    await expect(buttons.first()).toBeFocused();
    await buttons.first().press("ArrowLeft");
    await expect(buttons.last()).toBeFocused();
    await buttons.last().press("ArrowRight");
    await buttons.first().press("End");
    await expect(buttons.last()).toHaveAttribute("aria-pressed", "true");
    expect(await stage.evaluate(el => el.getAnimations({ subtree: true }).length)).toBe(0);
    await expect(visible.getByRole("img")).toHaveJSProperty("complete", true);
    expect((await visible.boundingBox())!.y).toBeCloseTo(initial!.y, 0);
    await buttons.first().click();
    await buttons.last().click();
    await page.keyboard.press("Tab");
    await expect(visible.locator("a").first()).toBeFocused();
    await page.keyboard.press("Tab");
    const action = visible.locator(".pp-frame-action");
    await expect(action).toBeFocused();
    await capture(page, `${view.name}-selected`);
    const href = await action.getAttribute("href");
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(new URL(href!, url).href);
  });

  test(`${view.name}: family disclosure keeps the primary action and respects breakpoints`, async ({ page }) => {
    await page.goto(url);
    const nav = page.getByRole("navigation", { name: "Main navigation" });
    const secondary = nav.getByRole("link", { name: view.secondary });
    const menu = nav.getByRole("button", { name: "Menu" });
    await expect(nav.getByRole("link", { name: view.primary })).toBeVisible();
    await expect(nav.getByRole("link", { name: "by Meridian" })).toHaveCount(view.name === "project" ? 1 : 0);
    await expect(page.getByRole("navigation", { name: "Explore Meridian" })).toBeVisible();
    const axe = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
    expect(axe.violations).toEqual([]);
    for (const width of [320, 390, view.breakpoint - 1, view.breakpoint, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      await expect(nav.getByRole("link", { name: view.primary })).toBeVisible();
      if (width < view.breakpoint) {
        await expect(secondary).toBeHidden();
        await menu.press("Enter");
        await expect(secondary).toBeVisible();
        await page.keyboard.press("Tab");
        await expect(secondary).toBeFocused();
        await page.keyboard.press("Escape");
        await expect(menu).toBeFocused();
        await menu.click();
        await page.setViewportSize({ width: view.breakpoint, height: 900 });
        await expect(secondary).toBeVisible();
        await page.setViewportSize({ width, height: 900 });
        await expect(secondary).toBeHidden();
      } else {
        await expect(menu).toBeHidden();
        await expect(secondary).toBeVisible();
      }
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
    }
  });

  test(`${view.name}: no script still exposes every figure and destination`, async ({ browser }, info) => {
    const page = await browser.newPage({ javaScriptEnabled: false, viewport: info.project.use.viewport! });
    await page.goto(url);
    await expect(page.getByRole("figure")).toHaveCount(2);
    await expect(page.getByRole("figure").getByRole("link")).toHaveCount(4);
    await expect(page.getByRole("navigation", { name: "Main navigation" }).getByText(view.secondary)).toBeVisible();
    await expect(page.getByRole("button")).toHaveCount(0);
    const heading = await page.getByRole("heading", { level: 1 }).boundingBox();
    const first = await page.getByRole("figure").first().getByRole("img").boundingBox();
    expect(heading!.y).toBeLessThan(first!.y + first!.height);
    const primary = await page.getByRole("link", { name: view.primary }).boundingBox();
    const brand = await page.getByRole("navigation", { name: "Main navigation" }).getByRole("link").first().boundingBox();
    expect(primary!.y).toBeLessThan(brand!.y + brand!.height);
    await capture(page, `${view.name}-static`);
    await page.close();
  });
}

test("A missing image does not remove its caption or action", async ({ page }) => {
  await page.route("**/translate.svg", route => route.abort());
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("http://127.0.0.1:1127/");
  await page.getByRole("button", { name: "Translate" }).click();
  const figure = page.getByRole("figure");
  await expect(figure.getByText(/Image unavailable/)).toBeVisible();
  await expect(figure.getByText(/The angle stays fixed/)).toBeVisible();
  await expect(figure.getByRole("link", { name: "Open translation drawing" })).toBeVisible();
  const axe = await new AxeBuilder({ page }).withRules(["color-contrast"]).analyze();
  expect(axe.violations).toEqual([]);
  await capture(page, "missing");
});

test("Touch selection settles when the figures leave the viewport", async ({ browser }) => {
  const page = await browser.newPage({ hasTouch: true, viewport: { width: 390, height: 320 } });
  await page.goto("http://127.0.0.1:1127/");
  const stage = page.locator("[data-plinth-frames]");
  const translate = stage.getByRole("button", { name: "Translate" });
  await translate.scrollIntoViewIfNeeded();
  await expect(stage).toHaveAttribute("data-frame-motion", "intro");
  await translate.tap();
  await expect(translate).toHaveAttribute("aria-pressed", "true");
  await expect(stage.getByRole("figure")).toContainText("The angle stays fixed");
  await page.keyboard.press("Control+Home");
  await expect(stage).not.toBeInViewport();
  await expect(stage).not.toHaveAttribute("data-frame-motion", /.+/);
  await translate.scrollIntoViewIfNeeded();
  await expect(translate).toHaveAttribute("aria-pressed", "true");
  await expect(stage).not.toHaveAttribute("data-frame-motion", /.+/);
  await page.close();
});
