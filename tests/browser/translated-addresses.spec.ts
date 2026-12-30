import { expect, test } from '@playwright/test';
import { addFrench, createPage, removeFrench, savePage, translatedField, uniqueTitle } from './support';

test('a translated title fills in its web address until you write your own', async ({ page }) => {
    const english = uniqueTitle('Delivery');
    const address = await createPage(page, english);
    await addFrench(page);

    try {
        await page.goto(address);
        await page.getByRole('button', { name: 'SEO settings' }).click();
        const title = translatedField(page, 'Title').locator('input');
        const slug = translatedField(page, 'Web address').locator('input');
        const saved = await slug.inputValue();

        await title.fill(`${english} times`);
        await expect(slug).toHaveValue(saved);

        await page.locator('[data-language-button]').first().click();
        await expect(slug).toHaveValue('');
        await title.fill('Cœur d’été');
        await expect(slug).toHaveValue('coeur-dete');
        await title.fill('Доставка 2026');
        await expect(slug).toHaveValue('');
        await title.fill(`Livraison à Noël ${saved}`);
        await expect(slug).toHaveValue(`livraison-a-noel-${saved}`);

        await slug.fill('ma-livraison');
        await title.fill('Livraison');
        await expect(slug).toHaveValue('ma-livraison');

        await slug.fill('');
        await title.fill(`Livraison ${saved}`);
        await slug.fill('');
        const languages = page.locator('[data-language="fr"]');
        if (!(await languages.isVisible())) {
            await page.getByRole('button', { name: /^Languages/ }).click();
        }
        await languages.getByRole('checkbox').click();
        await expect(slug).toHaveValue(`livraison-${saved}`);

        await savePage(page);
        await title.fill('Autre titre');
        await expect(slug).toHaveValue(`livraison-${saved}`);
        await savePage(page);
    } finally {
        page.on('dialog', (dialog) => dialog.accept());
        await removeFrench(page);
    }
});
