import { expect, test } from '@playwright/test';
import { collectErrors, createContentType, uniqueTitle } from './support';

test('a deleted record can be restored from its list', async ({ page }) => {
    const errors = collectErrors(page);
    const title = uniqueTitle('Restorable');

    const list = `/admin/records/${await createContentType(page, 'Chairs')}`;
    await page.goto(list);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const add = page.getByRole('dialog', { name: /^Add a new/ });
    await add.getByLabel('Title').fill(title);
    await add.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/admin\/records\/\w+\/\d+\/edit/);
    const editor = page.url();

    await page.goto(list);
    const row = page.getByRole('row').filter({ hasText: title });
    await row.getByRole('button').last().click();
    await page.getByRole('menuitem', { name: 'Delete' }).click();
    const confirm = page.getByRole('dialog', { name: 'Confirm delete' });
    await expect(confirm.getByText('You can restore it for 30 days.')).toBeVisible();
    await confirm.getByRole('button', { name: 'Yes, Delete it!' }).click();
    await expect(row).toHaveCount(0);

    await page.getByRole('button', { name: 'Filter' }).click();
    await page.getByRole('menuitemradio', { name: 'Deleted' }).click();
    await expect(row).toContainText('30');
    await row.getByRole('button', { name: 'Restore' }).click();
    await expect(page.getByText('Item restored.')).toBeVisible();
    await expect(row).toHaveCount(0);

    await page.goto(editor);
    await expect(page.getByRole('heading', { name: 'Content', exact: true })).toBeVisible();
    expect(errors).toEqual([]);
});
