import { expect, test, type FrameLocator, type Page } from '@playwright/test';
import { collectErrors } from './support';

async function openDesign(page: Page): Promise<FrameLocator> {
    await page.route('https://fonts.googleapis.com/**', (route) => route.abort());
    await page.route('https://fonts.gstatic.com/**', (route) => route.abort());
    await page.goto('/admin/settings/design');
    await showPage(page, 'Sample page');

    return shownFrame(page);
}

async function showPage(page: Page, name: string): Promise<void> {
    const picker = page.getByRole('button', { name: 'Page to preview' });
    if ((await picker.textContent())?.trim() !== name) {
        await picker.click();
        await page.locator('[role="option"]:visible').filter({ hasText: name }).click();
    }
}

const shownFrame = (page: Page): FrameLocator => page.frameLocator('[data-design-preview] iframe[data-ready="true"]');
const offline = [/fonts\.(googleapis|gstatic)\.com|ERR_FAILED/];
const background = (frame: FrameLocator) =>
    frame.locator('body').evaluate((body) => getComputedStyle(body).backgroundColor);

async function choose(page: Page, field: string, option: string): Promise<void> {
    await page
        .getByRole('button', { name: new RegExp(`^${field}`) })
        .first()
        .click();
    await page.locator('[role="option"]:visible').filter({ hasText: option }).first().click();
}

test('an unsaved change shows in the preview, keeps its scroll position and leaves the site alone', async ({
    page,
}) => {
    const errors = collectErrors(page, offline);
    const frame = await openDesign(page);
    await page.getByRole('button', { name: 'Phone', exact: true }).click();
    await expect(frame.getByRole('heading', { name: 'A large heading' })).toBeVisible();

    const size = () =>
        frame
            .getByRole('heading', { name: 'A large heading' })
            .evaluate((heading) => parseFloat(getComputedStyle(heading).fontSize));
    const before = await size();
    const site = await (await page.request.get('/login')).text();
    const scrolled = () => frame.locator('html').evaluate(() => Math.round(window.scrollY));
    await frame.locator('html').evaluate(() => window.scrollTo({ top: 200, behavior: 'instant' }));
    expect(await scrolled()).toBe(200);

    await choose(page, 'Heading size', 'Xl');

    await expect.poll(size).toBeGreaterThan(before);
    expect(await scrolled()).toBe(200);
    await expect(page.locator('[data-design-preview] iframe')).toHaveCount(1);
    const styles = (html: string) => html.match(/<style>:root[\s\S]*?<\/style>/)?.[0];
    expect(styles(await (await page.request.get('/login')).text())).toBe(styles(site));

    expect(errors).toEqual([]);
});

test('links and forms in the preview do nothing', async ({ page }) => {
    const frame = await openDesign(page);
    const requests: string[] = [];
    await expect(frame.getByRole('link', { name: 'Main button' })).toBeVisible();
    page.on('request', (request) => request.frame() !== page.mainFrame() && requests.push(request.url()));

    await frame.getByRole('link', { name: 'Main button' }).click();
    await frame.locator('input[type="email"]').fill('someone@example.com');
    await frame.locator('form[data-site-form] button[type="submit"]').click();
    await page.waitForTimeout(500);

    await expect(frame.getByRole('heading', { name: 'A large heading' })).toBeVisible();
    expect(requests).toEqual([]);
});

test('the dark palette can be previewed only while dark mode is on', async ({ page }) => {
    const errors = collectErrors(page, offline);
    const frame = await openDesign(page);
    const darkMode = page.getByRole('switch', { name: 'Dark mode' });
    const darkPreview = page.getByRole('button', { name: 'Dark preview' });

    if ((await darkMode.getAttribute('aria-checked')) === 'true') {
        await darkMode.click();
    }
    await expect(darkPreview).toHaveCount(0);

    await darkMode.click();
    await expect(darkPreview).toBeVisible();
    const light = await background(frame);

    await darkPreview.click();
    await expect.poll(() => background(frame)).not.toBe(light);

    await page.getByRole('button', { name: 'Light preview' }).click();
    await expect.poll(() => background(frame)).toBe(light);

    expect(errors).toEqual([]);
});

test('the preview changes page and width, and opens at full size', async ({ page }) => {
    const frame = await openDesign(page);
    await expect(frame.getByRole('heading', { name: 'A large heading' })).toBeVisible();
    const width = () => frame.locator('html').evaluate(() => window.innerWidth);
    expect(await width()).toBe(1280);

    await page.getByRole('button', { name: 'Phone', exact: true }).click();
    await expect.poll(width).toBe(375);

    await showPage(page, 'Sign-in page');
    await expect(frame.getByRole('button', { name: 'Log in' })).toBeVisible();

    await page.getByRole('button', { name: 'Full size' }).click();
    const full = page.frameLocator('iframe[title="Design preview"]');
    await expect(full.getByRole('button', { name: 'Log in' })).toBeVisible();
    await page.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(page.locator('iframe[title="Design preview"]')).toHaveCount(0);
});
