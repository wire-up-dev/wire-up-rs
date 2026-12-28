import { expect, test, type Page } from '@playwright/test';
import { addBlock, createPage, uniqueTitle } from './support';

async function headings(page: Page): Promise<{ level: number; text: string }[]> {
    await expect(page.locator('h1').filter({ visible: true })).toHaveCount(1);
    await page.waitForLoadState('networkidle');

    return page
        .locator('h1, h2, h3, h4, h5, h6')
        .filter({ visible: true })
        .evaluateAll((all) =>
            all.map((heading) => ({ level: Number(heading.tagName[1]), text: heading.textContent!.trim() })),
        );
}

const pages: Record<string, string[]> = {
    '': ['Recent activity'],
    analytics: ['Analytics', 'Top pages'],
    help: ['Help & Support'],
    account: ['Delete account'],
    'account/security': ['Two-factor authentication', 'Passkeys'],
    'settings/bookings': ['Weekly hours', 'Closed days', 'Calendar feed'],
    'settings/design': ['Colors', 'Type and spacing', 'Header', 'Footer', 'Sign-in page', 'Custom CSS'],
    'settings/shop': ['Shipping', 'Tax'],
    'settings/integrations': ['Google Analytics'],
    'settings/monitoring': ['Background work', 'Sentry'],
    'settings/developer': ['Error reports'],
    'settings/backups': ['Backups'],
    'settings/export-import': ['Export this site', 'Import a site'],
    'settings/translations': [],
    'settings/updates': [],
    nowhere: ['Page not found'],
};

for (const [path, titles] of Object.entries(pages)) {
    test(`the section titles are headings on /admin/${path}`, async ({ page }) => {
        await page.route('https://fonts.googleapis.com/**', (route) => route.abort());
        await page.goto(`/admin/${path}`);
        const found = await headings(page);

        expect(found.map((heading) => heading.text)).toEqual(expect.arrayContaining(titles));
        found.forEach((heading, index) => {
            expect(heading.level, heading.text).toBeLessThanOrEqual((found[index - 1]?.level ?? 0) + 1);
        });
    });
}

test('blocks and sidebar sections are headings in the page editor', async ({ page }) => {
    await createPage(page, uniqueTitle('Headings'));
    await addBlock(page, 'Rich Text');

    await expect(page.getByRole('heading', { level: 3, name: 'Rich Text' })).toBeVisible();
    await expect(page.getByRole('heading', { level: 2, name: /^Status/ })).toBeVisible();
    await expect(page.getByRole('heading', { level: 3, name: 'Rich Text' }).getByRole('button')).toHaveCount(1);
});
