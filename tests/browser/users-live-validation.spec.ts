import { expect, test, type Request } from '@playwright/test';
import { collectErrors } from './support';

test('the new user form shows an email error before it is submitted', async ({ page }) => {
    const errors = collectErrors(page, [/status of 422/]);
    const submitted: string[] = [];
    const isUserPost = (request: Request) => request.method() === 'POST' && request.url().endsWith('/admin/users');

    page.on('request', (request) => {
        if (isUserPost(request) && !request.headers()['precognition']) {
            submitted.push(request.url());
        }
    });

    await page.goto('/admin/users');
    await page.getByRole('button', { name: 'Add', exact: true }).click();

    const dialog = page.getByRole('dialog', { name: 'Add a new user' });
    const email = dialog.getByLabel('Email');

    const validation = page.waitForRequest(
        (request) => isUserPost(request) && request.headers()['precognition'] === 'true',
    );
    await email.fill('owner@browser.test');
    await email.blur();
    await validation;

    await expect(dialog.getByText('This email address is already in use.')).toBeVisible();
    await expect(email).toHaveAttribute('aria-invalid', 'true');
    await expect(dialog).toBeVisible();
    expect(submitted).toEqual([]);

    expect(errors).toEqual([]);
});
