import { expect, test, type Locator, type Page } from '@playwright/test';
import {
    addBlock,
    addFrench,
    blockCards,
    collectErrors,
    createContentType,
    createPage,
    pageProps,
    publishPage,
    removeFrench,
    savePage,
    translatedField,
    uniqueTitle,
} from './support';

const french = (page: Page) => page.locator('[data-language="fr"]');
const nextMissing = (page: Page) => french(page).getByRole('button', { name: /missing in French/ });
const editor = (field: Locator) => field.locator('[contenteditable="true"], input, textarea').first();

test('the page editor counts missing translations and goes through them', async ({ page }) => {
    const errors = collectErrors(page);
    await addFrench(page);

    try {
        await createPage(page, uniqueTitle('Translate me'));
        await addBlock(page, 'Accordion');
        const card = blockCards(page).first();
        await editor(translatedField(card, 'Heading')).fill('Questions');
        await card.getByRole('button', { name: 'Add item' }).click();
        const item = card.locator('[data-item-toggle]').first();

        if ((await item.getAttribute('aria-expanded')) === 'false') {
            await item.click();
        }

        await editor(translatedField(card, 'Title')).fill('How long does it take?');
        await item.click();
        await savePage(page);
        await page.reload();

        await page.getByRole('button', { name: /^Languages/ }).click();
        await expect(nextMissing(page)).toHaveText('3 texts missing');
        await expect(page.locator('[data-language="en"] button:not([role="checkbox"])')).toHaveCount(0);

        await nextMissing(page).click();
        const title = editor(translatedField(page, 'Title').first());
        await expect(title).toBeFocused();
        await expect(title).toHaveValue('');
        await title.fill('Traduisez-moi');
        await expect(nextMissing(page)).toHaveText('2 texts missing');

        await nextMissing(page).click();
        const heading = editor(translatedField(card, 'Heading'));
        await expect(heading).toBeFocused();
        await expect(heading).toBeInViewport();

        await nextMissing(page).click();
        const question = editor(translatedField(card, 'Title'));
        await expect(question).toBeFocused();
        await question.fill('Combien de temps ?');
        await expect(nextMissing(page)).toHaveText('1 text missing');

        await nextMissing(page).click();
        await expect(heading).toBeFocused();
        await heading.fill('Vos questions');
        await expect(nextMissing(page)).toHaveCount(0);
        await expect(french(page)).toContainText('Translated');

        await savePage(page);
        expect(errors).toEqual([]);
    } finally {
        await removeFrench(page);
    }
});

test('texts of options that are off are not counted', async ({ page }) => {
    await addFrench(page);

    try {
        await createPage(page, uniqueTitle('Hidden texts'));
        await addBlock(page, 'Contact form');
        const card = blockCards(page).first();
        const reply = card.getByRole('switch', { name: 'Send an automatic reply' });
        await page.getByRole('button', { name: /^Languages/ }).click();
        const before = Number.parseInt((await nextMissing(page).textContent())!, 10);

        await reply.click();
        await editor(translatedField(card, 'Reply subject')).fill('Thank you');
        await expect(nextMissing(page)).toHaveText(`${before + 1} texts missing`);
        await reply.click();
        await expect(nextMissing(page)).toHaveText(before === 1 ? '1 text missing' : `${before} texts missing`);
        await savePage(page);
    } finally {
        await removeFrench(page);
    }
});

test('the record editor counts translated fields and opens the SEO settings', async ({ page }) => {
    await addFrench(page);

    try {
        const key = await createContentType(page, 'Guides', [
            { key: 'subtitle', type: 'text', label: 'Subtitle', placement: 'main', translatable: true },
        ]);
        await page.goto(`/admin/records/${key}`);
        await page.getByRole('button', { name: 'Add', exact: true }).click();
        const add = page.getByRole('dialog', { name: /^Add a new/ });
        await add.getByLabel('Title').fill(uniqueTitle('Guide'));
        await add.getByRole('button', { name: 'Create' }).click();
        await expect(page).toHaveURL(/\/edit$/);

        await editor(translatedField(page, 'Subtitle')).fill('Read this first');
        await page.getByRole('button', { name: 'SEO settings' }).click();
        await editor(translatedField(page, 'Description')).fill('A short guide');
        await page.getByRole('button', { name: 'SEO settings' }).click();
        await page.getByRole('button', { name: /^Languages/ }).click();
        await expect(nextMissing(page)).toHaveText('3 texts missing');

        await nextMissing(page).click();
        await expect(editor(translatedField(page, 'Title'))).toBeFocused();
        await nextMissing(page).click();
        await expect(editor(translatedField(page, 'Subtitle'))).toBeFocused();
        await nextMissing(page).click();
        await expect(editor(translatedField(page, 'Description'))).toBeFocused();
        await page.locator('[data-editor-actions] [type="submit"]').click();
        await expect(page.getByText(/^(Draft s|S|.* s)aved/).first()).toBeVisible();
    } finally {
        page.on('dialog', (dialog) => dialog.accept());
        await removeFrench(page);
    }
});

test('publishing a translation that is turned off says so and can turn it on', async ({ page }) => {
    await addFrench(page);

    try {
        await createPage(page, uniqueTitle('Hidden'));
        await addBlock(page, 'Rich text');
        await page.getByRole('button', { name: /^Languages/ }).click();
        await nextMissing(page).click();
        await editor(translatedField(page, 'Title').first()).fill(uniqueTitle('Cachée'));
        await publishPage(page);

        const message = page.locator('[data-toasts]').getByText(/^French.* is turned off/);
        await expect(message).toBeVisible();
        await expect(french(page)).toContainText('Translated, turned off');
        const saved = page.waitForResponse((received) => received.request().method() === 'PUT');
        await page.getByRole('button', { name: /^Turn on French/ }).click();
        expect((await saved).status()).toBeLessThan(400);

        await expect(message).toHaveCount(0);
        await expect(french(page).getByRole('checkbox')).toBeChecked();
        await page.reload();
        expect((await pageProps(page)).form).toMatchObject({ published_locales: ['en', 'fr'] });
    } finally {
        page.on('dialog', (dialog) => dialog.accept());
        await removeFrench(page);
    }
});
