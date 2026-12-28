import { expect, test } from '@playwright/test';
import { collectErrors } from './support';

test('closing an integration window without saving leaves nothing unsaved, but unsaved custom code warns', async ({
    page,
}) => {
    const errors = collectErrors(page);
    const dialogs: string[] = [];
    page.on('dialog', async (dialog) => {
        dialogs.push(dialog.message());
        await dialog.dismiss();
    });

    await page.goto('/admin/settings/integrations');
    await page.getByRole('button', { name: 'Connect' }).first().click();
    const window = page.getByRole('dialog');
    await window.getByRole('textbox').first().fill('typed-but-not-saved');
    await page.keyboard.press('Escape');
    await expect(window).toBeHidden();

    await page.getByRole('link', { name: 'Dashboard', exact: true }).click();
    await expect(page).toHaveURL(/\/admin$/);
    expect(dialogs).toEqual([]);

    await page.goto('/admin/settings/integrations');
    await page.getByRole('button', { name: /^(Add|Edit) head code$/ }).click();
    await page.getByRole('dialog').getByRole('textbox').fill('<script>window.unsaved = true</script>');
    await page.getByRole('button', { name: 'Done' }).click();

    await page.getByRole('link', { name: 'Dashboard', exact: true }).click();
    expect(dialogs).toEqual(['You have unsaved changes. Leave anyway?']);
    await expect(page).toHaveURL(/\/admin\/settings\/integrations$/);

    page.removeAllListeners('dialog');
    page.on('dialog', (dialog) => dialog.accept());
    expect(errors).toEqual([]);
});

test('the email form says what each provider needs', async ({ page }) => {
    await page.goto('/admin/settings/integrations');
    const heading = page.getByRole('heading', { name: 'Email', exact: true });
    await heading.locator('xpath=ancestor::div[.//button][1]').getByRole('button').click();
    const form = page.getByRole('dialog');
    const provider = form.getByLabel('Provider');
    const hint = form.locator('[data-provider-hint]');

    await provider.selectOption('gmail');
    await expect(form.getByLabel('App password')).toBeVisible();
    await expect(hint.getByRole('link', { name: 'create an app password' })).toHaveAttribute(
        'href',
        'https://myaccount.google.com/apppasswords',
    );

    await provider.selectOption('resend');
    await expect(form.getByLabel('API key')).toBeVisible();
    await expect(form.getByLabel('Username')).toHaveValue('resend');

    await provider.selectOption('custom');
    await expect(hint).toBeHidden();
    await expect(form.getByLabel('Password or API key')).toBeVisible();
});
