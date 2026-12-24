import { expect, test } from '@playwright/test';
import { addBlock, blockCards, createPage, uniqueTitle } from './support';

for (const [device, viewport] of [
    ['a desktop', { width: 1280, height: 800 }],
    ['a phone', { width: 390, height: 844 }],
] as const) {
    test.describe(`on ${device}`, () => {
        test.use({ viewport });

        test('a new block shows from its start with its first field focused', async ({ page }) => {
            await createPage(page, uniqueTitle('Blocks'));

            for (const label of ['Hero', 'Accordion', 'Contact Form']) {
                await addBlock(page, label);
                const card = blockCards(page).last();
                const header = card.locator('[data-block-handle]');
                await expect(header).toBeInViewport({ ratio: 1 });
                await expect(card.locator(':focus')).toHaveCount(1);
                await expect(card.locator(':focus')).toBeInViewport();
                const covered = await header.evaluate((element) => {
                    const bar = document.querySelector('header')?.getBoundingClientRect();

                    return element.getBoundingClientRect().top < (bar?.bottom ?? 0);
                });
                expect(covered, label).toBe(false);
            }
        });
    });
}

test('closing the block picker without choosing goes back to its button', async ({ page }) => {
    await createPage(page, uniqueTitle('Blocks'));
    const button = page.getByRole('button', { name: 'Add block' });
    await button.click();
    await expect(page.getByRole('dialog', { name: 'Add a block' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(button).toBeFocused();
});
