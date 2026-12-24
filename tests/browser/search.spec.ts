import { expect, test } from '@playwright/test';
import { createPage, uniqueTitle } from './support';

test('the search box finds a page by words in any order and opens it', async ({ page }) => {
    const title = uniqueTitle('Walnut desk lamp');
    const [, code] = title.split('lamp ');
    await createPage(page, title);
    await page.goto('/admin');
    await page.keyboard.press('ControlOrMeta+k');
    const dialog = page.getByRole('dialog', { name: 'Search' });
    await dialog.locator('input').fill(`${code} LAMP walnut`);
    await dialog.getByRole('option', { name: title }).click();
    await expect(page).toHaveURL(/\/admin\/pages\/\d+\/edit$/);
});

test('a long description leaves room for the name in the search box', async ({ page }) => {
    await page.route('**/admin/search?*', (route) =>
        route.fulfill({
            json: {
                groups: [
                    {
                        heading: 'Inbox',
                        items: [
                            {
                                label: 'Joanna Reyes-Whittaker',
                                description:
                                    'Hello, I would like to know if the walnut dining table is still available this spring',
                                icon: 'inbox',
                                url: '/admin/inbox/1',
                            },
                        ],
                    },
                ],
            },
        }),
    );
    await page.goto('/admin');
    await page.keyboard.press('ControlOrMeta+k');
    const dialog = page.getByRole('dialog', { name: 'Search' });
    await dialog.locator('input').fill('joanna');
    const name = dialog.getByText('Joanna Reyes-Whittaker');
    await expect(name).toBeVisible();
    expect(await name.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
});

test('the help search matches words in any order', async ({ page }) => {
    await page.goto('/admin/help');
    const questions = page.locator('main [data-state] button');
    const first = (await questions.first().innerText()).trim();
    const words = first.replace(/[?.,]/g, '').split(/\s+/).reverse().join(' ');
    const search = page.locator('main input').first();
    await search.fill(words);
    await expect(questions.filter({ hasText: first })).toBeVisible();
    await search.fill(`${words} zzzz`);
    await expect(page.getByText('No results found')).toBeVisible();
});
