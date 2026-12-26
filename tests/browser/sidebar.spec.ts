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

test('the sidebar names its groups for screen readers and keeps the gaps when collapsed', async ({ page }) => {
    await page.goto('/admin');
    const content = page.getByRole('group', { name: 'Content', exact: true });
    const manage = page.getByRole('group', { name: 'Manage', exact: true });
    const last = content.getByRole('button', { name: 'Media', exact: true });
    const first = manage.getByRole('link', { name: 'Users', exact: true });

    await expect(content.getByRole('link').first()).toHaveText('Pages');
    await expect(manage.getByRole('button', { name: 'Settings', exact: true })).toBeVisible();
    await expect(page.getByText('Manage', { exact: true })).toHaveCount(0);

    const gap = async () => (await first.boundingBox())!.y - (await last.boundingBox())!.y;
    const open = await gap();
    expect(open).toBeGreaterThan(44);

    await page.getByRole('button', { name: 'Toggle sidebar' }).click();
    await expect.poll(gap).toBe(open);
    await page.getByRole('button', { name: 'Toggle sidebar' }).click();
});
