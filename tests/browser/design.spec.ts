import { expect, test, type Page } from '@playwright/test';
import { collectErrors, labelledField, pageProps } from './support';

interface Font {
    key: string;
    label: string;
    stack: string;
    google: string;
}

async function openDesign(page: Page): Promise<void> {
    await page.route('https://fonts.googleapis.com/**', (route) => route.abort());
    await page.route('https://fonts.gstatic.com/**', (route) => route.abort());
    await page.goto('/admin/settings/design');
}

const previewHeading = (page: Page) => page.locator('p').filter({ hasText: 'Build something great' });
const fontOf = (page: Page, selector: string) =>
    page
        .locator(selector)
        .first()
        .evaluate((element) => getComputedStyle(element).fontFamily);

test('the preview loads its web fonts and a font change restyles only the preview, without a request', async ({
    page,
}) => {
    const errors = collectErrors(page, [/fonts\.googleapis\.com|ERR_FAILED/]);
    await openDesign(page);

    const link = page.locator('link#design-preview-fonts');
    await expect(link).toHaveAttribute('href', /^https:\/\/fonts\.googleapis\.com\/css2\?family=/);

    const props = await pageProps(page);
    const fonts = (props.options as { fonts: Font[] }).fonts;
    const current = (props.form as { heading_font: string }).heading_font;
    const next = fonts.find((font) => font.key !== current && font.stack.split(',')[0].trim() !== '')!;
    const adminFont = await fontOf(page, 'body');

    const requests: string[] = [];
    page.on('request', (request) => request.url().includes('/admin/settings/design') && requests.push(request.url()));

    await labelledField(page, 'Heading font')
        .getByRole('button', { name: /^Heading font/ })
        .click();
    await page.locator('[role="option"]:visible').filter({ hasText: next.label }).first().click();

    const family = next.stack.split(',')[0].replace(/['"]/g, '').trim();
    await expect
        .poll(async () => await previewHeading(page).evaluate((h) => getComputedStyle(h).fontFamily))
        .toContain(family);
    expect(await fontOf(page, 'body')).toBe(adminFont);
    expect(requests).toEqual([]);

    expect(errors).toEqual([]);
});

test('the dark palette can be previewed only while dark mode is on', async ({ page }) => {
    const errors = collectErrors(page, [/fonts\.googleapis\.com|ERR_FAILED/]);
    await openDesign(page);

    const darkMode = page.getByRole('switch', { name: 'Dark mode' });
    const darkPreview = page.getByRole('button', { name: 'Dark preview' });
    const lightPreview = page.getByRole('button', { name: 'Light preview' });
    const body = previewHeading(page).locator('xpath=ancestor::div[contains(@class, "pb-6")][1]');

    if ((await darkMode.getAttribute('aria-checked')) === 'true') {
        await darkMode.click();
    }
    await expect(darkPreview).toHaveCount(0);

    await darkMode.click();
    await expect(darkPreview).toBeVisible();
    const light = await body.evaluate((element) => getComputedStyle(element).backgroundColor);

    await darkPreview.click();
    await expect.poll(() => body.evaluate((element) => getComputedStyle(element).backgroundColor)).not.toBe(light);

    await lightPreview.click();
    await expect.poll(() => body.evaluate((element) => getComputedStyle(element).backgroundColor)).toBe(light);

    expect(errors).toEqual([]);
});
