import { expect, test } from '@playwright/test';
import {
    addBlock,
    blockCards,
    createContentType,
    pageProps,
    createPage,
    labelledField,
    publishPage,
    saveSettings,
    translatedField,
    uniqueTitle,
} from './support';

test('a new Hero block keeps its sizing and spacing under More options', async ({ page }) => {
    await createPage(page, uniqueTitle('Hero'));
    await addBlock(page, 'Hero');
    const card = blockCards(page).last();

    await expect(card.getByLabel('Heading size in pixels', { exact: true })).toBeHidden();
    await card.getByRole('button', { name: 'More options' }).click();
    await expect(card.getByLabel('Heading size in pixels', { exact: true })).toBeVisible();
    await expect(card.getByRole('switch', { name: 'No space below the hero' })).toBeVisible();
});

test('deleting a block moves the focus to the next one, then to Add block', async ({ page }) => {
    await createPage(page, uniqueTitle('Focus'));
    await addBlock(page, 'Divider');
    await addBlock(page, 'Spacer');

    for (const [name, next] of [
        ['Divider', blockCards(page).first().locator('button[aria-expanded]').first()],
        ['Spacer', page.getByRole('button', { name: 'Add block' })],
    ] as const) {
        await page.getByRole('button', { name: `Options for ${name}` }).click();
        await page.getByRole('menuitem', { name: 'Delete' }).click();
        await expect(next).toBeFocused();
    }

    await page.getByRole('button', { name: 'Undo' }).last().click();
    await expect(blockCards(page).first().locator('button[aria-expanded]').first()).toBeFocused();
});

test('a required field of a content type is marked before publishing', async ({ page }) => {
    const key = await createContentType(page, 'Lengths', [
        { key: 'length', type: 'number', label: 'Length', placement: 'main', required: true },
        { key: 'place', type: 'text', label: 'Place', placement: 'main' },
    ]);
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill('Fitting');
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    await expect(page.locator('main label').filter({ hasText: /^\s*Length/ })).toContainText('Required');
    await expect(page.locator('main label').filter({ hasText: /^\s*Place/ })).not.toContainText('Required');
});

test('a record date is picked from the calendar and cleared from the keyboard', async ({ page }) => {
    const key = await createContentType(page, 'Exhibitions', [
        { key: 'opens', type: 'date', label: 'Opens', placement: 'main' },
        { key: 'closes', type: 'date', label: 'Closes', placement: 'main', required: true },
    ]);
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill('Paper boats');
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    const record = new URL(page.url()).pathname.replace(/\/edit$/, '');
    const submit = page.locator('[data-editor-actions] [type="submit"]');
    const opens = page.getByRole('button', { name: /^Opens, / });
    const closes = page.getByRole('button', { name: /^Closes, / });
    for (const [field, day] of [
        [opens, '3'],
        [closes, '9'],
    ] as const) {
        await field.click();
        await page.getByLabel('Month', { exact: true }).selectOption('5');
        await page.getByLabel('Year', { exact: true }).selectOption('2027');
        await page.getByRole('button', { name: new RegExp(` May ${day}, 2027$`) }).click();
    }
    await saveSettings(page, record, submit);
    await page.reload();
    await expect(opens).toHaveAccessibleName('Opens, May 3, 2027');

    await opens.press('Delete');
    await closes.press('Delete');
    await expect(opens).toHaveAccessibleName('Opens, Select a date');
    await expect(closes).toHaveAccessibleName('Closes, May 9, 2027');
    await saveSettings(page, record, submit);
    await page.reload();
    await expect(opens).toHaveAccessibleName('Opens, Select a date');
    await expect(closes).toHaveAccessibleName('Closes, May 9, 2027');
});

