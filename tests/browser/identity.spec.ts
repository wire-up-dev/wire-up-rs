import { expect, test } from '@playwright/test';
import { addFrench, collectErrors, removeFrench, translatedField } from './support';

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
