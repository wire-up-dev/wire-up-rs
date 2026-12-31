import { expect, test } from '@playwright/test';

test('the dashboard opens without script errors', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));

    await page.goto('/admin');

    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    expect(errors).toEqual([]);
});

for (const width of [390, 768, 1280]) {
    test(`the number tiles keep their size when they load at ${width} pixels`, async ({ page }) => {
        await page.setViewportSize({ width, height: 900 });
        let release = () => {};
        const held = new Promise<void>((resolve) => (release = resolve));
        await page.route('**/admin', async (route) => {
            if (route.request().headers()['x-inertia-partial-data']) {
                await held;
            }
            await route.continue();
        });
        await page.goto('/admin');

        const tiles = page.locator('[data-stats]');
        const height = () => tiles.evaluate((element) => element.getBoundingClientRect().height);
        await expect(tiles).toBeVisible();
        await expect(tiles.getByRole('link')).toHaveCount(0);
        const before = await height();

        release();
        await expect(tiles.getByRole('link').first()).toBeVisible();
        expect(await height()).toBe(before);
    });
}

test('a phone shows the number tiles two by two', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 700 });
    await page.goto('/admin');
    const tiles = page.locator('[data-stats] > *');
    await expect(page.locator('[data-stats]').getByRole('link').first()).toBeVisible();

    const boxes = await tiles.evaluateAll((elements) =>
        elements.map((element) => ({
            left: element.getBoundingClientRect().left,
            top: element.getBoundingClientRect().top,
        })),
    );
    expect(boxes[1]!.top).toBe(boxes[0]!.top);
    expect(boxes[1]!.left).toBeGreaterThan(boxes[0]!.left);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
});

test('Help keeps its size when the menu is taller than the window', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 600 });
    await page.goto('/admin/settings/general');

    const help = page.locator('#admin-navigation').getByRole('link', { name: 'Help', exact: true });
    expect((await help.boundingBox())!.height).toBe(32);
    await expect(help).toBeInViewport({ ratio: 1 });
});
