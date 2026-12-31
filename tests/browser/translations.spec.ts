import { expect, test, type Page } from '@playwright/test';
import { addFrench, removeFrench } from './support';

const saved = (page: Page) =>
    page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().endsWith('/admin/settings/translations'),
    );

test('phrases are found by the original or by your own wording', async ({ page }) => {
    await page.goto('/admin/settings/translations');
    const phrases = page.locator('main textarea');
    const all = await phrases.count();
    const search = page.getByLabel('Search phrases');
    const onlyChanged = page.getByRole('switch', { name: 'Only show changed' });
    const original = (await page
        .locator('main label')
        .filter({ hasText: /^\w+ \w+$/ })
        .first()
        .textContent())!.trim();
    const phrase = page.getByLabel(original, { exact: true });

    await onlyChanged.click();
    await expect(page.getByText('Nothing changed yet')).toBeVisible();
    await onlyChanged.click();

    await search.fill(original.toUpperCase());
    await expect(phrase).toBeVisible();
    expect(await phrases.count()).toBeLessThan(all);
    let response = saved(page);
    await phrase.fill('Zébra crossing');
    await phrase.blur();
    expect((await response).status()).toBeLessThan(400);

    await page.reload();
    await search.fill('zebra');
    await expect(phrases).toHaveCount(1);
    await expect(phrase).toHaveValue('Zébra crossing');
    await search.fill('');
    await onlyChanged.click();
    await expect(phrases).toHaveCount(1);

    response = saved(page);
    await phrase.fill('');
    await expect(phrase).toBeVisible();
    await phrase.blur();
    expect((await response).status()).toBeLessThan(400);
    await page.getByRole('button', { name: 'Clear search and filters' }).click();
    await expect(phrases).toHaveCount(all);

    await search.fill('no such phrase');
    await expect(page.getByText('No phrases found')).toBeVisible();
});

test('a phrase stays in place while its translation is typed', async ({ page }) => {
    await addFrench(page);
    try {
        await page.goto('/admin/settings/translations');
        const language = page.getByRole('button', { name: /^Language/ });
        await language.click();
        await page.getByRole('option', { name: /French/ }).click();
        const july = page.getByLabel('July', { exact: true });
        await page.getByLabel('Search phrases').fill('July');
        await expect(july).toHaveAttribute('placeholder', 'juillet');
        await page.getByRole('switch', { name: 'Hide translated' }).click();
        await expect(july).toHaveCount(0);
        await page.getByLabel('Search phrases').fill('');

        const first = page.locator('main textarea').first();
        const id = await first.getAttribute('id');
        const typed = page.locator(`[id="${id}"]`);
        const response = saved(page);
        await first.click();
        await page.keyboard.type('Bonjour');
        await expect(typed).toHaveValue('Bonjour');
        await page.keyboard.press('Tab');
        expect((await response).request().postDataJSON()).toMatchObject({ value: 'Bonjour' });
        await expect(typed).toHaveCount(0);
    } finally {
        await removeFrench(page);
    }
});

test('a phrase says which code its wording has to keep', async ({ page }) => {
    await page.goto('/admin/settings/translations');
    await page.getByLabel('Search phrases').fill('Added :date');
    const phrase = page.getByLabel('Added :date', { exact: true });
    const field = page.locator('main div').filter({ has: phrase }).last().locator('..');

    await expect(field.getByText('Keep :date in your text.')).toBeVisible();
    await phrase.fill('Here since');
    await expect(field.getByText('Your text is missing :date.')).toBeVisible();
    await phrase.fill('Here since :date');
    await expect(field.getByText('Keep :date in your text.')).toBeVisible();
    await phrase.fill('');
    await phrase.blur();
});

test('phrases are folded into groups that show how many they hold', async ({ page }) => {
    await page.goto('/admin/settings/translations');
    const phrases = page.locator('main textarea');
    const groups = page.locator('main button[aria-expanded]').filter({ hasText: /\d+$/ });
    const second = groups.nth(1);
    const before = await phrases.count();

    await expect(groups.first()).toHaveAttribute('aria-expanded', 'true');
    await expect(second).toHaveAttribute('aria-expanded', 'false');
    await second.click();
    const count = Number((await second.textContent())!.match(/\d+$/)![0]);
    await expect(phrases).toHaveCount(before + count);
});
