import { expect, test, type Locator, type Page } from '@playwright/test';
import { createContentType, createPage, pageProps, savePage, uniqueTitle } from './support';

const picked = (field: Locator) => field.locator('..').locator('[data-reka-collection-item]');

async function openCategories(page: Page) {
    await page.getByRole('button', { name: /^Categories/ }).click();

    return page.getByRole('combobox', { name: 'Categories' });
}

test('only languages from the list can be picked', async ({ page }) => {
    await page.goto('/admin/settings/general');
    const languages = page.getByRole('combobox', { name: 'Languages' });
    const pills = picked(languages);
    const before = await pills.count();

    await languages.fill('Klingon');
    await expect(page.getByRole('option', { name: 'No results found' })).toBeVisible();
    await languages.press('Enter');
    await expect(languages).toHaveValue('Klingon');
    await languages.press(',');
    await expect(pills).toHaveCount(before);

    await languages.fill('Italian');
    await languages.press('Enter');
    await expect(pills).toHaveCount(before + 1);
    await expect(pills.last()).toContainText('Italian');
});

test('a new category is offered while typing and an existing one is reused', async ({ page }) => {
    const name = uniqueTitle('Harvest');
    await createPage(page, uniqueTitle('Farm'));
    let categories = await openCategories(page);

    await categories.fill(name);
    await expect(page.getByRole('option', { name: 'No results found' })).toHaveCount(0);
    await page.getByRole('option', { name: `Add “${name}”` }).click();
    await expect(categories).toHaveValue('');
    await expect(picked(categories)).toHaveText([name]);
    await categories.fill(name.toUpperCase());
    await expect(page.getByRole('option', { name: /^Add/ })).toHaveCount(0);
    const saved = await savePage(page);
    expect(saved.new_categories).toEqual([name]);

    await createPage(page, uniqueTitle('Orchard'));
    categories = await openCategories(page);
    await categories.fill(name.slice(0, -1));
    await expect(page.getByRole('option')).toHaveText([name, `Add “${name.slice(0, -1)}”`]);
    await categories.fill(name.toLowerCase());
    await categories.press(',');
    await expect(picked(categories)).toHaveText([name]);
    expect((await savePage(page)).new_categories).toEqual([]);
    expect(((await pageProps(page)).form as { categories: unknown[] }).categories).toHaveLength(1);
});

test('someone who can’t create categories is not offered new ones', async ({ page }) => {
    await page.route('**/admin/pages/*/edit*', async (route) => {
        const response = await route.fetch();
        const body = await response.text();

        await route.fulfill({
            response,
            body: body.replaceAll(/("|&quot;)create_categories\1:true/g, '$1create_categories$1:false'),
        });
    });
    await createPage(page, uniqueTitle('Limited'));
    await page.reload();
    const categories = await openCategories(page);

    await categories.fill('Brand new');
    await expect(page.getByRole('option', { name: 'No results found' })).toBeVisible();
    await categories.press('Enter');
    await expect(categories).toHaveValue('Brand new');
    await expect(picked(categories)).toHaveCount(0);
});

test('tags are offered while typing', async ({ page }) => {
    const key = await createContentType(page, 'Recipes', [
        { key: 'labels', type: 'tags', label: 'Labels', placement: 'main' },
    ]);
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill('Soup');
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    const labels = page.getByRole('combobox', { name: 'Labels' });
    await labels.fill('Winter');
    await expect(page.getByRole('option', { name: 'Add “Winter”' })).toBeVisible();
    await labels.press('Enter');
    await labels.pressSequentially('quick,');
    await expect(picked(labels)).toHaveText(['Winter', 'quick']);
});
