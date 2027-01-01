import { expect, test as setup } from '@playwright/test';

setup('sign in as the owner', async ({ page }) => {
    await page.goto('/login');
    await page.getByLabel('Email address').fill('owner@browser.test');
    await page.getByLabel('Password', { exact: true }).fill('browser-pass-1234');
    await page.getByRole('button', { name: 'Log in' }).click();

    await expect(page).toHaveURL(/\/admin/);
    await page.context().storageState({ path: '../../storage/framework/testing/browser-state.json' });
});
