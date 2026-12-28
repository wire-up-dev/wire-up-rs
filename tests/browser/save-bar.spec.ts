import { expect, test, type Page } from '@playwright/test';
import { createPage, uniqueTitle } from './support';

async function coveredFields(page: Page, bar: string): Promise<string[]> {
    await expect(page.locator(bar)).toBeVisible();
    await page.locator('main').evaluate((main) => {
        main.tabIndex = -1;
        main.focus();
        window.scrollTo({ top: 0, behavior: 'instant' });
    });

    const covered: string[] = [];
    for (let step = 0; step < 150; step += 1) {
        await page.keyboard.press('Tab');
        const field = await page.evaluate((selector) => {
            const active = document.activeElement as HTMLElement;
            const edge = document.querySelector(selector)!;
            if (active === document.body || edge.contains(active) || !active.closest('main')) {
                return { name: '', done: true, covered: false };
            }
            const shown = active.matches('input[type="radio"]') ? active.nextElementSibling! : active;
            const box = shown.getBoundingClientRect();
            const top = edge.getBoundingClientRect().top;

            return {
                name: `${active.tagName} ${active.getAttribute('aria-label') ?? active.textContent?.trim().slice(0, 30)} ${active.id}`,
                done: false,
                covered: box.height < 300 && box.bottom > top + 1,
            };
        }, bar);

        if (field.done) {
            expect(step).toBeGreaterThan(3);
            break;
        }
        if (field.covered) {
            covered.push(field.name);
        }
    }

    return covered;
}

for (const name of ['general', 'identity', 'bookings', 'cookie-consent', 'design']) {
    test(`the Save bar never covers the focused field on ${name}`, async ({ page }) => {
        await page.setViewportSize({ width: 1280, height: 600 });
        await page.route('https://fonts.googleapis.com/**', (route) => route.abort());
        await page.goto(`/admin/settings/${name}`);
        if (name === 'design') {
            await page.locator('main').getByRole('button', { name: 'Header', exact: true }).click();
        }

        expect(await coveredFields(page, '[data-save-bar]')).toEqual([]);
    });
}

test.describe('on a phone', () => {
    test.use({ viewport: { width: 390, height: 600 } });

    test('the editor buttons never cover the focused field', async ({ page }) => {
        await createPage(page, uniqueTitle('Covered'));

        expect(await coveredFields(page, '[data-editor-actions]')).toEqual([]);
    });
});
