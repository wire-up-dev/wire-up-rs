import { expect, test, type Page } from '@playwright/test';
import { createContentType, createPage, pageProps, uniqueTitle } from './support';

const messages = (page: Page) => page.locator('[data-toasts] > *');

test('Enter in the search box opens the first result, also when typed fast', async ({ page }) => {
    const title = uniqueTitle('Oak shelf');
    await createPage(page, title);
    await page.goto('/admin');
    const dialog = page.getByRole('dialog', { name: 'Search' });

    await page.keyboard.press('ControlOrMeta+k');
    await expect(dialog.getByRole('option').first()).toBeVisible();
    await page.keyboard.type(title);
    await expect(dialog.getByRole('option', { name: title })).toHaveAttribute('data-highlighted', '');
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(/\/admin\/pages\/\d+\/edit$/);

    await page.goto('/admin');
    await page.keyboard.press('ControlOrMeta+k');
    await expect(dialog.getByRole('option').first()).toBeVisible();
    await page.keyboard.insertText(title);
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(/\/admin\/pages\/\d+\/edit$/);
    await expect(dialog).toBeHidden();
});

test('typing on after Enter keeps the search box open', async ({ page }) => {
    await page.goto('/admin');
    await page.keyboard.press('ControlOrMeta+k');
    const dialog = page.getByRole('dialog', { name: 'Search' });
    await expect(dialog.getByRole('option').first()).toBeVisible();
    await page.keyboard.insertText('pag');
    await page.keyboard.press('Enter');
    await page.keyboard.insertText('es');
    await expect(dialog.getByRole('option', { name: /^Pages/ }).first()).toBeVisible();
    await page.waitForTimeout(400);
    await expect(dialog).toBeVisible();
    await expect(page).toHaveURL(/\/admin$/);
});

