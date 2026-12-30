import { expect, test } from '@playwright/test';
import { blockCards, createPage, uniqueTitle } from './support';

test('Enter in the block search adds the outlined first match', async ({ page }) => {
    await createPage(page, uniqueTitle('Search'));
    await page.getByRole('button', { name: 'Add block' }).click();
    const dialog = page.getByRole('dialog', { name: 'Add a block' });
    const search = dialog.getByRole('textbox', { name: 'Search blocks' });
    const first = dialog.locator('[data-first-match]');

    await search.press('Enter');
    await search.fill('zzzz');
    await search.press('Enter');
    await expect(dialog).toBeVisible();
    await expect(first).toHaveCount(0);

    await search.fill('image');
    await expect(dialog.getByRole('button', { name: /^Hero/ })).toBeVisible();
    await expect(first).toContainText('Text + image');

    await search.fill('text');
    await expect(first).toContainText('Rich text');
    await search.press('Enter');
    await expect(dialog).toBeHidden();
    await expect(blockCards(page)).toHaveCount(1);
    await expect(blockCards(page)).toContainText('Rich text');
});

for (const [platform, search, save] of [
    ['Win32', 'Ctrl K', 'Ctrl S'],
    ['MacIntel', '⌘K', '⌘S'],
]) {
    test(`shortcuts show the keys of ${platform}`, async ({ page }) => {
        await page.addInitScript((value) => {
            Object.defineProperty(navigator, 'platform', { get: () => value });
        }, platform);
        await page.goto('/admin');

        await expect(page.getByText(search, { exact: true })).toBeVisible();
        await page.keyboard.press('?');
        await expect(page.locator('[data-shortcuts] kbd').first()).toHaveText(save);
    });
}
