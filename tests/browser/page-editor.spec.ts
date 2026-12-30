import { expect, test, type Locator } from '@playwright/test';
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

const header = (block: Locator) => block.locator('xpath=./div[./div[@data-block-handle]]/h3/button/div[1]');
const itemHeader = (item: Locator) => item.locator('xpath=./div[./button[@data-item-handle]]/button[@aria-expanded]');

async function writeSource(field: Locator, html: string): Promise<void> {
    await field.getByRole('button', { name: 'View source' }).click();
    await field.locator('textarea').fill(html);
    await field.getByRole('button', { name: 'View source' }).click();
}

test('block headers take their title from the heading, never the body', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Block titles'));
    await addBlock(page, 'Text + image');
    const textImage = blockCards(page).nth(0);
    await expect(header(textImage)).toHaveText('Text + image');

    await writeSource(translatedField(textImage, 'Text'), '<p>Body should be ignored</p>');
    await expect(header(textImage)).toHaveText('Text + image');

    await writeSource(translatedField(textImage, 'Heading'), '<p>The <strong>heading</strong> wins</p>');
    await expect(header(textImage)).toHaveText('The heading wins');

    await writeSource(
        translatedField(textImage, 'Heading'),
        '<p><span data-badge class="wire-badge">For women</span></p><p>Hormones off</p>',
    );
    await expect(header(textImage)).toHaveText('For women Hormones off');

    await addBlock(page, 'Location');
    const location = blockCards(page).nth(1);
    await expect(header(location)).toHaveText('Location');
    await writeSource(translatedField(location, 'Heading'), '<p>Find <strong>us</strong></p>');
    await expect(header(location)).toHaveText('Find us');

    expect(errors).toEqual([]);
});

test('every editor in a block offers links and badges, and a badge keeps its colours', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Toolbars'));
    await addBlock(page, 'Text + image');
    const block = blockCards(page).first();

    const toolbars = block.getByRole('toolbar');
    await expect(toolbars).toHaveCount(2);
    for (const toolbar of await toolbars.all()) {
        await expect(toolbar.getByRole('button', { name: 'Link', exact: true })).toBeVisible();
        await expect(toolbar.getByRole('button', { name: 'Badge', exact: true })).toBeVisible();
    }

    const body = translatedField(block, 'Text');
    const editor = body.locator('[contenteditable="true"]');
    await editor.fill('New arrivals');
    await editor.press('ControlOrMeta+a');
    await body.getByRole('button', { name: 'Badge', exact: true }).click();
    await page.locator('input[type="color"][aria-label="Background color"]').fill('#16a34a');
    await page.locator('input[type="color"][aria-label="Text color"]').fill('#fefce8');
    await page.getByRole('button', { name: 'Apply', exact: true }).click();

    const badge = editor.locator('span[data-badge]');
    await expect(badge).toHaveText('New arrivals');
    await expect(badge).toHaveAttribute('data-badge-bg', '#16a34a');
    await expect(badge).toHaveAttribute('data-badge-color', '#fefce8');

    await savePage(page);
    const stored = await storedBlocks(page);
    const html = Object.values(stored[0].content.body as Record<string, string>).join('');
    expect(html).toContain('data-badge-bg="#16a34a"');
    expect(html).toContain('data-badge-color="#fefce8"');
    expect(html).toContain('New arrivals');

    expect(errors).toEqual([]);
});

test('list items open and close, start closed after a reload, and only a new one opens', async ({ page }) => {
    const errors = collectErrors(page);

    await createPage(page, uniqueTitle('Accordion items'));
    await addBlock(page, 'Accordion');
    const block = blockCards(page).first();
    const items = block.locator('xpath=.//div[./div/button[@data-item-handle]]');

    await block.getByRole('button', { name: 'Add item' }).click();
    const first = items.last();
    await translatedField(first, 'Title').getByRole('textbox').fill('Shipping');
    await expect(itemHeader(first)).toHaveText('Shipping');

    await first.locator('button[aria-expanded]').first().click();
    await expect(translatedField(first, 'Title')).toBeHidden();
    await itemHeader(first).click();
    await expect(translatedField(first, 'Title')).toBeVisible();

    await savePage(page);
    await page.reload();
    await blockCards(page).first().locator('button[aria-expanded]').first().click();

    const reloaded = blockCards(page).first().locator('xpath=.//div[./div/button[@data-item-handle]]');
    const count = await reloaded.count();
    expect(count).toBeGreaterThan(0);
    for (const item of await reloaded.all()) {
        await expect(translatedField(item, 'Title')).toBeHidden();
    }

    await blockCards(page).first().getByRole('button', { name: 'Add item' }).click();
    await expect(reloaded).toHaveCount(count + 1);
    await expect(translatedField(reloaded.last(), 'Title')).toBeVisible();
    for (const item of (await reloaded.all()).slice(0, count)) {
        await expect(translatedField(item, 'Title')).toBeHidden();
    }

    expect(errors).toEqual([]);
});

test('the preview follows the admin dark mode, locks the page scroll and closes on Escape', async ({ page }) => {
    const errors = collectErrors(page);
    await page.emulateMedia({ colorScheme: 'dark' });

    await createPage(page, uniqueTitle('Dark preview'));
    await expect(page.locator('html')).toHaveClass(/\bdark\b/);
    await page.getByRole('button', { name: 'Preview', exact: true }).click();

    const frame = page.locator('iframe');
    await expect(frame).toHaveAttribute('src', /[?&]_scheme=dark\b/);
    await expect(page.locator('body')).toHaveClass(/\boverflow-hidden\b/);

    await page.keyboard.press('Escape');
    await expect(frame).toHaveCount(0);
    await expect(page.locator('body')).not.toHaveClass(/\boverflow-hidden\b/);

    expect(errors).toEqual([]);
});
