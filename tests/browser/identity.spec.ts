import { expect, test, type Page } from '@playwright/test';
import {
    collectErrors,
    createPage,
    labelledField,
    publishPage,
    saveSettings,
    translatedField,
    uniqueTitle,
} from './support';

async function addFrench(page: Page): Promise<void> {
    const title = uniqueTitle('Identity home');
    await createPage(page, title);
    await publishPage(page);
    await page.goto('/admin/settings/general');

    const homepage = labelledField(page, 'Homepage').getByRole('button', { name: 'Show popup' });
    if ((await homepage.textContent())?.includes('Select a page')) {
        await homepage.click();
        await page.locator('[role="option"]:visible').filter({ hasText: title }).click();
        await expect(homepage).toContainText(title);
    }

    await page.getByLabel('Languages').click();
    await page.getByLabel('Languages').fill('French');
    await page.locator('[role="option"]:visible').filter({ hasText: 'French (Français)' }).click();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('button', { name: 'French (Français)' })).toBeVisible();
    await saveSettings(page, '/admin/settings/general');
    await page.reload();
    await expect(page.getByRole('button', { name: 'French (Français)' })).toBeVisible();
}

async function removeFrench(page: Page): Promise<void> {
    await page.goto('/admin/settings/general');
    const tag = page.getByRole('button', { name: 'French (Français)' });

    if ((await tag.count()) === 0) {
        return;
    }

    await tag.click();
    await expect(tag).toHaveCount(0);
    await saveSettings(page, '/admin/settings/general');
}

test('saving switches to the language whose title is missing', async ({ page }) => {
    const errors = collectErrors(page);

    await addFrench(page);

    try {
        await page.goto('/admin/settings/identity');

        const title = translatedField(page, 'Title');
        const language = title.getByRole('button', { name: 'EN', exact: true });
        await expect(language).toBeVisible();

        await title.getByRole('textbox').fill('Browser Site');
        await page.getByRole('button', { name: 'Update', exact: true }).click();

        await expect(title.getByRole('button', { name: 'FR', exact: true })).toBeVisible();
        await expect(title.getByText('Enter a title for the selected language.')).toBeVisible();
        await expect(title.getByRole('textbox')).toHaveValue('');

        await title.getByRole('button', { name: 'FR', exact: true }).click();
        await expect(title.getByRole('textbox')).toHaveValue('Browser Site');

        expect(errors).toEqual([]);
    } finally {
        await removeFrench(page);
    }
});
