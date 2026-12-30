import { expect, test } from '@playwright/test';
import { addFrench, createPage, removeFrench, uniqueTitle } from './support';

const picture = (id: number, filename: string) => ({
    id,
    type: 'image',
    filename,
    alt_text: null,
    mime_type: 'image/png',
    size: 100,
    width: 1200,
    height: 700,
    duration: null,
    is_private: false,
    url: '/logo.png',
    thumbnail_url: null,
    preview_url: '/logo.png',
    credit: null,
    icon: 'photo',
    created_at: '2026-01-01T00:00:00Z',
});

test.setTimeout(20_000);

test('an empty image in another language shows the one it takes from the main language', async ({ page }) => {
    await addFrench(page);

    try {
        await createPage(page, uniqueTitle('Share me'));
        await page.route(/\/admin\/media\?/, (route) =>
            route.fulfill({
                json: {
                    items: [picture(901, 'oak.png'), picture(902, 'chene.png')],
                    has_more: false,
                    limits: { image: 1000, video: 1000 },
                    pexels: false,
                },
            }),
        );
        await page.route(/\/autosave$/, (route) => route.fulfill({ status: 204 }));

        await page.getByRole('button', { name: 'SEO settings' }).click();
        const field = page.locator('[data-text-group="seo"]');
        const inherited = field.locator('[data-inherited-media]');
        const choose = async (name: string) => {
            await field.getByRole('button', { name: 'Attach Image' }).click({ timeout: 5000 });
            const library = page.getByRole('dialog', { name: 'Media library' });
            await library.getByRole('button', { name }).first().click({ timeout: 5000 });
            await library.getByRole('button', { name: 'Insert' }).click();
        };

        await expect(field.getByText('No media selected')).toBeVisible();
        await choose('oak.png');
        await expect(field.getByRole('button', { name: 'Remove oak.png' })).toBeVisible();
        await expect(inherited).toHaveCount(0);

        await field.locator('[data-language-button]').last().click();
        await expect(inherited).toContainText('From English');
        await expect(inherited).toContainText('oak.png');
        await expect(field.getByRole('button', { name: 'Remove oak.png' })).toHaveCount(0);

        await choose('chene.png');
        await expect(inherited).toHaveCount(0);
        await field.getByRole('button', { name: 'Remove chene.png' }).click();
        await page.getByRole('dialog', { name: 'Remove media?' }).getByRole('button', { name: 'Remove' }).click();
        await expect(inherited).toContainText('oak.png');
    } finally {
        await page.unrouteAll({ behavior: 'ignoreErrors' });
        page.on('dialog', (dialog) => dialog.accept());
        await removeFrench(page);
    }
});
