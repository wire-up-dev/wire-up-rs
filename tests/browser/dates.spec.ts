import { expect, test, type Page } from '@playwright/test';

test.use({ locale: 'fr-FR' });

async function pickedDay(page: Page): Promise<string> {
    const picker = page.getByRole('button', { name: /^Day, / });
    await expect(picker).toBeVisible();

    return (await picker.innerText()).trim();
}

test('dates follow the site’s main language, not the browser’s', async ({ page }) => {
    await page.goto('/ui');
    expect(await pickedDay(page)).toBe('Dec 15, 2026');

    await page.route('**/ui', async (route) => {
        const response = await route.fetch();
        const body = (await response.text()).replaceAll('"day_first":false', '"day_first":true');
        await route.fulfill({ response, body });
    });
    await page.reload();
    expect(await pickedDay(page)).toBe('15 Dec 2026');
});
