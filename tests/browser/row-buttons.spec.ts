import { expect, test, type Page } from '@playwright/test';
import { createContentType, createPage, uniqueTitle } from './support';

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

test('the row menu stays in view in narrow windows', async ({ page }) => {
    await createPage(page, uniqueTitle('Narrow'));
    for (const path of ['pages', 'inbox', 'orders']) {
        for (const width of [768, 1024]) {
            await page.setViewportSize({ width, height: 800 });
            await page.goto(`/admin/${path}`);
            const head = page.locator('main thead th').last();
            await expect(head).toHaveCSS('position', 'sticky');
            const edge = await head.evaluate(
                (cell) =>
                    cell.closest('table')!.parentElement!.getBoundingClientRect().right -
                    cell.getBoundingClientRect().right,
            );
            expect(edge, `${path} at ${width}`).toBeGreaterThanOrEqual(-1);
        }
    }

    await page.goto('/admin/pages');
    const menu = page.locator('main tbody tr').first().locator('button[aria-label^="Actions for"]');
    await expect(menu).toBeInViewport({ ratio: 1 });
});

test('a content type name that is already in use is refused', async ({ page }) => {
    const name = `Workshops${Date.now().toString(36)}`;
    await createContentType(page, name);
    await page.goto('/admin/settings/content-types');
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Custom type' }).click();
    const fields = page.locator('[data-reorder-list] > div').last();
    await fields.getByLabel('Name', { exact: true }).fill(name.toLowerCase());
    await fields.getByLabel('Web address', { exact: true }).fill(`other-${Date.now().toString(36)}`);
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(
        page.getByText(`You already have a content type called “${name.toLowerCase()}”.`).first(),
    ).toBeVisible();

    await fields.getByLabel('Name', { exact: true }).fill(`${name} two`);
    const saved = page.waitForResponse((response) => response.request().method() === 'PUT');
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await saved;
    await expect(page.getByText(/^You already have a content type/)).toHaveCount(0);
});
