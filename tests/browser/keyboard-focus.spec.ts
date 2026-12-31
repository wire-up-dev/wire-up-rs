import { expect, test, type Page } from '@playwright/test';
import { addBlock, createPage, uniqueTitle } from './support';

const guards = (page: Page) =>
    page.locator('[data-reka-focus-guard]').evaluateAll((all) => all.filter((guard) => guard.checkVisibility()).length);
const focused = (page: Page) => page.evaluate(() => document.activeElement!.textContent!.trim());

test('Tab starts at Skip to content on a page with searchable lists', async ({ page }) => {
    await page.goto('/admin/settings/general');
    const list = page.getByRole('button', { name: /^Currency/ });
    const open = page.locator('[role="listbox"][data-state="open"]');
    await expect(list).toBeVisible();

    expect(await guards(page)).toBe(0);
    await page.keyboard.press('Tab');
    expect(await focused(page)).toBe('Skip to content');

    await list.click();
    await expect(open).toBeVisible();
    expect(await guards(page)).toBe(2);
    await page.keyboard.press('Escape');
    await expect(open).toHaveCount(0);
    await expect(list).toBeFocused();
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme} mode`, () => {
        test.use({ colorScheme });

        test('the focus outline stands out everywhere in the page editor', async ({ page }) => {
            await createPage(page, uniqueTitle('Outline'));
            await addBlock(page, 'Contact form');
            await page.getByRole('heading', { level: 3 }).getByRole('button').first().focus();

            const contrasts = await page.evaluate(() => {
                const context = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
                const luminance = (colors: string[]): number => {
                    for (const color of ['#fff', ...colors]) {
                        context.fillStyle = color;
                        context.fillRect(0, 0, 1, 1);
                    }
                    const [red, green, blue] = [...context.getImageData(0, 0, 1, 1).data].map((channel) => {
                        const value = channel / 255;

                        return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
                    });

                    return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
                };
                const backgrounds = (element: Element | null): string[] =>
                    element ? [...backgrounds(element.parentElement), getComputedStyle(element).backgroundColor] : [];

                const ring = luminance([getComputedStyle(document.documentElement).getPropertyValue('--color-focus')]);

                return [...document.querySelectorAll('main :is(a, button, input, select, textarea)')]
                    .filter((element) => element.checkVisibility())
                    .map((element) => {
                        const behind = luminance(backgrounds(element.parentElement));

                        return (Math.max(ring, behind) + 0.05) / (Math.min(ring, behind) + 0.05);
                    });
            });

            expect(contrasts.length).toBeGreaterThan(20);
            expect(Math.min(...contrasts)).toBeGreaterThanOrEqual(3);
        });
    });
}

test('the options of an open list are there for a screen reader', async ({ page }) => {
    await page.goto('/admin/settings/general');

    await page.getByRole('button', { name: /^Currency/ }).click();
    await page.getByRole('listbox', { name: 'Currency' }).getByRole('option', { name: /^EUR/ }).click();
    await expect(page.getByRole('button', { name: /^Currency EUR/ })).toBeVisible();

    await page.getByRole('combobox', { name: 'Languages' }).click();
    await expect(
        page
            .getByRole('listbox', { name: 'Languages' })
            .getByRole('option', { name: /French/ })
            .first(),
    ).toBeVisible();
    await expect(page.getByRole('listbox')).toHaveCount(1);
});

test('the focus outline of a section tab is not cut off', async ({ page }) => {
    await page.goto('/admin/settings/webhooks');
    const tabs = page.getByRole('navigation', { name: 'Section' });
    await tabs.getByRole('link').first().focus();
    const row = (await tabs.boundingBox())!;
    const tab = (await tabs.getByRole('link').first().boundingBox())!;

    expect(tab.y - row.y).toBeGreaterThanOrEqual(4);
    expect(tab.x - row.x).toBeGreaterThanOrEqual(4);
    expect(row.y + row.height - tab.y - tab.height).toBeGreaterThanOrEqual(4);
});

test('an empty webhook list has one Add webhook button', async ({ page }) => {
    await page.goto('/admin/settings/webhooks');
    await expect(page.getByText('No webhooks yet')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Add webhook' })).toHaveCount(1);
});

test('the focus moves to the nearest control when a button removes itself', async ({ page }) => {
    await page.goto('/admin/settings/bookings');
    const add = page.getByRole('button', { name: 'Add hours on Sunday' });
    await add.click();
    const remove = page.getByRole('button', { name: /^Remove hours on Sunday/ });
    await expect(remove).toHaveCount(1);
    await remove.focus();
    await page.keyboard.press('Enter');

    await expect(remove).toHaveCount(0);
    await expect(add).toBeFocused();
});

test('following a link inside the page moves the focus to the new page', async ({ page }) => {
    const title = uniqueTitle('Opened');
    await createPage(page, title);
    await page.goto('/admin/pages');
    await page.getByRole('link', { name: title }).focus();
    await page.keyboard.press('Enter');

    await expect(page).toHaveURL(/\/edit$/);
    await expect(page.getByRole('main')).toBeFocused();
});

test('a click on an empty part of the page leaves the focus alone', async ({ page }) => {
    await page.goto('/admin/settings/bookings');
    await page.getByRole('button', { name: 'Add hours on Sunday' }).focus();
    await page.evaluate(() => (document.activeElement as HTMLElement).blur());
    await page.evaluate(() => document.querySelector('main')!.append(document.createElement('i')));
    await page.waitForTimeout(300);

    expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true);
});

test('a date range opens on a day the arrow keys can move from', async ({ page }) => {
    await page.goto('/admin/settings/bookings');
    await page.getByRole('button', { name: 'Add closed days' }).click();
    await page.getByRole('button', { name: /^Closed days/ }).click();

    const day = page.locator('[data-reka-calendar-cell-trigger]:focus');
    await expect(day).toHaveCount(1);
    await expect(day).not.toHaveAttribute('data-outside-view');
    const before = await day.getAttribute('data-value');
    await page.keyboard.press('ArrowRight');
    await expect(day).not.toHaveAttribute('data-value', before!);
});
