import { expect, test, type Locator, type Page } from '@playwright/test';
import {
    addBlock,
    blockCards,
    createContentType,
    createPage,
    savePage,
    saveSettings,
    storedBlocks,
    uniqueTitle,
} from './support';

const handles = (scope: Locator) => scope.locator('[data-reorder-handle]');
const names = (list: Locator) =>
    list.evaluateAll((all) => all.map((handle) => handle.getAttribute('aria-label')!.replace('Reorder ', '')));
const announced = (page: Page) => page.locator('[data-announcement]');

test('fields of a content type move with the arrow keys and with the mouse', async ({ page }) => {
    await createContentType(
        page,
        'Sortable',
        ['First', 'Second', 'Third'].map((label) => ({
            key: label.toLowerCase(),
            label,
            type: 'text',
            placement: 'main',
        })),
    );
    await page.goto('/admin/settings/content-types');
    await page.getByRole('button', { name: 'Settings for Sortable' }).last().click();
    const fields = page.locator('[data-field-handle]');
    const types = page.locator('[data-type-handle]');
    const typesBefore = await names(types);
    expect(await names(fields)).toEqual(['First', 'Second', 'Third']);

    await page.getByRole('button', { name: 'Reorder First' }).focus();
    await page.keyboard.press('ArrowDown');
    await expect(announced(page)).toHaveText('First moved to 2 of 3.');
    await expect(page.getByRole('button', { name: 'Reorder First' })).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowDown');
    expect(await names(fields)).toEqual(['Second', 'Third', 'First']);
    await page.keyboard.press('ArrowUp');
    expect(await names(fields)).toEqual(['Second', 'First', 'Third']);

    const from = (await page.getByRole('button', { name: 'Reorder Third' }).boundingBox())!;
    const to = (await page.getByRole('button', { name: 'Reorder Second' }).boundingBox())!;
    await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
    await page.mouse.down();
    await page.mouse.move(to.x + to.width / 2, to.y + to.height, { steps: 8 });
    await page.waitForTimeout(250);
    await page.mouse.move(to.x + to.width / 2, to.y + 2, { steps: 8 });
    await page.waitForTimeout(250);
    await page.mouse.up();
    await expect.poll(() => names(fields)).toEqual(['Third', 'Second', 'First']);
    expect(await names(types)).toEqual(typesBefore);

    await saveSettings(page, '/admin/settings/content-types');
    await page.reload();
    await page.getByRole('button', { name: 'Settings for Sortable' }).last().click();
    expect(await names(page.locator('[data-field-handle]'))).toEqual(['Third', 'Second', 'First']);
});

test('menu items move with the arrow keys', async ({ page }) => {
    await page.goto('/admin/settings/menus');
    const header = page.locator('section').filter({ hasText: 'Header menu' });
    for (const label of ['Lamps', 'Chairs']) {
        await header.getByRole('button', { name: 'Add item' }).click();
        await header.getByLabel('Label', { exact: true }).last().fill(label);
    }

    await header.getByRole('button', { name: 'Reorder Chairs' }).focus();
    await page.keyboard.press('ArrowUp');

    expect((await names(handles(header))).slice(-2)).toEqual(['Chairs', 'Lamps']);
    await expect(header.getByRole('button', { name: 'Reorder Chairs' })).toBeFocused();
});

test('items and form fields inside a block move with the arrow keys', async ({ page }) => {
    await createPage(page, uniqueTitle('Reorder'));
    await addBlock(page, 'Contact Form');
    const form = blockCards(page).first();
    const before = await names(handles(form));

    await handles(form).first().focus();
    await page.keyboard.press('ArrowDown');
    await expect(handles(form).nth(1)).toBeFocused();
    const after = [before[1], before[0], ...before.slice(2)];
    expect(await names(handles(form))).toEqual(after);

    await savePage(page);
    const [stored] = await storedBlocks(page);
    expect((stored.content.fieldOrder as string[]).length).toBe(before.length);
    await page.reload();
    await blockCards(page).first().getByRole('heading', { level: 3 }).getByRole('button').click();
    expect(await names(handles(blockCards(page).first()))).toEqual(after);
});

test('hand-picked records move with the arrow keys', async ({ page }) => {
    const type = uniqueTitle('Sofas');
    const list = `/admin/records/${await createContentType(page, type.replace(/\W/g, ''))}`;
    for (const title of ['Oak sofa', 'Pine sofa']) {
        await page.goto(list);
        await page.getByRole('button', { name: 'Add', exact: true }).click();
        const add = page.getByRole('dialog', { name: /^Add a new/ });
        await add.getByLabel('Title').fill(title);
        await add.getByRole('button', { name: 'Create' }).click();
        await expect(page).toHaveURL(/\/admin\/records\/\w+\/\d+\/edit/);
    }

    await createPage(page, uniqueTitle('Picked'));
    await addBlock(page, 'Collection');
    const block = blockCards(page).first();
    await block.getByRole('button', { name: /^Content type/ }).click();
    await page.getByRole('option', { name: type.replace(/\W/g, '') }).click();
    await block.getByRole('radio', { name: 'Hand-picked' }).click();
    await block.getByRole('button', { name: /^Select/ }).click();
    const library = page.getByRole('dialog');
    await library.getByRole('button', { name: /Oak sofa/ }).click();
    await library.getByRole('button', { name: /Pine sofa/ }).click();
    await library.getByRole('button', { name: 'Select', exact: true }).click();
    expect(await names(handles(block))).toEqual(['Oak sofa', 'Pine sofa']);

    await block.getByRole('button', { name: 'Reorder Pine sofa' }).focus();
    await page.keyboard.press('ArrowUp');
    expect(await names(handles(block))).toEqual(['Pine sofa', 'Oak sofa']);
    await expect(block.getByRole('button', { name: 'Reorder Pine sofa' })).toBeFocused();
});
