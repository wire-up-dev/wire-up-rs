import { expect, test, type Locator, type Page } from '@playwright/test';
import { addBlock, blockCards, createPage, publishPage, translatedField, uniqueTitle } from './support';

const messages = (page: Page) => page.locator('[data-toasts] > *');

async function removeBlock(page: Page): Promise<void> {
    await blockCards(page).last().getByRole('button', { name: 'Options for Divider' }).click();
    await page.getByRole('menuitem', { name: 'Delete' }).click();
}

test('an error stays until the same thing is tried again', async ({ page }) => {
    await createPage(page, uniqueTitle('Failing'));
    await page.clock.install();
    const title = translatedField(page, 'Title').getByRole('textbox');
    const publish = page.getByRole('button', { name: 'Publish', exact: true });
    const error = messages(page).filter({ hasText: 'Enter a title.' });

    await title.fill('');
    await publish.click();
    await expect(error).toHaveRole('alert');
    await page.clock.runFor(60_000);
    await expect(error).toBeVisible();

    const refused = page.waitForResponse((response) => response.request().method() === 'PUT');
    await publish.click();
    await refused;
    await expect(publish).toBeEnabled();
    await expect(error).toHaveCount(1);

    await title.fill(uniqueTitle('Fixed'));
    await expect(error).toHaveCount(0);
    await publishPage(page);
});

test('a message waits while the mouse or the focus is on it', async ({ page }) => {
    await createPage(page, uniqueTitle('Waiting'));
    await addBlock(page, 'Divider');
    await addBlock(page, 'Divider');
    await page.clock.install();
    const message = messages(page).filter({ hasText: 'Divider removed.' });

    await removeBlock(page);
    await message.hover();
    await page.clock.runFor(20_000);
    await expect(message).toBeVisible();
    await page.mouse.move(5, 500);
    await page.clock.runFor(7_000);
    await expect(message).toHaveCount(0);

    await removeBlock(page);
    await message.getByRole('button', { name: 'Undo' }).focus();
    await page.clock.runFor(20_000);
    await expect(message).toBeVisible();
    await message.getByRole('button', { name: 'Undo' }).press('Enter');
    await expect(blockCards(page)).toHaveCount(1);
});

test('closing an error leaves the open dialog alone', async ({ page }) => {
    await createPage(page, uniqueTitle('Dialog'));
    await page.route('**/preview', (route) => route.fulfill({ status: 500, json: {} }));
    await page.getByRole('button', { name: 'Preview' }).click();
    await expect(messages(page)).toContainText('The preview could not be opened.');

    await page.getByRole('button', { name: 'Add block' }).click();
    const dialog = page.getByRole('dialog', { name: 'Add a block' });
    await expect(dialog).toBeVisible();
    await messages(page).getByLabel('Dismiss').click();
    await expect(messages(page)).toHaveCount(0);
    await expect(dialog).toBeVisible();
});

test('files that fail to upload together share one message', async ({ page }) => {
    await page.goto('/admin/pages');
    await page.route('**/admin/media', (route) =>
        route.request().method() === 'POST'
            ? route.fulfill({ status: 422, json: { errors: { file: 'This type of file isn’t allowed.' } } })
            : route.continue(),
    );
    await page.evaluate(() => {
        const dataTransfer = new DataTransfer();

        for (const name of ['one.png', 'two.png']) {
            dataTransfer.items.add(new File([name], name, { type: 'image/png' }));
        }

        for (const type of ['dragenter', 'dragover', 'drop']) {
            document.body.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer }));
        }
    });

    await expect(messages(page)).toContainText('2 uploads failed');
    await expect(messages(page)).toContainText('one.png');
    await expect(messages(page)).toContainText('two.png');
});

test('messages stay clear of the page title and the Save button', async ({ page }) => {
    const box = async (locator: Locator) => (await locator.boundingBox())!;

    await page.goto('/admin/settings/general');
    await page.getByRole('button', { name: 'Clear saved copies' }).click();
    const message = messages(page).first();
    await expect(message).toBeVisible();
    await page.waitForTimeout(300);

    const bar = await box(page.locator('[data-save-bar]'));
    const desktop = await box(message);
    expect(desktop.y + desktop.height).toBeLessThanOrEqual(bar.y);
    expect(desktop.x).toBeGreaterThan(page.viewportSize()!.width / 2);

    await page.setViewportSize({ width: 390, height: 844 });
    expect((await box(message)).y).toBeLessThan(100);
});

test('messages stay clear of the buttons beside an editor', async ({ page }) => {
    await createPage(page, uniqueTitle('Beside'));
    await translatedField(page, 'Title').getByRole('textbox').fill('');
    await page.getByRole('button', { name: 'Publish', exact: true }).click();
    await expect(messages(page).first()).toBeVisible();

    for (const width of [800, 1280, 1800]) {
        await page.setViewportSize({ width, height: 720 });
        const message = (await messages(page).first().boundingBox())!;
        const side = (await page.locator('[data-side-card]').boundingBox())!;
        expect(message.x).toBeGreaterThanOrEqual(0);
        expect(message.x + message.width).toBeLessThanOrEqual(side.x);
    }
});

test('an error goes away once its field is changed', async ({ page }) => {
    await page.goto('/admin/settings/general');
    const email = page.getByLabel('Communication email');
    await email.fill('nobody');
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    const error = page.getByText('Enter a valid communication email address.');
    await expect(error.first()).toBeVisible();
    await email.fill('team@example.com');
    await expect(error).toHaveCount(0);
});

test('the same message is shown once', async ({ page }) => {
    await page.goto('/admin/settings/general');
    const clear = page.getByRole('button', { name: 'Clear saved copies' });
    const message = messages(page).filter({ hasText: 'Saved copies of your pages were cleared.' });
    for (let times = 0; times < 2; times++) {
        const answer = page.waitForResponse((response) => response.request().method() === 'DELETE');
        await expect(clear).toBeEnabled();
        await clear.click();
        await answer;
        await expect(message).toHaveCount(1);
    }
});
