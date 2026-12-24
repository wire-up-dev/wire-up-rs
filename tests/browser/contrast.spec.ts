import { expect, test } from '@playwright/test';
import { addBlock, createPage, lowContrast, publishPage, uniqueTitle } from './support';

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme} mode`, () => {
        test.use({ colorScheme });

        test('the text of every component is easy to read', async ({ page }) => {
            await page.goto('/ui');
            await expect(page.getByRole('button', { name: 'Danger' }).first()).toBeVisible();

            const found = await lowContrast(page);
            expect(found.filter((text) => !text.startsWith('Published '))).toEqual([]);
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
    await addBlock(page, 'Contact Form');
    await page.goto(await publishPage(page));

    const field = page.locator('input.wire-field').first();
    const outline = () => field.evaluate((element) => getComputedStyle(element).outlineStyle);
    expect(await outline()).toBe('none');
    await field.focus();
    expect(await outline()).toBe('solid');
});
