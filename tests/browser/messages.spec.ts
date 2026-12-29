import { expect, test, type Page } from '@playwright/test';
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
    const error = messages(page).filter({ hasText: 'The title field is required.' });

    await title.fill('');
    await publish.click();
    await expect(error).toHaveRole('alert');
    await page.clock.runFor(60_000);
    await expect(error).toBeVisible();

    await publish.click();
    await expect(error).toHaveCount(1);

    await title.fill(uniqueTitle('Fixed'));
    await publishPage(page);
    await expect(error).toHaveCount(0);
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
