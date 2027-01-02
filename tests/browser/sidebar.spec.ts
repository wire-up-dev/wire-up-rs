import { expect, test } from '@playwright/test';
import { collectErrors, saveSettings, translatedField } from './support';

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

test.describe('on a phone', () => {
    test.use({ viewport: { width: 375, height: 700 } });

    test('the media library replaces the menu it was opened from', async ({ page }) => {
        await page.goto('/admin/pages');
        const menu = page.getByRole('button', { name: 'Open navigation' });
        const navigation = page.getByRole('dialog', { name: 'Navigation' });
        const library = page.getByRole('dialog', { name: 'Media library' });

        await menu.click();
        await navigation.getByRole('button', { name: 'Media', exact: true }).click();
        await expect(library).toBeVisible();
        await expect(navigation).toHaveCount(0);

        await library.getByRole('button', { name: 'Close' }).click();
        await expect(library).toHaveCount(0);
        await expect(navigation).toHaveCount(0);
        await expect(menu).toBeFocused();
    });

    test('the current settings tab is in view', async ({ page }) => {
        for (const path of ['errors', 'general']) {
            await page.goto(`/admin/settings/${path}`);
            await expect(page.locator('nav[aria-label="Section"] [aria-current]')).toBeInViewport({ ratio: 1 });
        }

        expect(await page.evaluate(() => window.scrollY)).toBe(0);
    });
});

test('the sidebar shows the site name and shortens a long one', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/admin/settings/identity');
    const title = translatedField(page, 'Title').getByRole('textbox');
    const before = await title.inputValue();
    const rename = async (name: string) => {
        await title.fill(name);
        await saveSettings(page, '/admin/settings/identity');
    };

    try {
        const long = 'The Harbour Lane Pottery and Ceramics Studio';
        await rename(long);
        const brand = page.getByTitle(long, { exact: true });
        await expect(brand).toBeVisible();
        const name = brand.getByText(long);
        expect(await name.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true);

        const toggle = (await page.getByRole('button', { name: 'Toggle sidebar' }).boundingBox())!;
        const shown = (await brand.boundingBox())!;
        expect(shown.x + shown.width).toBeLessThanOrEqual(toggle.x);

        await rename('Harbour Lane');
        await expect(page.getByTitle('Harbour Lane', { exact: true })).toBeVisible();
        expect(errors).toEqual([]);
    } finally {
        await rename(before || 'Wire Up');
    }
});
