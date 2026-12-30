import { expect, test, type Locator } from '@playwright/test';
import { addFrench, collectErrors, createPage, labelledField, publishPage, removeFrench, uniqueTitle } from './support';

test('a new menu item asks for a page instead of picking one', async ({ page }) => {
    const errors = collectErrors(page);
    const title = uniqueTitle('Menu target');

    await createPage(page, title);
    await publishPage(page);
    await page.goto('/admin/settings/menus');

    const header = page.locator('section').filter({ hasText: 'Header menu' });
    const before = await labelledField(header, 'Select page').count();

    await header.getByRole('button', { name: 'Add item' }).click();

    const picker = labelledField(header, 'Select page')
        .nth(before)
        .getByRole('button', { name: /^Select page/ });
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

    const label = itemCards(header).last().getByLabel('Label', { exact: true });
    await picker.click();
    await option.click();
    await expect(label).toHaveValue(title);
    await label.fill('My own words');
    await picker.click();
    await page.locator('[role="option"]:visible').filter({ hasText: 'Login' }).click();
    await expect(label).toHaveValue('My own words');
    expect(errors).toEqual([]);
});

const itemCards = (menu: Locator) => menu.locator('xpath=.//div[./div/button[@data-item-handle]]');
const itemTitle = (item: Locator) => item.locator('xpath=./div[./button[@data-item-handle]]/button[not(@aria-label)]');

test('removing a menu item happens at once and Undo brings it back', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/admin/settings/menus');

    const header = page.locator('section').filter({ hasText: 'Header menu' });
    await header.getByRole('button', { name: 'Add item' }).click();
    const item = itemCards(header).last();
    await item.getByLabel('Label', { exact: true }).fill('Temporary link');
    await expect(itemTitle(item)).toHaveText('Temporary link');
    const count = await itemCards(header).count();

    await item.getByRole('button', { name: 'Remove Temporary link' }).click();
    await expect(itemCards(header)).toHaveCount(count - 1);
    await expect(page.getByText('Temporary link removed.')).toBeVisible();
    expect(await page.evaluate(() => document.activeElement?.tagName)).toBe('BUTTON');

    await page.getByRole('button', { name: 'Undo' }).click();
    await expect(itemCards(header)).toHaveCount(count);
    await expect(itemTitle(itemCards(header).last())).toHaveText('Temporary link');

    expect(errors).toEqual([]);
});

test('switching the edit language alone leaves the menus unchanged, and a hidden error is brought into view', async ({
    page,
}) => {
    const errors = collectErrors(page);
    await addFrench(page);

    try {
        await page.goto('/admin/settings/menus');
        const dialogs: string[] = [];
        page.on('dialog', async (dialog) => {
            dialogs.push(dialog.message());
            await dialog.dismiss();
        });

        const header = page.locator('section').filter({ hasText: 'Header menu' });
        await header.getByRole('button', { name: /^EN, / }).click();
        await expect(header.getByRole('button', { name: /^FR, / })).toBeVisible();

        await page.getByRole('link', { name: 'Dashboard', exact: true }).click();
        await expect(page).toHaveURL(/\/admin$/);
        expect(dialogs).toEqual([]);

        await page.goto('/admin/settings/menus');
        const menus = page.locator('section').filter({ hasText: 'Header menu' });
        await menus.getByRole('button', { name: /^EN, / }).click();
        await menus.getByRole('button', { name: 'Add item' }).click();
        const french = itemCards(menus).last();
        await french.getByRole('button', { name: /^Settings for/ }).click();
        await expect(french.getByLabel('Label', { exact: true })).toBeHidden();
        await menus.getByRole('button', { name: /^FR, / }).click();
        await expect(menus.getByRole('button', { name: /^EN, / })).toBeVisible();

        await page.getByRole('link', { name: 'Dashboard', exact: true }).click();
        expect(dialogs).toEqual(['You have unsaved changes. Leave anyway?']);
        await expect(page).toHaveURL(/\/admin\/settings\/menus$/);

        await page.getByRole('button', { name: 'Save', exact: true }).click();
        await expect(menus.getByRole('button', { name: /^FR, / })).toBeVisible();
        const revealed = itemCards(menus).last();
        await expect(revealed.getByLabel('Label', { exact: true })).toBeVisible();
        await expect(revealed.getByText('Choose a page for this menu item.')).toBeVisible();

        expect(errors).toEqual([]);
    } finally {
        page.removeAllListeners('dialog');
        page.on('dialog', (dialog) => dialog.accept());
        await removeFrench(page);
    }
});
