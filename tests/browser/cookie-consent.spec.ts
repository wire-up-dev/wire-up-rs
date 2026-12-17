import { expect, test, type Page } from '@playwright/test';
import { collectErrors, createPage, publishPage, saveSettings, uniqueTitle } from './support';

type Flags = { __consentRan?: boolean; __consentHead?: boolean };

const ranBody = (page: Page) => page.evaluate(() => (window as unknown as Flags).__consentRan === true);
const ranHead = (page: Page) => page.evaluate(() => (window as unknown as Flags).__consentHead === true);

test.describe.serial('cookie consent', () => {
    let path = '';

    test('the owner turns on consent, adds custom code and publishes a page', async ({ page }) => {
        const errors = collectErrors(page);

        await page.goto('/admin/settings/integrations');
        await page.getByRole('button', { name: 'Add head code' }).click();
        const head = page.getByRole('dialog', { name: 'Custom head code' });
        await head.getByRole('textbox').fill('<script>window.__consentHead = true;</script>');
        await head.getByRole('button', { name: 'Done' }).click();
        await expect(head).toBeHidden();

        await page.getByRole('button', { name: 'Add body code' }).click();
        const body = page.getByRole('dialog', { name: 'Custom body code' });
        await body.getByRole('textbox').fill('<script>window.__consentRan = true;</script>');
        await body.getByRole('button', { name: 'Done' }).click();
        await expect(body).toBeHidden();

        const customCode = page.locator('form').filter({ has: page.getByText('Custom code', { exact: true }) });
        await saveSettings(
            page,
            '/admin/settings/custom-code',
            customCode.getByRole('button', { name: 'Update', exact: true }),
        );

        await page.goto('/admin/settings/cookie-consent');
        const toggle = page.getByRole('switch', { name: 'Ask visitors before loading analytics' });
        if ((await toggle.getAttribute('aria-checked')) !== 'true') {
            await toggle.click();
        }
        await expect(toggle).toHaveAttribute('aria-checked', 'true');
        await saveSettings(page, '/admin/settings/cookie-consent');

        await createPage(page, uniqueTitle('Consent page'));
        path = await publishPage(page);

        expect(errors).toEqual([]);
    });

    test.describe('as a visitor', () => {
        test.use({ storageState: { cookies: [], origins: [] } });

        test('custom code waits for Accept and the choice is remembered', async ({ page }) => {
            const errors = collectErrors(page);
            const banner = page.getByRole('region', { name: 'Cookie consent' });

            await page.goto(path);
            await expect(banner).toBeVisible();
            expect(await ranBody(page)).toBe(false);
            expect(await ranHead(page)).toBe(false);

            await banner.getByRole('button', { name: 'Accept' }).click();
            await expect(banner).toBeHidden();
            await expect.poll(() => ranBody(page)).toBe(true);
            await expect.poll(() => ranHead(page)).toBe(true);

            await page.reload();
            await expect(page.locator('[data-cookie-consent]')).toBeHidden();
            await expect.poll(() => ranBody(page)).toBe(true);
            await expect.poll(() => ranHead(page)).toBe(true);

            expect(errors).toEqual([]);
        });

        test('Decline keeps custom code out', async ({ page }) => {
            const errors = collectErrors(page);
            const banner = page.getByRole('region', { name: 'Cookie consent' });

            await page.goto(path);
            await expect(banner).toBeVisible();

            await banner.getByRole('button', { name: 'Decline' }).click();
            await expect(banner).toBeHidden();
            expect(await ranBody(page)).toBe(false);
            expect(await ranHead(page)).toBe(false);

            await page.reload();
            await expect(page.locator('[data-cookie-consent]')).toBeHidden();
            expect(await ranBody(page)).toBe(false);
            expect(await ranHead(page)).toBe(false);

            expect(errors).toEqual([]);
        });

        test('the footer link reopens the banner so the choice can be changed', async ({ page }) => {
            const errors = collectErrors(page);
            const banner = page.getByRole('region', { name: 'Cookie consent' });

            await page.goto(path);
            await banner.getByRole('button', { name: 'Accept' }).click();
            await expect(banner).toBeHidden();
            await expect.poll(() => ranBody(page)).toBe(true);

            await page.getByRole('button', { name: 'Cookie settings' }).click();
            await expect(banner).toBeVisible();

            await Promise.all([page.waitForEvent('load'), banner.getByRole('button', { name: 'Decline' }).click()]);
            await expect(page.locator('[data-cookie-consent]')).toBeHidden();
            expect(await ranBody(page)).toBe(false);
            expect(await ranHead(page)).toBe(false);

            expect(errors).toEqual([]);
        });
    });
});
