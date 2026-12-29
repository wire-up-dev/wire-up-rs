import { expect, test } from '@playwright/test';
import { collectErrors } from './support';

test('single-key shortcuts can be turned off while the Ctrl ones keep working', async ({ page }) => {
    const errors = collectErrors(page);
    const search = page.getByRole('dialog', { name: 'Search' });
    const list = page.getByRole('dialog', { name: 'Keyboard shortcuts' });
    const toggle = page.getByRole('switch', { name: 'Single-key shortcuts' });
    const saved = () =>
        page.waitForResponse(
            (response) => response.url().includes('/admin/account') && response.request().method() === 'GET',
        );

    await page.goto('/admin/account/appearance');
    await expect(toggle).toBeChecked();
    await page.locator('#main').focus();
    await page.keyboard.press('?');
    await expect(list.getByText('Go to Pages')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(list).toHaveCount(0);

    await Promise.all([saved(), toggle.click()]);
    await page.reload();
    await expect(toggle).not.toBeChecked();
    await page.locator('#main').focus();
    await page.keyboard.press('g');
    await page.keyboard.press('p');
    await page.keyboard.press('/');
    await page.keyboard.press('?');
    await page.waitForTimeout(300);
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(page).toHaveURL(/\/admin\/account\/appearance$/);

    await page.keyboard.press('Control+k');
    await expect(search).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(search).toHaveCount(0);

    await Promise.all([saved(), toggle.click()]);
    await expect(toggle).toBeChecked();
    await page.locator('#main').focus();
    await page.keyboard.press('/');
    await expect(search).toBeVisible();

    expect(errors).toEqual([]);
});
