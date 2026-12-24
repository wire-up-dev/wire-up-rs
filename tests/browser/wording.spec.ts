import { expect, test } from '@playwright/test';

test('a Help answer links to the settings page it names', async ({ page }) => {
    await page.goto('/admin/help');
    await page.getByLabel('Search for answers').fill('settings design menus');
    await page.getByRole('button', { name: 'How do I edit the site navigation menus?' }).click();
    await page.getByRole('link', { name: 'Settings → Design → Menus' }).click();
    await expect(page).toHaveURL(/\/admin\/settings\/menus$/);
});

test('English texts can be reworded without counting as untranslated', async ({ page }) => {
    await page.goto('/admin/settings/translations');
    await expect(page.getByPlaceholder('Write your own wording here').first()).toBeVisible();
    await expect(page.getByText('left to translate')).toHaveCount(0);
});

test('the admin search leads from Stripe to Integrations', async ({ page }) => {
    await page.goto('/admin');
    await page.keyboard.press('ControlOrMeta+k');
    const dialog = page.getByRole('dialog', { name: 'Search' });
    await dialog.locator('input').fill('stripe');
    await expect(dialog.getByRole('option', { name: /Integrations/ })).toBeVisible();
});
