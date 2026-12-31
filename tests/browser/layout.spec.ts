import { expect, test, type Locator, type Page } from '@playwright/test';
import { addFrench, createContentType, createPage, labelledField, removeFrench, uniqueTitle } from './support';

const tappableHeight = (target: Locator): Promise<number> =>
    target.evaluate((element) => {
        element.scrollIntoView({ block: 'center' });
        const box = element.getBoundingClientRect();
        const middle = box.y + box.height / 2;
        const hits = (y: number) => element.contains(document.elementFromPoint(box.x + box.width / 2, y));
        const reach = (step: number) => {
            let distance = 0;

            while (distance < 40 && hits(middle + step * (distance + 1))) {
                distance += 1;
            }

            return distance;
        };

        return hits(middle) ? reach(-1) + reach(1) + 1 : 0;
    });

const sidewaysScroll = (page: Page): Promise<number> =>
    page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);

test.describe('on a tablet', () => {
    test.use({ viewport: { width: 1024, height: 700 } });

    test('the row menu stays in view when the list is wider than the screen', async ({ page }) => {
        const title = uniqueTitle('Table');
        const fields = ['Holzherkunftslandbezeichnung', 'Lagerstandortbeschreibungen'].map((label) => ({
            key: label.toLowerCase(),
            type: 'text',
            label,
            placement: 'main',
            column: true,
        }));
        const list = `/admin/records/${await createContentType(page, 'Tables', fields)}`;
        await page.goto(list);
        await page.getByRole('button', { name: 'Add', exact: true }).click();
        const add = page.getByRole('dialog', { name: /^Add a new/ });
        await add.getByLabel('Title').fill(title);
        await add.getByRole('button', { name: 'Create' }).click();
        await expect(page).toHaveURL(/\/edit$/);
        await page.goto(list);

        const scroller = page.locator('main table').locator('..');
        const hidden = () => scroller.evaluate((element) => element.scrollWidth - element.clientWidth);
        await expect(page.getByRole('columnheader', { name: 'Last updated' })).toBeVisible();
        expect(await hidden()).toBe(0);

        await page.setViewportSize({ width: 1280, height: 700 });
        await expect.poll(hidden).toBeGreaterThan(0);

        const menu = page.getByRole('button', { name: `Actions for ${title}` });
        await expect(menu).toBeInViewport({ ratio: 0.95 });
        await menu.click();
        await expect(page.getByRole('menuitem', { name: 'Edit' })).toBeVisible();
        expect(await scroller.evaluate((element) => element.scrollLeft)).toBe(0);
    });
});

test('the Cancel booking button holds its text at every width', async ({ page }) => {
    await page.goto('/admin/bookings');
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Add booking' });
    await labelledField(dialog, 'Day').getByRole('button').first().click();
    await page.getByRole('button', { name: 'Next month' }).click();
    await page.getByRole('button', { name: / 15, \d{4}$/ }).click();
    await labelledField(dialog, 'Time').getByRole('button').click();
    await page.getByRole('option', { name: '9:00 AM', exact: true }).click();
    await dialog.getByRole('button', { name: 'Block time' }).click();
    await expect(dialog).toBeHidden();
    await page
        .getByRole('link', { name: / 15, \d{4}, 9:00 AM$/ })
        .first()
        .click();

    const cancel = page.getByRole('button', { name: 'Cancel booking' });
    await expect(cancel).toBeVisible();

    for (const width of [320, 768, 1024, 1280]) {
        await page.setViewportSize({ width, height: 800 });
        expect(await cancel.evaluate((button) => button.scrollWidth <= button.clientWidth), `${width}`).toBe(true);
    }
});

test.describe('on a very small phone', () => {
    test.use({ viewport: { width: 320, height: 640 }, isMobile: true, hasTouch: true });

    test('the dashboard fits the screen', async ({ page }) => {
        await createPage(page, uniqueTitle('A page with a title much longer than a very small phone is wide'));
        await page.goto('/admin');
        await expect(page.locator('[data-recent-activity] a').first()).toBeVisible();
        await expect(page.locator('[data-content-stat]').first()).toBeVisible();
        expect(await sidewaysScroll(page)).toBeLessThanOrEqual(0);
    });

    test('a long title in the header stays clear of the search button', async ({ page }) => {
        const title = uniqueTitle('A page with a title much longer than a very small phone is wide');
        await createPage(page, title);

        const header = page.getByRole('banner');
        const box = async (target: Locator) => (await target.boundingBox())!;
        const menu = await box(header.getByRole('button', { name: 'Open navigation', exact: true }));
        const heading = await box(header.getByRole('heading', { name: title, exact: true }));
        const search = await box(header.getByRole('button', { name: 'Search', exact: true }));

        expect(menu.width).toBe(40);
        expect(search.width).toBe(40);
        expect(menu.x + menu.width).toBeLessThanOrEqual(heading.x);
        expect(heading.x + heading.width).toBeLessThanOrEqual(search.x);
    });

    test('small controls have room for a finger', async ({ page }) => {
        const title = uniqueTitle('Tap');
        await createPage(page, title);
        await page.goto('/admin/pages');

        for (const target of [
            page.getByRole('button', { name: `Actions for ${title}` }),
            page.getByRole('checkbox', { name: `Select ${title}` }),
            page.getByRole('link', { name: title }),
            page.getByRole('button', { name: 'Title', exact: true }),
            page.getByRole('button', { name: 'Filter' }),
        ]) {
            await expect(target).toBeVisible();
            expect(await tappableHeight(target), String(target)).toBeGreaterThanOrEqual(39);
        }
    });
});

test.describe('dialogs and small buttons on a phone', () => {
    test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });

    test('dialogs keep a margin on both sides', async ({ page }) => {
        const margins = async () => {
            const box = (await page.getByRole('dialog').boundingBox())!;

            return [Math.round(box.x), Math.round(390 - box.x - box.width)];
        };

        await page.goto('/admin/settings/webhooks');
        await page.getByRole('button', { name: 'Add webhook' }).first().click();
        await expect.poll(margins).toEqual([16, 16]);
        await page.keyboard.press('Escape');
        await expect(page.getByRole('dialog')).toBeHidden();
        await page.keyboard.press('?');
        await expect(page.getByRole('heading', { name: 'Keyboard shortcuts' })).toBeVisible();
        await expect.poll(margins).toEqual([16, 16]);
    });

    test('the language button is easy to tap', async ({ page }) => {
        await addFrench(page);
        try {
            await page.goto('/admin/settings/identity');
            const button = page.getByRole('button', { name: /^EN, / }).first();
            expect(await tappableHeight(button)).toBeGreaterThanOrEqual(36);
        } finally {
            await removeFrench(page);
        }
    });
});
