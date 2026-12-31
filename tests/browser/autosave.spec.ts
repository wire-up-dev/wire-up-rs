import { expect, test, type Page } from '@playwright/test';
import {
    addBlock,
    blockCards,
    collectErrors,
    createContentType,
    createPage,
    publishPage,
    savePage,
    translatedField,
    uniqueTitle,
} from './support';

function body(page: Page) {
    return translatedField(blockCards(page).first(), 'Text').locator('[contenteditable="true"]');
}

async function openBlock(page: Page): Promise<void> {
    await blockCards(page).first().locator('button[aria-expanded]').first().click();
}

async function typeAndKeep(page: Page, words: string): Promise<void> {
    await body(page).fill(words);
    await expect(page.locator('[data-autosave-status]:visible')).toHaveText('Changes autosaved');
}

async function reload(page: Page): Promise<void> {
    page.once('dialog', (dialog) => void dialog.accept());
    await page.reload();
}

test('typed changes come back after leaving without saving', async ({ page }) => {
    const errors = collectErrors(page);
    const notice = page.locator('[data-kept-notice]');
    const status = page.locator('[data-autosave-status]:visible');
    const sent: string[] = [];
    page.on('request', (request) => request.url().endsWith('/autosave') && sent.push(request.method()));

    const editor = await createPage(page, uniqueTitle('Autosaved'));
    await addBlock(page, 'Rich text');
    await body(page).fill('Live words');
    const address = await publishPage(page);
    await expect(status).toContainText('Last edited');
    sent.length = 0;
    await page.waitForTimeout(4_000);
    expect(sent).toEqual([]);

    await typeAndKeep(page, 'Typed words');
    await reload(page);
    await expect(notice).toContainText('These are your unsaved changes');
    await openBlock(page);
    await expect(body(page)).toHaveText('Typed words');
    expect(await (await page.request.get(address)).text()).toContain('Live words');

    await body(page).fill('Hidden words');
    await page.evaluate(() => window.dispatchEvent(new Event('pagehide')));
    await expect(status).toHaveText('Changes autosaved', { timeout: 1_500 });

    page.once('dialog', (dialog) => {
        expect(dialog.message()).toContain('Your changes are autosaved');
        void dialog.accept();
    });
    await page.getByRole('link', { name: 'Back', exact: true }).click();
    await expect(page).toHaveURL(/\/admin\/pages$/);
    await page.goto(editor);
    await openBlock(page);
    await expect(body(page)).toHaveText('Hidden words');

    await body(page).fill('Published words');
    await savePage(page);
    await expect(notice).toHaveCount(0);
    await page.waitForTimeout(4_000);
    await page.reload();
    await expect(notice).toHaveCount(0);
    expect(await (await page.request.get(address)).text()).toContain('Published words');

    await openBlock(page);
    await typeAndKeep(page, 'Dropped words');
    await reload(page);
    await notice.getByRole('button', { name: 'Discard', exact: true }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(notice).toHaveCount(0);
    await openBlock(page);
    await expect(body(page)).toHaveText('Published words');
    expect(errors).toEqual([]);
});

test('changes from before another save wait until they are opened', async ({ page, context }) => {
    const notice = page.locator('[data-kept-notice]');
    const editor = await createPage(page, uniqueTitle('Conflict'));
    await addBlock(page, 'Rich text');
    await body(page).fill('First words');
    await savePage(page);

    const colleague = await context.newPage();
    await colleague.goto(editor);
    await typeAndKeep(page, 'My words');
    await colleague.route('**/autosave', (route) => route.abort());
    await openBlock(colleague);
    await body(colleague).fill('Their words');
    await savePage(colleague);

    await body(page).fill('My later words');
    await expect(page.locator('[data-content-changed]')).toContainText(
        'Your own changes are kept, and you can bring them back afterwards.',
    );
    page.once('dialog', (dialog) => void dialog.accept());
    await page.locator('[data-content-changed]').getByRole('button', { name: 'Reload' }).click();

    await expect(notice).toContainText('before this was last saved');
    await expect(page.locator('[data-autosave-status]:visible')).toHaveText('Autosave is off');
    await openBlock(page);
    await expect(body(page)).toHaveText('Their words');
    await notice.getByRole('link', { name: 'Show my changes' }).click();
    await expect(notice).toContainText('These are your unsaved changes');
    await expect(page).toHaveURL(new RegExp(`${editor}$`));
    await openBlock(page);
    await expect(body(page)).toHaveText('My later words');
});

test('the editor says when autosave stops working and catches up', async ({ page }) => {
    const status = page.locator('[data-autosave-status]:visible');
    await createPage(page, uniqueTitle('Offline'));
    await addBlock(page, 'Rich text');

    await page.route('**/autosave', (route) => route.abort());
    await body(page).fill('Offline words');
    await expect(status).toHaveText('Autosave failed. Trying again.');

    await page.unroute('**/autosave');
    const cookies = await page.context().cookies();
    await page.context().clearCookies({ name: /session|remember/ });
    await body(page).fill('Signed out words');
    await expect(status).toContainText('You’re signed out.');

    await page.context().addCookies(cookies);
    await typeAndKeep(page, 'Back again');
});

test('a phone shows the status and the autosave state beside the buttons', async ({ page }) => {
    const bar = page.locator('[data-editor-actions]');
    await createPage(page, uniqueTitle('Pocket'));
    await addBlock(page, 'Rich text');
    await publishPage(page);
    await page.setViewportSize({ width: 320, height: 600 });
    await expect(bar).toContainText('Published');
    await expect(bar).toContainText('Last edited');

    await typeAndKeep(page, 'Typed on a phone');
    await expect(bar.getByText('Changes autosaved')).toBeInViewport({ ratio: 1 });

    for (const name of ['Preview', 'Save draft', 'Publish changes']) {
        await expect(bar.getByRole('button', { name, exact: true })).toBeInViewport({ ratio: 1 });
    }
});

test('a record’s fields come back after leaving without saving', async ({ page }) => {
    const errors = collectErrors(page);
    const material = { key: 'material', type: 'text', label: 'Material', placement: 'main' };
    const key = await createContentType(page, 'Lamps', [material]);

    await page.goto(`/admin/records/${key}`);
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Title').fill('Desk lamp');
    await dialog.getByRole('button', { name: 'Create' }).click();
    await expect(page).toHaveURL(/\/edit$/);

    const field = page.locator('[data-field]').filter({ hasText: 'Material' }).getByRole('textbox');
    await field.fill('Walnut');
    await expect(page.locator('[data-autosave-status]:visible')).toHaveText('Changes autosaved');
    await reload(page);
    await expect(page.locator('[data-kept-notice]')).toContainText('These are your unsaved changes');
    await expect(field).toHaveValue('Walnut');

    await page.getByRole('button', { name: 'Save draft', exact: true }).click();
    await expect(page.locator('[data-kept-notice]')).toHaveCount(0);
    await page.reload();
    await expect(field).toHaveValue('Walnut');
    expect(errors).toEqual([]);
});

test('a save refused because of a newer version keeps one story about the typed changes', async ({ page, context }) => {
    const editor = await createPage(page, uniqueTitle('Refused'));
    await addBlock(page, 'Rich text');
    await body(page).fill('First words');
    await savePage(page);
    const colleague = await context.newPage();
    await colleague.goto(editor);
    await openBlock(colleague);
    await body(colleague).fill('Their words');

    await typeAndKeep(page, 'My words');
    await colleague.route('**/autosave', (route) => route.abort());
    await savePage(colleague);
    await page.locator('[data-editor-actions] [type="submit"]').click();

    await expect(page.locator('[data-content-changed]')).toContainText('You saved it somewhere else');
    await expect(page.locator('[data-content-changed]')).toContainText('Your own changes are kept');
    await expect(page.locator('[data-kept-notice]')).toHaveCount(0);
    await expect(page.locator('[data-autosave-status]:visible')).not.toHaveText('Autosave is off');
    await expect(body(page)).toHaveText('My words');
});
