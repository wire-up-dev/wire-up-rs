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
    await addBlock(page, 'Rich Text');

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
    await addBlock(page, 'Rich Text');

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

    await blockCards(page).first().getByRole('button', { name: 'Toggle', exact: true }).click();
    const reloaded = translatedField(blockCards(page).first(), 'Text');
    await expect(reloaded.locator('[contenteditable="true"]')).toContainText('Edited in source');
    await expect(reloaded.locator('[contenteditable="true"] strong')).toHaveText('source');

    expect(errors).toEqual([]);
});

test('source view edits are kept when saving straight from the source view', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Source save'));
    await addBlock(page, 'Rich Text');

    const body = translatedField(blockCards(page).first(), 'Text');
    await body.getByRole('button', { name: 'View source' }).click();
    await body.locator('textarea').fill('<p>Saved from source</p>');

    await savePage(page);
    await page.reload();

    const stored = await storedBlocks(page);
    expect(bodyHtml(stored[0].content)).toContain('<p>Saved from source</p>');
    expect(errors).toEqual([]);
});