test('a record date and time is picked, kept and cleared', async ({ page }) => {
    const key = await createContentType(page, 'Workshops', [
        { key: 'starts_at', type: 'datetime', label: 'Starts', placement: 'main' },
    ]);
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill('Wood carving');
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    const record = new URL(page.url()).pathname.replace(/\/edit$/, '');
    const submit = page.locator('[data-editor-actions] [type="submit"]');
    const day = page.getByRole('button', { name: /^Starts date, / });
    const time = page.getByRole('button', { name: /^Starts time, / });
    const saved = async () => {
        const props = (await pageProps(page)) as { form: { values: { starts_at: string | null } } };

        return props.form.values.starts_at;
    };
    await expect(time).toBeDisabled();

    await day.click();
    await page.getByLabel('Month', { exact: true }).selectOption('5');
    await page.getByLabel('Year', { exact: true }).selectOption('2027');
    await page.getByRole('button', { name: / May 3, 2027$/ }).click();
    await expect(time).toHaveAccessibleName('Starts time, 9:00 AM');
    await time.click();
    await page.getByRole('option', { name: '2:15 PM', exact: true }).click();
    await saveSettings(page, record, submit);
    await page.reload();
    await expect(day).toHaveAccessibleName('Starts date, May 3, 2027');
    await expect(time).toHaveAccessibleName('Starts time, 2:15 PM');
    expect(await saved()).toBe('2027-05-03T14:15');

    await day.press('Delete');
    await expect(time).toBeDisabled();
    await saveSettings(page, record, submit);
    expect(await saved()).toBeNull();
});

test('the keyboard adds a booking, starting at the first opening hour', async ({ page }) => {
    await page.goto('/admin/bookings');
    await expect(page.getByRole('button', { name: 'Add', exact: true })).toBeVisible();
    await page.keyboard.press('n');
    const dialog = page.getByRole('dialog', { name: 'Add booking' });
    await expect(dialog).toBeVisible();

    await labelledField(dialog, 'Time').getByRole('button').click();
    const list = page.getByRole('listbox').last();
    await expect(list.getByRole('option', { name: '9:00 AM', exact: true })).toBeInViewport();
    const above = await list.evaluate((element) => {
        const top = element.getBoundingClientRect().top;
        const first = [...element.querySelectorAll('[role="option"]')].find(
            (option) => option.getBoundingClientRect().bottom > top + 8,
        );

        return first?.textContent?.trim();
    });
    expect(above).toBe('9:00 AM');
});

test.describe('on a phone', () => {
    test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });

    test('a page preview opens at the width of a phone', async ({ page }) => {
        await createPage(page, uniqueTitle('Small preview'));
        await page.getByRole('button', { name: 'Preview', exact: true }).tap();
        await expect(page.locator('iframe[title="Page preview"]')).toBeVisible();
        await expect(page.getByRole('button', { name: 'Mobile', exact: true })).toHaveAttribute('data-active', 'true');
        await expect(page.locator('iframe[title="Page preview"]')).toBeInViewport({ ratio: 1 });
    });

    test('Design shows its preview from the save bar', async ({ page }) => {
        await page.route('https://fonts.googleapis.com/**', (route) => route.abort());
        await page.goto('/admin/settings/design');
        const preview = page.locator('iframe[title="Design preview"]');
        await expect(preview).toHaveCount(0);
        await expect(page.locator('[data-design-preview]')).toBeHidden();
        await page.getByRole('button', { name: 'Preview', exact: true }).tap();
        await expect(preview).toBeInViewport();
        await expect(preview.contentFrame().getByRole('banner')).toBeVisible();
    });

    test('the status in the bottom bar opens the status settings', async ({ page }) => {
        await createPage(page, uniqueTitle('Status'));
        await addBlock(page, 'Divider');
        const status = page.locator('[data-editor-actions]').getByRole('button', { name: 'Draft, change status' });
        const settings = page.locator('[data-status-section]').getByRole('region').getByRole('button');
        await expect(settings).toBeHidden();

        for (let times = 0; times < 2; times += 1) {
            await status.tap();
            await expect(settings).toBeInViewport({ ratio: 1 });
            await expect(page.locator('[data-status-section] button').first()).toBeFocused();
        }

        await settings.tap();
        await page.getByRole('option', { name: 'Scheduled' }).tap();
        await expect(page.getByText('Publish on')).toBeVisible();
    });

    test('no tooltip stays behind after a menu closes', async ({ page }) => {
        await createPage(page, uniqueTitle('Tooltip'));
        await addBlock(page, 'Divider');
        await page.getByRole('button', { name: 'Options for Divider' }).tap();
        await expect(page.getByRole('menu')).toBeVisible();
        await page.touchscreen.tap(20, 700);
        await expect(page.getByRole('menu')).toBeHidden();
        await page.waitForTimeout(500);
        await expect(page.getByRole('tooltip')).toHaveCount(0);
    });

    test('the dashboard trend lines stay below their labels', async ({ page }) => {
        await page.goto('/admin');
        const trends = page.locator('main [role="img"]');
        await expect(trends.first()).toBeVisible();
        const gaps = await trends.evaluateAll((lines) =>
            lines.map((line) => {
                const label = line.previousElementSibling?.lastElementChild;

                return line.getBoundingClientRect().top - (label?.getBoundingClientRect().bottom ?? 0);
            }),
        );
        for (const gap of gaps) {
            expect(gap).toBeGreaterThanOrEqual(0);
        }
    });
});

