import { expect, test } from '@playwright/test';
import { addBlock, blockCards, collectErrors, createPage, saveSettings, uniqueTitle } from './support';

test('double-clicking a page row selects it and a second double-click clears it', async ({ page }) => {
    const errors = collectErrors(page);
    const title = uniqueTitle('Double click');
    await createPage(page, title);
    await page.goto('/admin/pages');

    const checkbox = page.getByRole('checkbox', { name: `Select ${title}` });
    const row = page.getByRole('row').filter({ has: checkbox });
    await expect(checkbox).not.toBeChecked();

    await row.getByRole('cell', { name: 'Draft', exact: true }).dblclick();
    await expect(checkbox).toBeChecked();
    await row.getByRole('cell', { name: 'Draft', exact: true }).dblclick();
    await expect(checkbox).not.toBeChecked();

    expect(errors).toEqual([]);
});

test('the open-in-a-new-tab arrow waits for a web address, including one already saved', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/admin/settings/social');

    const field = page.getByLabel('Facebook URL', { exact: true });
    const arrow = page
        .locator('[data-field]')
        .filter({ has: field })
        .getByRole('button', { name: 'Open in a new tab' });

    await field.fill('');
    await expect(arrow).toBeDisabled();
    await field.fill('facebook.com/acme');
    await expect(arrow).toBeDisabled();
    await field.fill('https://facebook.com/acme');
    await expect(arrow).toBeEnabled();

    await saveSettings(page, '/admin/settings/social');
    await page.reload();
    await expect(page.getByLabel('Facebook URL', { exact: true })).toHaveValue('https://facebook.com/acme');
    await expect(arrow).toBeEnabled();

    await page.getByLabel('Facebook URL', { exact: true }).fill('');
    await saveSettings(page, '/admin/settings/social');
    expect(errors).toEqual([]);
});

test('a rich text block offers alignment only when it is narrow', async ({ page }) => {
    const errors = collectErrors(page);
    await createPage(page, uniqueTitle('Narrow text'));
    await addBlock(page, 'Rich Text');
    const block = blockCards(page).first();

    await expect(block.getByRole('radio', { name: 'Center' })).toHaveCount(0);
    await block.getByRole('radio', { name: 'Narrow' }).click();
    await expect(block.getByRole('radio', { name: 'Center' })).toBeVisible();
    await block.getByRole('radio', { name: 'Normal' }).click();
    await expect(block.getByRole('radio', { name: 'Center' })).toHaveCount(0);

    expect(errors).toEqual([]);
});
