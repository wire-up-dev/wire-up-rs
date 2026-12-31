import { expect, test, type Locator } from '@playwright/test';
import {
    addBlock,
    blockCards,
    collectErrors,
    createContentType,
    createPage,
    pageProps,
    publishPage,
    savePage,
    storedBlocks,
    translatedField,
    uniqueTitle,
} from './support';

test('a dialog starts in its first field and Enter submits it', async ({ page }) => {
    const title = uniqueTitle('Typed');
    await page.goto('/admin/pages');
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    await expect(page.getByRole('dialog').getByLabel('Title')).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByText('Enter a title.')).toBeVisible();
    await page.keyboard.type(title);
    await expect(page.getByText('Enter a title.')).toBeHidden();
    await page.keyboard.press('Enter');

    await expect(page).toHaveURL(/\/admin\/pages\/\d+\/edit/);
    await expect(translatedField(page, 'Title').getByRole('textbox')).toHaveValue(title);
});

test('Enter saves a draft and only Publish makes it live', async ({ page }) => {
    const errors = collectErrors(page);
    await createPage(page, uniqueTitle('Quiet'));

    await translatedField(page, 'Title').getByRole('textbox').press('Enter');
    await expect(page.getByText('Draft saved. Visitors can’t see it yet.')).toBeVisible();
    expect((await pageProps(page)).live).toBeFalsy();

    const address = await publishPage(page);
    await expect(page.getByText('Published.', { exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Publish changes' })).toBeVisible();
    expect((await page.request.get(address)).status()).toBe(200);
    expect(errors).toEqual([]);
});

test('a failed save opens the closed section and focuses the field', async ({ page }) => {
    await createPage(page, uniqueTitle('Broken'));
    await page.getByRole('button', { name: 'SEO settings' }).click();
    const address = translatedField(page, 'Web address').getByRole('textbox');
    await address.fill('My New Café');
    await expect(address).toHaveValue('my-new-cafe');
    await address.fill('');
    await page.getByRole('button', { name: 'SEO settings' }).click();
    await expect(address).toBeHidden();

    await page.keyboard.press('ControlOrMeta+s');
    await expect(address).toBeFocused();
    await expect(address).toHaveAttribute('aria-invalid', 'true');
});

test('blocks move without dragging', async ({ page }) => {
    await createPage(page, uniqueTitle('Moving'));
    await addBlock(page, 'Rich text');
    await addBlock(page, 'Spacer');
    await savePage(page);
    const before = (await storedBlocks(page)).map((block) => block.type);

    await blockCards(page)
        .nth(0)
        .getByRole('button', { name: /^Options/ })
        .click();
    await page.getByRole('menuitem', { name: 'Move down' }).click();
    await expect(page.getByText(/^Rich text moved to 2 of 2\.$/)).toBeAttached();
    await savePage(page);

    expect((await storedBlocks(page)).map((block) => block.type)).toEqual(before.reverse());
});

test('opening a content type does not count as a change', async ({ page }) => {
    const key = await createContentType(page, 'Opened');
    await page.goto('/admin/settings/content-types');
    await page.getByRole('button', { name: 'Opened', exact: true }).last().click();
    await expect(page.locator(`input[value="${key}"], input`).first()).toBeVisible();

    let asked = false;
    page.on('dialog', (dialog) => {
        asked = true;
        void dialog.accept();
    });
    await page.getByRole('link', { name: 'Pages', exact: true }).click();
    await expect(page).toHaveURL(/\/admin\/pages$/);
    expect(asked).toBe(false);
});

test.describe('on a phone', () => {
    test.use({ viewport: { width: 390, height: 844 } });

    test('a list shows the status and the media library keeps its buttons on screen', async ({ page }) => {
        const title = uniqueTitle('Pocket');
        await createPage(page, title);
        await expect(page.getByRole('button', { name: 'Publish', exact: true })).toBeInViewport();

        await page.goto('/admin/pages');
        const row = page.getByRole('row').filter({ hasText: title });
        await expect(row.locator('[data-row-details]')).toContainText('Draft');
        const width = await page.evaluate(() => document.documentElement.scrollWidth);
        expect(width).toBeLessThanOrEqual(390);

        await page.locator('header').getByRole('button').first().click();
        await page.getByRole('button', { name: 'Media', exact: true }).click();
        const library = page.getByRole('dialog', { name: 'Media library' });
        await expect(library.getByRole('button', { name: 'Close' })).toBeInViewport();
    });

    test('Export stays beside the search', async ({ page }) => {
        const key = await createContentType(page, 'Exportable');

        for (const path of ['inbox', 'orders', `records/${key}`]) {
            await page.goto(`/admin/${path}`);
            const top = async (locator: Locator) => Math.round((await locator.boundingBox())!.y);
            const button = page.getByRole('button', { name: 'Export', exact: true });
            const search = page.getByRole('textbox', { name: /^Search / });
            await expect(button).toBeVisible();
            expect(await top(button)).toBe(await top(search));
            expect((await search.boundingBox())!.width).toBeGreaterThan(120);
        }
    });
});

test.describe('on the narrowest phones', () => {
    test.use({ viewport: { width: 320, height: 640 } });

    test('a delete dialog and the opening hours fit the screen', async ({ page }) => {
        const title = uniqueTitle('Slim');
        await createPage(page, title);
        await page.goto('/admin/pages');
        await page.getByRole('row').filter({ hasText: title }).getByRole('button').last().click();
        await page.getByRole('menuitem', { name: 'Delete' }).click();
        await expect(page.getByRole('dialog', { name: 'Delete page' })).toBeInViewport({ ratio: 1 });

        await page.goto('/admin/settings/bookings');
        const start = page.getByRole('button', { name: /^Monday, start/ });
        if (!(await start.isVisible())) {
            await page.locator('[data-weekday="1"]').getByRole('button', { name: /hours/ }).click();
        }
        await expect(start).toBeInViewport({ ratio: 1 });
        await expect(page.getByRole('button', { name: /^Monday, end/ })).toBeInViewport({ ratio: 1 });
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
        expect(await start.locator('.truncate').evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(
            true,
        );
    });
});

test('an optional date is readable in a narrow window', async ({ page }) => {
    const key = await createContentType(page, 'Narrow', [
        { key: 'day', type: 'date', label: 'Day', placement: 'main' },
        { key: 'other', type: 'date', label: 'Other', placement: 'main' },
    ]);
    await page.setViewportSize({ width: 1024, height: 800 });
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill(uniqueTitle('Dated'));
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    const picker = page.getByRole('button', { name: /^Day, / });
    await picker.click();
    await page.locator('[data-reka-calendar-cell-trigger]:not([data-outside-view])').getByText('28').click();
    const shown = picker.getByText(/28, \d{4}$/);
    await expect(shown).toBeVisible();
    expect((await picker.boundingBox())!.width).toBeLessThan(200);
    expect(await shown.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
    await expect(picker.getByLabel('Clear date')).toBeVisible();
});

test('a photo keeps its name clear of its buttons in a narrow window', async ({ page }) => {
    const key = await createContentType(page, 'Pictured', [
        { key: 'photo', type: 'photo', label: 'Photo', placement: 'main' },
    ]);
    await page.setViewportSize({ width: 1024, height: 800 });
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill(uniqueTitle('Framed'));
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    const photo = {
        id: 1,
        type: 'image',
        filename: 'walnut-desk-lamp.jpg',
        mime_type: 'image/jpeg',
        width: 1200,
        height: 900,
        is_private: false,
        url: '/',
        icon: 'photo',
        crop: {},
        metadata: {},
    };
    await page.route('**/edit', async (route) => {
        const response = await route.fetch();
        const body = (await response.text()).replace(
            /("photo":\{"\w+":)\[\]/,
            (_, start: string) => `${start}[${JSON.stringify(photo)}]`,
        );
        await route.fulfill({ response, body });
    });
    await page.reload();

    const name = (await page.getByTitle('walnut-desk-lamp.jpg').boundingBox())!;
    const size = (await page.getByText('Original: 1200 × 900').boundingBox())!;
    expect(size.height).toBeLessThan(24);

    for (const button of ['Change', 'Crop', 'Remove']) {
        const box = (await page.getByRole('button', { name: `${button} walnut-desk-lamp.jpg` }).boundingBox())!;
        const beside = box.x >= Math.max(name.x + name.width, size.x + size.width);
        const below = box.y >= size.y + size.height;
        expect(beside || below).toBe(true);
    }

    const save = page.getByRole('button', { name: 'Save draft', exact: true });
    const room = await save.evaluate((element) => {
        const text = document.createRange();
        text.selectNodeContents(element);

        return text.getBoundingClientRect().left - element.getBoundingClientRect().left;
    });
    expect(room).toBeGreaterThan(8);
});

test('the password for the recovery codes is not kept after it is used', async ({ page }) => {
    const enabled = (text: string) =>
        text.replace(
            /"two_factor":\{[^}]*\}/,
            '"two_factor":{"confirmed":true,"awaiting":false,"qr_code":null,"setup_key":null,"recovery_codes":[]}',
        );
    let data = '';
    await page.route('**/admin/account/security', async (route) => {
        const response = await route.fetch();
        const body = enabled(await response.text());
        data = body.match(/<script data-page="app" type="application\/json">([\s\S]*?)<\/script>/)![1];
        await route.fulfill({ response, body });
    });
    await page.route('**/account/two-factor/recovery-codes', (route) =>
        route.fulfill({ body: data, contentType: 'application/json', headers: { 'X-Inertia': 'true' } }),
    );
    await page.goto('/admin/account/security');

    const dialog = page.getByRole('dialog', { name: 'Show recovery codes' });
    const password = dialog.getByLabel('Password', { exact: true });
    await page.getByRole('button', { name: 'Show recovery codes' }).click();
    await password.fill('not-a-real-password');
    await dialog.getByRole('button', { name: 'Show codes' }).click();
    await expect(dialog).toBeHidden();

    await page.getByRole('button', { name: 'Show recovery codes' }).click();
    await expect(password).toHaveValue('');
});
