import { expect, test } from '@playwright/test';
import { addBlock, blockCards, createPage, lowContrast, publishPage, translatedField, uniqueTitle } from './support';

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme} mode`, () => {
        test.use({ colorScheme });

        test('the text of every component is easy to read', async ({ page }) => {
            await page.goto('/ui');
            await expect(page.getByRole('button', { name: 'Danger' }).first()).toBeVisible();

            const found = async () => (await lowContrast(page)).filter((text) => !text.startsWith('Published '));
            expect(await found()).toEqual([]);

            const on = page.locator('[role="switch"][data-state="checked"]');
            await expect(on.first()).toBeVisible();
            while (await on.count()) {
                await on.first().click();
            }
            await page.evaluate(async () => {
                const fades = document.getAnimations().filter((animation) => animation instanceof CSSTransition);
                await Promise.all(fades.map((fade) => fade.finished));
            });
            expect(await found()).toEqual([]);
        });

        test('Delete in a menu is easy to read', async ({ page }) => {
            const title = uniqueTitle('Contrast');
            await createPage(page, title);
            await page.goto('/admin/pages');
            await page.getByRole('button', { name: `Actions for ${title}` }).click();
            await expect(page.getByRole('menuitem', { name: 'Delete' })).toBeVisible();
            expect(await lowContrast(page)).toEqual([]);

            await page.getByRole('menuitem', { name: 'Delete' }).hover();
            expect(await lowContrast(page)).toEqual([]);
        });

        test.describe('signed out', () => {
            test.use({ storageState: { cookies: [], origins: [] } });

            test('the sign-in page and its error are easy to read', async ({ page }) => {
                await page.goto('/login');
                expect(await lowContrast(page)).toEqual([]);

                await page.getByLabel('Email address').fill(`${uniqueTitle('nobody').replace(' ', '')}@example.test`);
                await page.getByLabel('Password', { exact: true }).fill('not-the-password');
                await page.getByRole('button', { name: 'Log in' }).click();
                await expect(page.getByRole('alert').filter({ visible: true }).first()).toBeVisible();
                expect(await lowContrast(page)).toEqual([]);
            });
        });
    });
}

test('a field on the site shows that it is focused', async ({ page }) => {
    await createPage(page, uniqueTitle('Contact'));
    await addBlock(page, 'Contact form');
    await page.goto(await publishPage(page));

    const field = page.locator('input.wire-field').first();
    const outline = () => field.evaluate((element) => getComputedStyle(element).outlineStyle);
    expect(await outline()).toBe('none');
    await field.focus();
    expect(await outline()).toBe('solid');
});

test('the search button and the plan label use the button colors when the accent color differs', async ({ page }) => {
    await createPage(page, uniqueTitle('Button colors'));
    await addBlock(page, 'Search');
    await addBlock(page, 'Pricing');
    const pricing = blockCards(page).last();
    await pricing.getByRole('button', { name: 'Add plan' }).click();
    await translatedField(pricing, 'Plan name').getByRole('textbox').fill('Studio');
    await pricing.getByRole('switch', { name: 'Highlight this plan' }).click();
    await translatedField(pricing, 'Highlight label').getByRole('textbox').fill('Most popular');
    await page.goto(await publishPage(page));
    await page.addStyleTag({
        content: `:root:root {
            --wire-accent: rgb(255, 255, 0);
            --color-accent: rgb(255, 255, 0);
            --wire-primary-bg: rgb(0, 0, 120);
            --wire-primary-text: rgb(255, 255, 255);
        }`,
    });

    for (const element of [
        page.locator('main').getByRole('button', { name: 'Search', exact: true }),
        page.getByText('Most popular', { exact: true }),
    ]) {
        await expect(element).toHaveCSS('background-color', 'rgb(0, 0, 120)');
        await expect(element).toHaveCSS('color', 'rgb(255, 255, 255)');
    }
});
