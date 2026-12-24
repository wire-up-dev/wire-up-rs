import { expect, test } from '@playwright/test';
import { createPage, uniqueTitle } from './support';

test.describe('on a touch screen', () => {
    test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });

    test('tapping anywhere in a row opens it, except while rows are selected', async ({ page }) => {
        const title = uniqueTitle('Tappable');
        await createPage(page, title);
        await page.goto('/admin/pages');
        const row = page.getByRole('row').filter({ hasText: title });
        const tapRow = async () => {
            const box = await row.boundingBox();
            await row.tap({ position: { x: box!.width / 2, y: box!.height - 4 } });
        };

        await row.getByRole('checkbox').tap();
        await expect(page.getByRole('button', { name: '1 selected' })).toBeVisible();
        await tapRow();
        await page.waitForTimeout(300);
        await expect(page).toHaveURL(/\/admin\/pages$/);
        await row.getByRole('checkbox').tap();

        await row.getByRole('button', { name: `Actions for ${title}` }).tap();
        await expect(page.getByRole('menuitem', { name: 'Edit' })).toBeVisible();
        await page.keyboard.press('Escape');
        await expect(page).toHaveURL(/\/admin\/pages$/);

        await tapRow();
        await expect(page).toHaveURL(/\/admin\/pages\/\d+\/edit$/);
    });
});

test('clicking a row with a mouse leaves the list open', async ({ page }) => {
    const title = uniqueTitle('Clickable');
    await createPage(page, title);
    await page.goto('/admin/pages');
    const row = page.getByRole('row').filter({ hasText: title });
    await row.getByRole('cell', { name: 'Draft', exact: true }).click();
    await page.waitForTimeout(300);
    await expect(page).toHaveURL(/\/admin\/pages$/);
});
