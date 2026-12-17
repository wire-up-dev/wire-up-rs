import { expect, test } from '@playwright/test';
import { collectErrors, createPage, labelledField, publishPage, uniqueTitle } from './support';

test('a new menu item asks for a page instead of picking one', async ({ page }) => {
    const errors = collectErrors(page);
    const title = uniqueTitle('Menu target');

    await createPage(page, title);
    await publishPage(page);
    await page.goto('/admin/settings/menus');

    const header = page.locator('section').filter({ hasText: 'Header menu' });
    const before = await labelledField(header, 'Select Page').count();

    await header.getByRole('button', { name: 'Add item' }).click();

    const picker = labelledField(header, 'Select Page').nth(before).getByRole('button', { name: 'Show popup' });
    await expect(picker).toBeVisible();
    await expect(picker).toHaveText('Choose a page...');
    await expect(picker).not.toContainText(title);

    await picker.click();
    const option = page.locator('[role="option"]:visible').filter({ hasText: title });
    await expect(option).toBeVisible();
    await expect(option).not.toHaveAttribute('data-state', 'checked');
    await expect(page.locator('[role="option"][aria-selected="true"]:visible')).toHaveCount(0);
    await page.keyboard.press('Escape');

    await expect(picker).toHaveText('Choose a page...');
    expect(errors).toEqual([]);
});