test('changing a field clears its own error and leaves the others', async ({ page }) => {
    const key = await createContentType(page, 'Furniture', [
        { key: 'material', type: 'text', label: 'Material', placement: 'main', required: true },
        { key: 'width', type: 'number', label: 'Width', placement: 'main', required: true },
    ]);
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill('Bench');
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    const errors = page.locator('main [data-field-error]');
    const publish = page.getByRole('button', { name: 'Publish', exact: true });
    await publish.click();
    await expect(errors).toHaveCount(2);

    await page.getByLabel('Material').fill('Oak');
    await expect(errors).toHaveCount(1);
    await expect(errors).toContainText('Width');
    await expect(page.getByLabel('Material')).not.toHaveAttribute('aria-invalid', 'true');

    await page.getByLabel('Material').fill('');
    await publish.click();
    await expect(errors).toHaveCount(2);

    await page.getByLabel('Material').fill('Oak');
    await page.getByLabel('Width').fill('120');
    await expect(errors).toHaveCount(0);
    await publish.click();
    await expect(page.getByRole('button', { name: 'Publish changes' })).toBeVisible();
});

test('an unfinished item is saved as a draft and says what is missing when published', async ({ page }) => {
    const key = await createContentType(page, 'Tables', [
        { key: 'material', type: 'text', label: 'Material', placement: 'main', required: true },
        { key: 'finish', type: 'text', label: 'Finish', placement: 'main' },
    ]);
    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill('Side table');
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    const record = new URL(page.url()).pathname.replace(/\/edit$/, '');
    const errors = page.locator('main [data-field-error]');
    await expect(page.getByLabel('Material')).toHaveAttribute('aria-required', 'true');
    await page.getByLabel('Finish').fill('Oiled');
    await saveSettings(page, record, page.getByRole('button', { name: 'Save draft' }));
    await expect(errors).toHaveCount(0);
    await page.reload();
    await expect(page.getByLabel('Finish')).toHaveValue('Oiled');

    await page.getByRole('button', { name: 'Publish', exact: true }).click();
    await expect(errors).toHaveText('Enter a value for Material.');
});

test('Publish changes stays quiet until something changes', async ({ page }) => {
    await createPage(page, uniqueTitle('Idle'));
    await publishPage(page);
    const publish = page.getByRole('button', { name: 'Publish changes', exact: true });
    const colour = () => publish.evaluate((button) => getComputedStyle(button).backgroundColor);
    const quiet = await colour();
    await publish.click();
    await expect(page.getByText('There are no changes to publish.')).toBeVisible();

    await translatedField(page, 'Title').getByRole('textbox').fill('Busy');
    await expect.poll(colour).not.toBe(quiet);
    await publish.click();
    await expect(page.getByText('Changes published.')).toBeVisible();
    await expect.poll(colour).toBe(quiet);
});

test('changing the title of a page clears its error', async ({ page }) => {
    await createPage(page, uniqueTitle('Heading'));
    const title = translatedField(page, 'Title').getByRole('textbox');
    const errors = page.locator('main [data-field-error]');

    await title.fill('');
    await page.getByRole('button', { name: 'Publish', exact: true }).click();
    await expect(errors.first()).toBeVisible();
    await title.fill('Heading again');
    await expect(errors).toHaveCount(0);
});
