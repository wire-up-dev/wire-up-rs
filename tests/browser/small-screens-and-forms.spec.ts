import { expect, test } from '@playwright/test';
import { collectErrors, createPage, uniqueTitle } from './support';

test.use({ viewport: { width: 390, height: 780 } });

test('pages are sorted from a menu on a phone', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/admin/pages');

    await page.getByRole('button', { name: 'Sort', exact: true }).click();
    await expect(page.getByRole('menuitemradio', { name: 'Last updated' })).toBeChecked();
    await page.getByRole('menuitemradio', { name: 'Title' }).click();
    await expect(page).toHaveURL(/sort=title/);
    await expect(page).toHaveURL(/direction=asc/);

    await page.getByRole('button', { name: 'Sort', exact: true }).click();
    await page.getByRole('menuitemradio', { name: 'Descending' }).click();
    await expect(page).toHaveURL(/direction=desc/);
    await expect(page).toHaveURL(/sort=title/);

    await page.setViewportSize({ width: 1200, height: 800 });
    await expect(page.getByRole('button', { name: 'Sort', exact: true })).toBeHidden();
    expect(errors).toEqual([]);
});

test('an empty password shows the message of the form, not of the browser', async ({ page }) => {
    await page.goto('/admin/account/password');
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page.getByText('Enter a new password.')).toBeVisible();
});

test('a dialog without a description does not point at one', async ({ page }) => {
    await page.goto('/admin/pages');
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    const target = await dialog.getAttribute('aria-describedby');
    expect(target === null || (await page.locator(`[id="${target}"]`).count()) === 1).toBe(true);
});

test('a wrong email in General shows the message of the form, not of the browser', async ({ page }) => {
    await page.goto('/admin/settings/general');
    await page.getByLabel('Communication email').fill('nobody');
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page.locator('main').getByText('Enter a valid communication email address.')).toBeVisible();
});

test('a phone has a back arrow to the list beside the title', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 700 });
    await createPage(page, uniqueTitle('A page with quite a long title'));
    const back = page.getByRole('banner').getByRole('link', { name: 'Back to Pages' });
    await expect(back).toBeInViewport({ ratio: 1 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    await back.click();
    await expect(page).toHaveURL(/\/admin\/pages$/);
});
