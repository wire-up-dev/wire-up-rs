import { expect, test } from '@playwright/test';
import { addBlock, blockCards, createPage, uniqueTitle } from './support';

test('a dropdown can be reached, opened and changed with the keyboard', async ({ page }) => {
    await createPage(page, uniqueTitle('Keyboard list'));
    await page.getByRole('button', { name: /^Status/ }).click();
    const status = page.locator('button[aria-haspopup="listbox"][aria-label="Status"]');
    const options = page.getByRole('listbox', { name: 'Status' }).getByRole('option');
    const highlighted = page.locator('[role="option"][data-highlighted]:visible');

    await expect(status).toHaveAttribute('tabindex', '0');
    await status.focus();
    await page.keyboard.press('ArrowDown');
    await expect(options.first()).toBeVisible();
    await expect(highlighted).toHaveText('Draft');
    await expect(highlighted).toBeFocused();

    await page.keyboard.press('ArrowDown');
    await expect(highlighted).not.toHaveText('Draft');
    await page.keyboard.press('Home');
    await expect(highlighted).toHaveText('Draft');
    await page.keyboard.press('p');
    await expect(highlighted).toHaveText('Published');
    await page.keyboard.press('Enter');
    await expect(options.first()).toBeHidden();
    await expect(status).toContainText('Published');
    await expect(status).toBeFocused();

    await page.keyboard.press('Enter');
    await expect(highlighted).toHaveText('Published');
    await page.keyboard.press('Escape');
    await expect(options.first()).toBeHidden();
    await expect(status).toBeFocused();

    await page.keyboard.press('Space');
    await expect(highlighted).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(options.first()).toBeHidden();
    await expect(status).not.toBeFocused();
    await page.keyboard.press('Shift+Tab');
    await expect(status).toBeFocused();
    await expect(status).toContainText('Published');
});

test('a dropdown with a search field works with the keyboard', async ({ page }) => {
    await page.goto('/admin/settings/general');
    const currency = page.getByRole('button', { name: /^Currency/ });

    await currency.focus();
    await page.keyboard.press('ArrowDown');
    await expect(page.getByRole('listbox', { name: 'Currency' })).toBeVisible();
    await page.keyboard.type('swiss');
    await page.keyboard.press('Enter');
    await expect(currency).toContainText('CHF');
    await expect(currency).toBeFocused();
});

test('a dropdown inside a block works with the keyboard', async ({ page }) => {
    await createPage(page, uniqueTitle('Keyboard block'));
    await addBlock(page, 'Hero');
    const height = blockCards(page)
        .first()
        .getByRole('button', { name: /^Height/ });
    const before = await height.textContent();
    await height.focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('[role="option"][data-highlighted]:visible')).toBeFocused();
    await page.keyboard.press('End');
    await page.keyboard.press('Enter');
    await expect(height).not.toHaveText(before!);
    await expect(height).toBeFocused();
});
