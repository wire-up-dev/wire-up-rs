import { expect, test, type Page } from '@playwright/test';
import { createContentType } from './support';

const rowButton = /^(Settings for|Remove|Delete|Design options for|Place of) /;

async function unclearButtons(page: Page): Promise<string[]> {
    await page.waitForLoadState('networkidle');
    const names = await page
        .locator('main button[aria-label]')
        .evaluateAll((all) =>
            all.filter((button) => button.checkVisibility()).map((button) => button.getAttribute('aria-label')!),
        );
    const rows = names.filter((name) => rowButton.test(name));
    expect(rows.length).toBeGreaterThan(0);

    return [
        ...names.filter((name) => /^(Toggle|Remove|Delete)( field| rate| menu)?$/.test(name)),
        ...rows.filter((name, index) => rows.indexOf(name) !== index),
    ];
}

test('the buttons of a content type and its fields say what they belong to', async ({ page }) => {
    await createContentType(page, 'Recipes', [
        { key: 'servings', label: 'Servings', type: 'number', placement: 'main' },
        { key: 'notes', label: 'Notes', type: 'text', placement: 'main' },
    ]);
    await page.goto('/admin/settings/content-types');

    await page.getByRole('button', { name: 'Settings for Recipes' }).last().click();
    await expect(page.getByRole('button', { name: 'Remove Recipes' }).last()).toBeVisible();
    await expect(page.getByRole('button', { name: 'Settings for Servings' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Remove Notes' })).toBeVisible();
});

test('the buttons of menu items and custom menus say what they belong to', async ({ page }) => {
    await page.goto('/admin/settings/menus');
    const header = page.locator('section').filter({ hasText: 'Header menu' });
    for (const label of ['Visit the shop', 'Opening times']) {
        await header.getByRole('button', { name: 'Add item' }).click();
        await header.getByLabel('Label', { exact: true }).last().fill(label);
    }

    await expect(header.getByRole('button', { name: 'Settings for Visit the shop' })).toBeVisible();
    expect(await unclearButtons(page)).toEqual([]);
});

for (const name of ['roles', 'bookings']) {
    test(`the buttons of each row say what they belong to on ${name}`, async ({ page }) => {
        await page.goto(`/admin/settings/${name}`);
        if (name === 'bookings') {
            await page.getByRole('button', { name: 'Add closed days' }).click();
        }

        expect(await unclearButtons(page)).toEqual([]);
    });
}
