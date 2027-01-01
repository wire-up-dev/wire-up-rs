import { expect, test } from '@playwright/test';
import { collectErrors } from './support';

test.use({ storageState: { cookies: [], origins: [] } });

test('the eye button shows and hides the typed password', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/login');

    const password = page.getByLabel('Password', { exact: true });
    const show = page.getByRole('button', { name: 'Show password' });
    await password.fill('typed-pass-1234');
    await expect(password).toHaveAttribute('type', 'password');

    await show.click();
    await expect(password).toHaveAttribute('type', 'text');
    await expect(show).toHaveAttribute('aria-pressed', 'true');

    await show.click();
    await expect(password).toHaveAttribute('type', 'password');
    await expect(password).toHaveValue('typed-pass-1234');
    expect(errors).toEqual([]);
});