test('disconnecting an integration asks first and says what stops', async ({ page }) => {
    const removed: string[] = [];
    await page.route('**/admin/settings/integrations/slack', async (route) => {
        removed.push(route.request().method());
        await route.continue();
    });
    await page.goto('/admin/settings/integrations');
    await page.getByRole('button', { name: 'Connect Slack' }).click();
    await page
        .getByLabel('Slack webhook URL')
        .fill(['https://hooks.slack.com', 'services', 'T000', 'B000', 'browser'].join('/'));
    await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
    const connected = page.getByRole('button', { name: 'Manage Slack' });
    await expect(connected).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(0);

    await connected.click();
    await expect(page.getByRole('dialog', { name: 'Slack', exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Disconnect' }).click();
    const question = page.getByRole('dialog', { name: 'Disconnect Slack?' });
    await expect(question).toContainText('You won’t get Slack messages about new form submissions.');
    await question.getByRole('button', { name: 'Cancel' }).click();
    await expect(question).toBeHidden();
    expect(removed).toEqual(['PUT']);
    await expect(page.getByRole('button', { name: 'Disconnect' })).toBeFocused();

    await page.getByRole('button', { name: 'Disconnect' }).click();
    await question.getByRole('button', { name: 'Disconnect' }).click();
    await expect(page.getByRole('button', { name: 'Connect Slack' })).toBeVisible();
    expect(removed).toEqual(['PUT', 'DELETE']);
});

test('closing a dialog opened from a menu returns to the button of that menu', async ({ page }) => {
    const title = uniqueTitle('Row menu');
    await createPage(page, title);
    await page.goto('/admin/pages');
    const actions = page.getByRole('button', { name: `Actions for ${title}` });

    for (const close of ['Escape', 'Cancel']) {
        await actions.focus();
        await page.keyboard.press('Enter');
        await page.getByRole('menuitem', { name: 'Delete' }).press('Enter');
        const dialog = page.getByRole('dialog');
        await expect(dialog).toBeVisible();
        await (close === 'Escape'
            ? page.keyboard.press('Escape')
            : dialog.getByRole('button', { name: 'Cancel' }).click());
        await expect(dialog).toBeHidden();
        await expect(actions).toBeFocused();
    }

    await actions.click();
    await page.getByRole('menuitem', { name: 'Delete' }).click();
    await page.keyboard.press('Escape');
    await expect(actions).toBeFocused();
});

test('a removed content field can be put back, and saving without it warns when records use it', async ({ page }) => {
    const key = await createContentType(page, 'Lamps', [
        { key: 'material', label: 'Material', type: 'text', placement: 'main' },
        { key: 'finish', label: 'Finish', type: 'text', placement: 'main' },
    ]);
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    await page.getByRole('dialog').getByLabel('Title').fill('Reading lamp');
    await page.getByRole('dialog').locator('[type="submit"]').click();
    await expect(page).toHaveURL(/\/edit$/);

    await page.goto('/admin/settings/content-types');
    await page.getByRole('button', { name: 'Settings for Lamps' }).last().click();
    const remove = page.getByRole('button', { name: 'Remove Material' });
    await remove.click();
    await expect(remove).toHaveCount(0);
    await expect(messages(page)).toContainText('Material removed.');
    await messages(page).getByRole('button', { name: 'Undo' }).click();
    await expect(remove).toBeVisible();

    const fields = async () => {
        const { types } = (await pageProps(page)) as { types: { key: string; fields: { label: string }[] }[] };

        return types.find((type) => type.key === key)!.fields.map((field) => field.label);
    };
    await remove.click();
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    const question = page.getByRole('dialog', { name: 'Remove this field?' });
    await expect(question).toContainText('Lamps has 1 record. Anything saved in Material will be lost.');
    await question.getByRole('button', { name: 'Cancel' }).click();
    expect(await fields()).toEqual(['Material', 'Finish']);

    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(question).toBeVisible();
    await messages(page).getByRole('button', { name: 'Undo' }).click();
    await expect(question).toBeHidden();
    await expect(remove).toBeVisible();
    await remove.click();

    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await question.getByRole('button', { name: 'Remove and save' }).click();
    await expect(question).toBeHidden();
    await expect.poll(fields).toEqual(['Finish']);
});

test('disabling a user says so and can be undone', async ({ page }) => {
    const email = `${uniqueTitle('locked')
        .toLowerCase()
        .replaceAll(/[^a-z0-9]+/g, '-')}@example.com`;
    await page.goto('/admin/users');
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Name').fill('Lockable');
    await dialog.getByLabel('Email').fill(email);
    await dialog.locator('[type="submit"]').click();
    await expect(dialog).toBeHidden();

    await page.goto(`/admin/users?q=${encodeURIComponent(email)}&status=active`);
    const row = page.getByRole('row', { name: email });
    await row.getByRole('button', { name: 'Actions for Lockable' }).click();
    await page.getByRole('menuitem', { name: 'Disable' }).click();
    await expect(messages(page)).toContainText('Lockable can no longer sign in.');
    await expect(row).toHaveCount(0);

    await messages(page).getByRole('button', { name: 'Undo' }).click();
    await expect(messages(page).last()).toContainText('Lockable can sign in again.');
    await expect(row).toBeVisible();
    await expect(messages(page).getByRole('button', { name: 'Undo' })).toHaveCount(0);
});

for (const width of [1280, 390]) {
    test(`the focused item is never hidden under the top bar at ${width}px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 700 });
        await page.goto('/admin/help');
        await page.locator('main button').last().focus();

        const hidden: string[] = [];
        let inside = 0;
        for (let step = 0; step < 40; step++) {
            await page.keyboard.press('Shift+Tab');
            const found = await page.evaluate(() => {
                const item = document.activeElement as HTMLElement;
                const box = item.getBoundingClientRect();

                return {
                    inside: item.closest('main') !== null,
                    covered:
                        box.height > 0 &&
                        box.bottom <= document.querySelector('header')!.getBoundingClientRect().bottom,
                    name: item.getAttribute('aria-label') ?? item.textContent!.trim().slice(0, 40),
                };
            });
            if (!found.inside) {
                break;
            }
            inside++;
            if (found.covered) {
                hidden.push(found.name);
            }
        }

        expect(inside).toBeGreaterThan(5);
        expect(hidden).toEqual([]);
    });
}
