import { expect, test } from '@playwright/test';
import { createPage, publishPage, uniqueTitle } from './support';

test('the Save button keeps the focus while it saves', async ({ page }) => {
    await page.goto('/admin/account');
    let saves = 0;
    await page.route('**/admin/account**', async (route) => {
        if (route.request().method() !== 'GET') {
            saves++;
            await new Promise((done) => setTimeout(done, 400));
        }
        await route.continue();
    });
    const save = page.getByRole('button', { name: 'Save', exact: true }).first();
    await save.focus();
    await page.keyboard.press('Enter');
    await expect(save).toBeDisabled();
    await expect(save).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(save).toBeEnabled();
    await expect(save).toBeFocused();
    expect(saves).toBe(1);
});

test('Back returns to the filtered list, and to the plain one after leaving it', async ({ page }) => {
    const title = uniqueTitle('Walnut lantern');
    const editor = await createPage(page, title);
    await page.goto(`/admin/pages?q=${encodeURIComponent(title)}`);
    await page.getByRole('link', { name: title }).first().click();
    await expect(page).toHaveURL(new RegExp(`${editor}$`));
    await page.getByRole('link', { name: 'Back', exact: true }).click();
    await expect(page).toHaveURL(/\/admin\/pages\?.*q=Walnut/);

    await page.goto('/admin');
    await page.goto(editor);
    await page.getByRole('link', { name: 'Back', exact: true }).click();
    await expect(page).toHaveURL(/\/admin\/pages$/);
});

test('a Help answer found in the search opens on the Help page', async ({ page }) => {
    await page.goto('/admin');
    await page.keyboard.press('ControlOrMeta+k');
    const dialog = page.getByRole('dialog', { name: 'Search' });
    await dialog.locator('input').fill('refund');
    await dialog.getByRole('option', { name: 'How do I refund an order?' }).click();
    await expect(page).toHaveURL(/\/admin\/help\?answer=/);
    await expect(page.getByRole('button', { name: 'How do I refund an order?' })).toHaveAttribute(
        'aria-expanded',
        'true',
    );
    await expect(page.getByRole('button', { name: 'How do I refund an order?' })).toBeInViewport();
});

test('one click on Publish saves once', async ({ page }) => {
    const editor = await createPage(page, uniqueTitle('Published once'));
    const saves: string[] = [];
    const path = editor.replace(/\/edit$/, '');
    page.on('request', (request) => {
        if (request.method() === 'PUT' && new URL(request.url()).pathname === path) {
            saves.push(request.url());
        }
    });
    await publishPage(page);
    await page.waitForTimeout(500);
    expect(saves).toHaveLength(1);
});
