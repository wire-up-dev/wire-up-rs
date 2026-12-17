import { expect, test } from '@playwright/test';
import { collectErrors } from './support';

test('the settings group stays as the user left it across admin pages', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/admin');
    await page.evaluate(() => localStorage.removeItem('wireup.sidebar.settings'));
    await page.reload();

    const settings = page.getByRole('button', { name: 'Settings', exact: true });
    await expect(settings).toHaveAttribute('aria-expanded', 'false');

    await settings.click();
    await expect(settings).toHaveAttribute('aria-expanded', 'true');
    await page.getByRole('link', { name: 'Pages', exact: true }).click();
    await expect(page).toHaveURL(/\/admin\/pages$/);
    await expect(settings).toHaveAttribute('aria-expanded', 'true');
    await page.reload();
    await expect(settings).toHaveAttribute('aria-expanded', 'true');

    await settings.click();
    await expect(settings).toHaveAttribute('aria-expanded', 'false');
    await page.goto('/admin/settings/menus');
    await expect(settings).toHaveAttribute('aria-expanded', 'false');
    await page.getByRole('link', { name: 'Dashboard', exact: true }).click();
    await expect(page).toHaveURL(/\/admin$/);
    await expect(settings).toHaveAttribute('aria-expanded', 'false');

    expect(errors).toEqual([]);
});
