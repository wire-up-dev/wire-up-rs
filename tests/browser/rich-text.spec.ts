import { expect, test } from '@playwright/test';
import {
    addBlock,
    blockCards,
    collectErrors,
    createPage,
    savePage,
    storedBlocks,
    translatedField,
    uniqueTitle,
} from './support';

const bodyHtml = (content: Record<string, unknown>) => Object.values(content.body as Record<string, string>);

test('a rich text block opens without script errors', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Rich text opens'));
    await addBlock(page, 'Rich text');

    const block = blockCards(page).first();
    const body = translatedField(block, 'Text');
    await expect(body.getByRole('toolbar')).toBeVisible();
    await expect(body.locator('[contenteditable="true"]')).toBeVisible();

    await body.locator('[contenteditable="true"]').fill('Typed into the editor');
    await expect(body.locator('[contenteditable="true"]')).toContainText('Typed into the editor');

    expect(errors).toEqual([]);
});

test('edits made in the source view are kept after switching back and saving', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Source view'));
    await addBlock(page, 'Rich text');

    const body = translatedField(blockCards(page).first(), 'Text');
    await body.locator('[contenteditable="true"]').fill('Before the source edit');

    await body.getByRole('button', { name: 'View source' }).click();
    const source = body.locator('textarea');
    await expect(source).toHaveValue(/Before the source edit/);
    await source.fill('<p>Edited in <strong>source</strong></p>');

    await body.getByRole('button', { name: 'View source' }).click();
    await expect(source).toBeHidden();
    await expect(body.locator('[contenteditable="true"] strong')).toHaveText('source');

    await savePage(page);
    await page.reload();

    const stored = await storedBlocks(page);
    expect(stored).toHaveLength(1);
    expect(bodyHtml(stored[0].content)).toContain('<p>Edited in <strong>source</strong></p>');

    await blockCards(page).first().locator('button[aria-expanded]').first().click();
    const reloaded = translatedField(blockCards(page).first(), 'Text');
    await expect(reloaded.locator('[contenteditable="true"]')).toContainText('Edited in source');
    await expect(reloaded.locator('[contenteditable="true"] strong')).toHaveText('source');

    expect(errors).toEqual([]);
});

test('source view edits are kept when saving straight from the source view', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Source save'));
    await addBlock(page, 'Rich text');

    const body = translatedField(blockCards(page).first(), 'Text');
    await body.getByRole('button', { name: 'View source' }).click();
    await body.locator('textarea').fill('<p>Saved from source</p>');

    await savePage(page);
    await page.reload();

    const stored = await storedBlocks(page);
    expect(bodyHtml(stored[0].content)).toContain('<p>Saved from source</p>');
    expect(errors).toEqual([]);
});

test('editing a word keeps formatting the toolbar has no button for', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Kept formatting'));
    await addBlock(page, 'Rich text');

    const rest = [
        '<p><code>Laravel 13</code> <strong><code>Vue 3</code></strong> <a href="/docs"><code>docs</code></a></p>',
        '<p>H<sub>2</sub>O, 1<sup>st</sup>, <mark>new</mark></p>',
        '<blockquote><p>A quote</p></blockquote>',
        '<hr>',
        '<pre><code>cargo build</code></pre>',
        '<p><a target="_blank" href="https://example.test">elsewhere</a></p>',
        '<ul><li><p>Last</p></li></ul>',
    ].join('');

    const body = translatedField(blockCards(page).first(), 'Text');
    await body.getByRole('button', { name: 'View source' }).click();
    await body.locator('textarea').fill(`<p>Before</p>${rest}`);
    await body.getByRole('button', { name: 'View source' }).click();

    const first = body.locator('[contenteditable="true"] > p').first();
    await expect(first).toHaveText('Before');
    await first.dblclick();
    await page.keyboard.type('After');
    await expect(first).toHaveText('After');

    await savePage(page);
    const stored = await storedBlocks(page);
    expect(bodyHtml(stored[0].content)[0]).toBe(`<p>After</p>${rest}`);

    expect(errors).toEqual([]);
});

test('a new link opens in a new tab, and changing an address keeps how a link opens', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Links'));
    await addBlock(page, 'Rich text');

    const body = translatedField(blockCards(page).first(), 'Text');
    await body.getByRole('button', { name: 'View source' }).click();
    await body.locator('textarea').fill('<p>Plain</p><p><a href="/old">Linked</a></p>');
    await body.getByRole('button', { name: 'View source' }).click();

    for (const [text, address] of [
        ['Plain', 'https://example.test/new'],
        ['Linked', 'https://example.test/moved'],
    ]) {
        await body.locator('[contenteditable="true"]').getByText(text, { exact: true }).dblclick();
        await body.getByRole('button', { name: 'Link', exact: true }).click();
        await page.locator('input[type="url"][placeholder="https://"]').fill(address);
        await page.getByRole('button', { name: 'Apply', exact: true }).click();
    }

    await savePage(page);
    const stored = await storedBlocks(page);
    expect(bodyHtml(stored[0].content)[0]).toBe(
        '<p><a target="_blank" rel="noopener noreferrer nofollow" href="https://example.test/new">Plain</a></p>' +
            '<p><a href="https://example.test/moved">Linked</a></p>',
    );

    expect(errors).toEqual([]);
});

test('the alignment menu opens with the mouse and the keyboard', async ({ page }) => {
    const errors = collectErrors(page);
    await createPage(page, uniqueTitle('Aligned'));
    await addBlock(page, 'Rich text');
    const field = translatedField(blockCards(page).first(), 'Text');
    const text = field.locator('[contenteditable="true"]');
    await text.fill('In the middle');

    const button = field.getByRole('button', { name: 'Alignment', exact: true });
    await expect(button).toHaveAttribute('aria-haspopup', 'menu');
    await button.click();
    await page.getByRole('menuitem', { name: /center/i }).click();
    await expect(text.locator('p')).toHaveCSS('text-align', 'center');

    await button.focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('menuitem', { name: /right/i })).toBeVisible();
    await page.keyboard.press('Escape');
    expect(errors).toEqual([]);
});
