import { expect, test } from '@playwright/test';
import { createPage, savePage, uniqueTitle } from './support';

test('deleting a category says how many items use it', async ({ page }) => {
    const name = uniqueTitle('Seasonal');
    await createPage(page, uniqueTitle('Tagged'));
    await page.getByRole('button', { name: /^Categories/ }).click();
    const categories = page.getByRole('combobox', { name: 'Categories' });
    await categories.fill(name);
    await categories.press('Enter');
    await savePage(page);

    await page.goto(`/admin/categories?q=${encodeURIComponent(name)}`);
    await page
        .getByRole('row', { name })
        .getByRole('button', { name: /^Actions/ })
        .click();
    await page.getByRole('menuitem', { name: 'Delete' }).click();
    await expect(page.getByRole('dialog')).toContainText('1 item uses it and will lose this category.');
});

test('an invitation can be sent from the users list until the user signs in', async ({ page }) => {
    const email = `${uniqueTitle('invitee')
        .toLowerCase()
        .replaceAll(/[^a-z0-9]+/g, '-')}@example.com`;
    await page.goto('/admin/users');
    const invitation = page.getByRole('menuitem', { name: /invitation$/ });

    await page
        .getByRole('button', { name: /^Actions for/ })
        .first()
        .click();
    await expect(page.getByRole('menuitem', { name: 'Edit' })).toBeVisible();
    await expect(invitation).toHaveCount(0);
    await page.keyboard.press('Escape');

    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Name').fill('Invitee');
    await dialog.getByLabel('Email').fill(email);
    await dialog.locator('[type="submit"]').click();
    await expect(dialog).toBeHidden();

    await page.goto(`/admin/users?q=${encodeURIComponent(email)}`);
    await page.getByRole('row', { name: email }).getByRole('button', { name: 'Actions for Invitee' }).click();
    const sent = page.waitForRequest((request) => /\/admin\/users\/\d+\/invitation$/.test(request.url()));
    await invitation.click();
    expect((await sent).method()).toBe('POST');
    await expect(page.locator('[data-toasts] > *').last()).toBeVisible();
});
