import { expect, test } from '@playwright/test';
import {
    addBlock,
    blockCards,
    collectErrors,
    createPage,
    pageProps,
    savePage,
    translatedField,
    uniqueTitle,
} from './support';

test('sharing a draft from the preview saves it first, so the link shows the latest edit', async ({
    page,
    context,
}) => {
    const errors = collectErrors(page);
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);

    await createPage(page, uniqueTitle('Shared draft'));
    await addBlock(page, 'Rich Text');
    const body = translatedField(blockCards(page).first(), 'Text').locator('[contenteditable="true"]');
    await body.fill('Before the share');
    await savePage(page);

    await body.fill('After the share');
    await page.getByRole('button', { name: 'Preview', exact: true }).click();

    const saved = page.waitForResponse(
        (received) => received.request().method() === 'PUT' && /\/admin\/pages\/\d+$/.test(received.url()),
    );
    await page.getByRole('button', { name: /Share a link anyone can open/ }).click();
    expect((await saved).status()).toBeLessThan(400);

    const links = (await pageProps(page)).draft_links as Record<string, string>;
    const shared = await page.request.get(links.en);
    expect(shared.status()).toBe(200);
    const html = await shared.text();
    expect(html).toContain('After the share');
    expect(html).not.toContain('Before the share');
    expect(errors).toEqual([]);
});
