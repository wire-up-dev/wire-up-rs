import { expect, test } from '@playwright/test';
import { collectErrors, createPage, pageProps, publishPage, translatedField, uniqueTitle } from './support';

test('losing the connection shows a message until it is back', async ({ page }) => {
    await page.goto('/admin/pages');
    const message = page.getByText('Connection lost');

    await page.context().setOffline(true);
    await expect(message).toBeVisible();
    await page.context().setOffline(false);
    await expect(page.getByText('The connection is back.')).toBeVisible();
    await expect(message).toBeHidden();
});

test('an unreachable site shows the message even when the device is online', async ({ page }) => {
    await createPage(page, uniqueTitle('Unreachable'));
    await page.route('**/*', (route) => route.abort('connectionrefused'));

    await translatedField(page, 'Title').getByRole('textbox').fill(uniqueTitle('Waiting'));
    await expect(page.getByText('Connection lost')).toBeVisible({ timeout: 10_000 });
    await page.unroute('**/*');
    await expect(page.getByText('The connection is back.')).toBeVisible({ timeout: 10_000 });
});

test('a save without a connection says so and can be tried again', async ({ page }) => {
    const errors = collectErrors(page, [/ERR_INTERNET_DISCONNECTED/]);
    await createPage(page, uniqueTitle('Offline'));
    const publish = page.getByRole('button', { name: 'Publish', exact: true });

    await page.context().setOffline(true);
    await publish.click();
    await expect(page.getByText('This didn’t go through')).toBeVisible();
    await expect(page.getByText('Connection lost')).toHaveCount(0);
    await expect(publish).toBeEnabled();

    await page.context().setOffline(false);
    await expect(page.getByText('You can try again now.')).toBeVisible();
    await publishPage(page);
    expect(errors).toEqual([]);
});

test('a save after signing out keeps the changes and leads to the sign-in page', async ({ page, context }) => {
    const title = uniqueTitle('Kept');
    await createPage(page, uniqueTitle('Expired'));
    const field = translatedField(page, 'Title').getByRole('textbox');
    await field.fill(title);

    await page.waitForLoadState('networkidle');
    const cookies = await context.cookies();
    await context.clearCookies();
    await page.getByRole('button', { name: 'Publish', exact: true }).click();

    const dialog = page.getByRole('dialog', { name: 'You’re signed out' });
    await expect(dialog).toBeVisible();
    await expect(page.locator('iframe')).toHaveCount(0);

    const opened = context.waitForEvent('page');
    await dialog.getByRole('link', { name: 'Sign in' }).click();
    const signIn = await opened;
    await expect(signIn).toHaveURL(/\/login$/);
    await signIn.close();

    await context.addCookies(cookies);
    await expect(dialog).toBeHidden();
    await expect(field).toHaveValue(title);
    await publishPage(page);
    await expect(field).toHaveValue(title);
});

test('following a link after signing out opens the sign-in page', async ({ page, context }) => {
    await page.goto('/admin/pages');
    await context.clearCookies();
    await page.getByRole('link', { name: 'Categories', exact: true }).click();

    await expect(page).toHaveURL(/\/login$/);
    await expect(page.getByLabel('Email address')).toBeVisible();
});

test('Enter in the title of a live page saves a draft', async ({ page }) => {
    const title = uniqueTitle('Live');
    await createPage(page, title);
    const address = await publishPage(page);
    const field = translatedField(page, 'Title').getByRole('textbox');

    await field.fill(`${title} changed`);
    const saved = page.waitForResponse((response) => response.url().endsWith('/draft'));
    await field.press('Enter');
    expect((await saved).status()).toBeLessThan(400);

    expect((await pageProps(page)).draft).toBeTruthy();
    expect(await (await page.request.get(address)).text()).not.toContain(`${title} changed`);
});

test('blocking time asks for a length and not for a customer', async ({ page }) => {
    await page.goto('/admin/bookings');
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Add booking' });

    await expect(dialog.getByLabel('Service')).toContainText('Block time without a customer');
    await expect(dialog.getByLabel('Length in minutes')).toBeVisible();
    await expect(dialog.getByLabel('Email')).toHaveCount(0);
    await expect(dialog.getByRole('button', { name: 'Block time' })).toBeVisible();
});

test.describe('on a phone', () => {
    test.use({ viewport: { width: 390, height: 844 } });

    test('the image picker takes the focus', async ({ page }) => {
        await page.goto('/admin/settings/identity');
        await page.getByRole('button', { name: 'Attach Image' }).first().click();
        const library = page.getByRole('dialog', { name: 'Media library' });
        await expect(library).toBeVisible();
        await expect(library.locator(':focus')).toHaveCount(1);

        await page.keyboard.press('Escape');
        await expect(library).toBeHidden();
    });
});

test('an error on the site while saving keeps the form and what was typed', async ({ page }) => {
    await page.goto('/admin/settings/general');
    const name = page.getByLabel('Communication email');
    await name.fill('typed@example.com');

    for (const [status, words] of [
        [500, 'Something went wrong on the site.'],
        [403, 'Your role doesn’t allow this.'],
    ] as const) {
        await page.route('**/admin/settings/general', (route) =>
            route.request().method() === 'PUT' ? route.fulfill({ status, body: 'Refused' }) : route.fallback(),
        );
        await page.getByRole('button', { name: 'Save', exact: true }).click();
        await expect(page.locator('[data-toasts]').getByText(words)).toBeVisible();
        await expect(name).toHaveValue('typed@example.com');
        await page.unroute('**/admin/settings/general');
    }
});
