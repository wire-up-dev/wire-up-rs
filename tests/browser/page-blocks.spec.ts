import { expect, test, type Locator } from '@playwright/test';
import {
    addBlock,
    blockCards,
    collectErrors,
    createPage,
    publishPage,
    savePage,
    storedBlocks,
    translatedField,
    uniqueTitle,
} from './support';

interface SentBlock {
    id: number | null;
    type: string;
    content: { customFields?: { id: string }[]; fieldOrder?: string[] };
}

interface FormContent {
    customFields: { id: string; label: Record<string, string> }[];
    fieldOrder: string[];
}

const fieldCards = (block: Locator) => block.locator('xpath=.//div[./div/button[@data-field-handle]]');

test('a new block keeps its id when the page is saved twice', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Twice saved'));
    await addBlock(page, 'Rich text');
    await expect(blockCards(page)).toHaveCount(1);

    const first = (await savePage(page)).blocks as SentBlock[];
    expect(first).toHaveLength(1);
    expect(first[0].id).toBeNull();

    const second = (await savePage(page)).blocks as SentBlock[];
    expect(second).toHaveLength(1);
    expect(typeof second[0].id).toBe('number');

    await page.reload();

    await expect(blockCards(page)).toHaveCount(1);
    expect(await storedBlocks(page)).toHaveLength(1);
    expect(errors).toEqual([]);
});

test('a duplicated block gets fresh ids and edits to it leave the original alone', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Duplicated block'));
    await addBlock(page, 'Contact form');

    const original = blockCards(page).nth(0);
    await original.getByRole('button', { name: 'Add field' }).click();
    await page.getByRole('menuitem', { name: 'Custom field' }).click();

    const originalField = fieldCards(original).last();
    await translatedField(originalField, 'Label').getByRole('textbox').fill('Original question');
    await expect(originalField.getByText('Original question', { exact: true })).toBeVisible();

    await savePage(page);

    await original.getByRole('button', { name: /^Options/ }).click();
    await page.getByRole('menuitem', { name: 'Duplicate' }).click();
    await expect(blockCards(page)).toHaveCount(2);

    const copy = blockCards(page).nth(1);
    await copy.locator('button[aria-expanded]').first().click();

    const copyField = fieldCards(copy).filter({ hasText: 'Original question' });
    await copyField.locator('button[aria-expanded]').first().click();
    await translatedField(copyField, 'Label').getByRole('textbox').fill('Copied question');

    await expect(copy.getByText('Copied question', { exact: true })).toBeVisible();
    await expect(original.getByText('Original question', { exact: true })).toBeVisible();
    await expect(original.getByText('Copied question', { exact: true })).toHaveCount(0);

    const sent = (await savePage(page)).blocks as SentBlock[];
    expect(sent).toHaveLength(2);
    expect(typeof sent[0].id).toBe('number');
    expect(sent[1].id).toBeNull();

    const originalId = sent[0].content.customFields?.[0]?.id;
    const copyId = sent[1].content.customFields?.[0]?.id;
    expect(originalId).toBeTruthy();
    expect(copyId).toBeTruthy();
    expect(copyId).not.toBe(originalId);
    expect(sent[0].content.fieldOrder).toContain(originalId);
    expect(sent[1].content.fieldOrder).toContain(copyId);
    expect(sent[1].content.fieldOrder).not.toContain(originalId);

    await page.reload();
    await expect(blockCards(page)).toHaveCount(2);

    const stored = await storedBlocks(page);
    expect(stored).toHaveLength(2);
    expect(stored[0].id).not.toBe(stored[1].id);

    const [first, second] = stored.map((block) => block.content as unknown as FormContent);
    expect(first.customFields[0].id).toBe(originalId);
    expect(second.customFields[0].id).toBe(copyId);
    expect(Object.values(first.customFields[0].label)).toContain('Original question');
    expect(Object.values(second.customFields[0].label)).toContain('Copied question');
    expect(first.fieldOrder).toContain(originalId);
    expect(second.fieldOrder).toContain(copyId);
    expect(second.fieldOrder).not.toContain(originalId);

    await blockCards(page).nth(0).locator('button[aria-expanded]').first().click();
    await blockCards(page).nth(1).locator('button[aria-expanded]').first().click();
    await expect(blockCards(page).nth(0).getByText('Original question', { exact: true })).toBeVisible();
    await expect(blockCards(page).nth(1).getByText('Copied question', { exact: true })).toBeVisible();

    expect(errors).toEqual([]);
});

test('published blocks are spaced by the default block gap', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Block spacing'));
    for (const text of ['First section', 'Second section']) {
        await addBlock(page, 'Rich text');
        await translatedField(blockCards(page).last(), 'Text').locator('[contenteditable="true"]').fill(text);
    }
    const path = await publishPage(page);

    await page.goto(path);
    const article = page.locator('main article');
    const blocks = article.locator(':scope > [data-block]');
    await expect(blocks).toHaveCount(2);

    expect(await article.evaluate((element) => getComputedStyle(element).rowGap)).toBe('64px');
    expect(await article.evaluate((element) => getComputedStyle(element).marginBottom)).toBe('128px');
    const first = await blocks.nth(0).boundingBox();
    const second = await blocks.nth(1).boundingBox();
    expect(Math.round(second!.y - (first!.y + first!.height))).toBe(64);
    expect(errors).toEqual([]);
});

test('a block with a long title fits the screen on a phone', async ({ page }) => {
    const title = uniqueTitle('Long title');
    await createPage(page, title);
    await addBlock(page, 'Hero');
    await translatedField(blockCards(page).nth(0), 'Heading')
        .getByRole('textbox')
        .fill('Need a new site, a WordPress move or a custom app for your team?');
    await savePage(page);

    await page.setViewportSize({ width: 390, height: 844 });
    await page.reload();

    const options = blockCards(page)
        .nth(0)
        .getByRole('button', { name: /^Options/ });
    await expect(options).toBeInViewport({ ratio: 1 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);

    await page.setViewportSize({ width: 1280, height: 720 });
    await createPage(page, uniqueTitle('Copying'));
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'Add block' }).click();
    const dialog = page.getByRole('dialog', { name: 'Add a block' });
    await dialog.getByRole('tab', { name: 'From another page' }).click();
    await dialog.getByPlaceholder('Search pages and records…').fill(title);
    await dialog.getByRole('button', { name: new RegExp(`^${title}`) }).click();
    await expect(dialog.getByRole('button', { name: 'Copy here' })).toBeInViewport({ ratio: 1 });
    await expect(dialog.getByRole('button', { name: 'Link here' })).toBeInViewport({ ratio: 1 });
});

test('the heading level sits under More options and opens when it is set', async ({ page }) => {
    await createPage(page, uniqueTitle('Levels'));
    await addBlock(page, 'Stats');
    const card = blockCards(page).first();
    const level = card.getByText('Heading level', { exact: true });
    await expect(level).toBeHidden();

    const more = card.getByRole('button', { name: 'More options' });
    await more.click();
    await expect(level).toBeVisible();
});
