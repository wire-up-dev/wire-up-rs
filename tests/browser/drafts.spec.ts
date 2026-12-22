import { expect, test, type Page } from '@playwright/test';
import {
    addBlock,
    blockCards,
    collectErrors,
    createPage,
    pageProps,
    publishPage,
    savePage,
    translatedField,
    uniqueTitle,
} from './support';

function body(page: Page) {
    return translatedField(blockCards(page).first(), 'Text').locator('[contenteditable="true"]');
}

async function openBlock(page: Page): Promise<void> {
    await blockCards(page).first().getByRole('button', { name: 'Toggle', exact: true }).click();
}

async function saveDraft(page: Page): Promise<void> {
    const saved = page.waitForResponse(
        (received) => received.request().method() === 'PUT' && received.url().endsWith('/draft'),
    );
    await page.getByRole('button', { name: 'Save draft', exact: true }).click();
    expect((await saved).status()).toBeLessThan(400);
}

test('a draft of a live page is saved, shared, discarded and published', async ({ page, browser }) => {
    const errors = collectErrors(page);
    const editor = await createPage(page, uniqueTitle('Drafted'));
    await expect(page.getByRole('button', { name: 'Save draft', exact: true })).toHaveCount(0);

    await addBlock(page, 'Rich Text');
    await body(page).fill('Live words');
    const address = await publishPage(page);
    const visitor = await (await browser.newContext({ storageState: { cookies: [], origins: [] } })).newPage();
    const notice = page.locator('[data-draft-notice]');

    await body(page).fill('Drafted words');
    await saveDraft(page);
    await expect(notice).toContainText('You have unpublished changes');
    await visitor.goto(address);
    await expect(visitor.getByText('Live words')).toBeVisible();

    const links = (await pageProps(page)).draft_links as Record<string, string>;
    await visitor.goto(links.en);
    await expect(visitor.getByText('Drafted words')).toBeVisible();
    await expect(visitor.getByText('These changes are not published')).toBeVisible();

    await page.goto('/admin/pages');
    await expect(page.getByRole('row').filter({ hasText: 'Unpublished changes' }).first()).toBeVisible();

    await page.goto(editor);
    await openBlock(page);
    await expect(body(page)).toHaveText('Drafted words');
    await notice.getByRole('button', { name: 'Discard draft' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(notice).toHaveCount(0);
    await openBlock(page);
    await expect(body(page)).toHaveText('Live words');

    await page.getByRole('button', { name: /^Status/ }).click();
    await page
        .getByRole('button', { name: 'Show popup' })
        .filter({ hasText: /^Published$/ })
        .click();
    await page.locator('[role="option"]:visible').filter({ hasText: 'Draft' }).click();
    await expect(page.getByRole('button', { name: 'Update', exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Save draft', exact: true })).toHaveCount(0);
    await page.reload();
    await openBlock(page);

    await body(page).fill('Published words');
    await saveDraft(page);
    await expect(notice).toBeVisible();
    await savePage(page);
    await expect(notice).toHaveCount(0);
    await visitor.goto(address);
    await expect(visitor.getByText('Published words')).toBeVisible();
    expect(errors).toEqual([]);
});
