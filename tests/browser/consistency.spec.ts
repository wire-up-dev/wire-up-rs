import { expect, test } from '@playwright/test';

test('a wrong admin address offers the way back to the dashboard', async ({ page }) => {
    await page.goto('/admin/nowhere');
    await expect(page.getByText('Page not found', { exact: true }).first()).toBeVisible();
    await page.keyboard.press('ControlOrMeta+k');
    await expect(page.getByRole('dialog', { name: 'Search' })).toBeVisible();
    await page.keyboard.press('Escape');
    await page.getByRole('link', { name: 'Go to the dashboard' }).click();
    await expect(page).toHaveURL(/\/admin$/);
});

test('a social link gets https:// by itself and a wrong one an inline error', async ({ page }) => {
    await page.goto('/admin/settings/social');
    const facebook = page.getByLabel('Facebook URL');
    await facebook.fill('my page');
    await facebook.press('Enter');
    await expect(page.getByText('Enter a valid Facebook URL.')).toBeVisible();
    await facebook.fill('facebook.com/lindenandoak');
    await facebook.press('Enter');
    await expect(facebook).toHaveValue('https://facebook.com/lindenandoak');
    await expect(page.getByText('Social links have been updated.')).toBeVisible();
    await page.reload();
    await expect(facebook).toHaveValue('https://facebook.com/lindenandoak');
});
