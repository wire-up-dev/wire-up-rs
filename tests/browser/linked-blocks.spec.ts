import { expect, test, type Page } from '@playwright/test';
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

async function linkFrom(page: Page, title: string): Promise<void> {
    await page.getByRole('button', { name: 'Add block' }).click();
    const dialog = page.getByRole('dialog', { name: 'Add a block' });
    await dialog.getByRole('tab', { name: 'From another page' }).click();
    await dialog.getByPlaceholder('Search pages and records…').fill(title);
    await dialog.getByRole('button', { name: new RegExp(`^${title}`) }).click();
    await dialog.getByRole('button', { name: 'Link here' }).click();
    await expect(dialog).toBeHidden();
}

test('a linked block follows its original until it is unlinked', async ({ page }) => {
    const errors = collectErrors(page);
    const home = uniqueTitle('Original');
    const about = uniqueTitle('Linking');

    const homeEditor = await createPage(page, home);
    await addBlock(page, 'Rich Text');
    const heading = translatedField(blockCards(page).nth(0), 'Heading').getByRole('textbox');
    await heading.fill('First offer');
    await publishPage(page);

    const aboutEditor = await createPage(page, about);
    await linkFrom(page, home);
    const linked = blockCards(page).nth(0);
    await expect(linked.getByText('First offer', { exact: true })).toBeVisible();
    await expect(linked.getByText(`Rich Text from ${home}`)).toBeVisible();
    const address = await publishPage(page);

    await page.goto(address);
    await expect(page.getByText('First offer')).toBeVisible();

    await page.goto(homeEditor);
    await blockCards(page).nth(0).getByRole('button', { name: 'Toggle', exact: true }).click();
    await expect(page.getByText(`Also shown on ${about}.`)).toBeVisible();
    await heading.fill('Second offer');
    await savePage(page);

    await page.goto(address);
    await expect(page.getByText('Second offer')).toBeVisible();

    await page.goto(aboutEditor);
    await linked.getByRole('button', { name: 'Toggle', exact: true }).click();
    await expect(linked.getByRole('link', { name: 'Edit original' })).toHaveAttribute('href', homeEditor);
    await linked.getByRole('button', { name: 'Unlink' }).click();
    await expect(translatedField(linked, 'Heading').getByRole('textbox')).toContainText('Second offer');
    await savePage(page);

    const [stored] = await storedBlocks(page);
    expect(stored.type).toBe('rich-text');
    expect(errors).toEqual([]);
});
