import { expect, type Locator, type Page } from '@playwright/test';

export interface StoredBlock {
    id: number | string;
    type: string;
    content: Record<string, unknown>;
}

export function collectErrors(page: Page, ignore: RegExp[] = []): string[] {
    const errors: string[] = [];
    const keep = (text: string) => !ignore.some((pattern) => pattern.test(text)) && errors.push(text);

    page.on('pageerror', (error) => keep(error.message));
    page.on('console', (message) => message.type() === 'error' && keep(message.text()));

    return errors;
}

export function uniqueTitle(prefix: string): string {
    return `${prefix} ${Date.now().toString(36)}`;
}

export async function createPage(page: Page, title: string): Promise<string> {
    await page.goto('/admin/pages');
    await page.getByRole('button', { name: 'Add', exact: true }).click();

    const dialog = page.getByRole('dialog', { name: 'Add a new page' });
    await dialog.getByLabel('Title').fill(title);
    await dialog.getByRole('button', { name: 'Create' }).click();

    await expect(page).toHaveURL(/\/admin\/pages\/\d+\/edit/);
    await expect(page.getByRole('heading', { name: 'Content', exact: true })).toBeVisible();

    return new URL(page.url()).pathname;
}

export function blockCards(page: Page): Locator {
    return page.locator('xpath=//div[./div/div[@data-block-handle]]');
}

export async function addBlock(page: Page, label: string): Promise<void> {
    await page.getByRole('button', { name: 'Add block' }).click();

    const dialog = page.getByRole('dialog', { name: 'Add a block' });
    await dialog.getByRole('button', { name: new RegExp(`^${label}\\b`) }).click();
    await expect(dialog).toBeHidden();
}

const pageUpdate = /\/admin\/pages\/\d+$/;

export async function savePage(page: Page): Promise<Record<string, unknown>> {
    const request = page.waitForRequest((sent) => sent.method() === 'PUT' && pageUpdate.test(sent.url()));
    const response = page.waitForResponse(
        (received) => received.request().method() === 'PUT' && pageUpdate.test(received.url()),
    );

    await page.getByRole('button', { name: 'Update', exact: true }).click();

    const sent = (await request).postDataJSON() as Record<string, unknown>;
    expect((await response).status()).toBeLessThan(400);
    await expect(page.getByRole('button', { name: 'Update', exact: true })).toBeEnabled();

    return sent;
}

export async function pageProps(page: Page): Promise<Record<string, unknown>> {
    const html = await (await page.request.get(page.url())).text();
    const data = html.match(/<script data-page="app" type="application\/json">([\s\S]*?)<\/script>/);

    expect(data, 'The Inertia page data was not found.').not.toBeNull();

    return (JSON.parse(data![1]) as { props: Record<string, unknown> }).props;
}

export async function storedBlocks(page: Page): Promise<StoredBlock[]> {
    return (await pageProps(page)).blocks as StoredBlock[];
}

export function translatedField(scope: Page | Locator, label: string): Locator {
    return scope.locator(`xpath=.//div[@data-field][./div/label[normalize-space(.)="${label}"]]`);
}

export function labelledField(scope: Page | Locator, label: string): Locator {
    return scope.locator(`xpath=.//div[@data-field][./label[normalize-space(.)="${label}"]]`);
}

export async function publishPage(page: Page): Promise<string> {
    const status = page.getByRole('button', { name: /^Status/ });

    if ((await status.getAttribute('aria-expanded')) !== 'true') {
        await status.click();
    }

    await page
        .getByRole('button', { name: 'Show popup' })
        .filter({ hasText: /^Draft$/ })
        .click();
    await page.locator('[role="option"]:visible').filter({ hasText: 'Published' }).click();
    await expect(status).toContainText('Published');
    await savePage(page);

    const slug = await translatedField(page, 'Web Address').getByRole('textbox').inputValue();
    expect(slug).not.toBe('');

    return `/${slug}`;
}

export async function saveSettings(page: Page, path: string, button?: Locator): Promise<void> {
    const response = page.waitForResponse(
        (received) => received.request().method() === 'PUT' && received.url().endsWith(path),
    );

    await (button ?? page.getByRole('button', { name: 'Update', exact: true })).click();
    expect((await response).status()).toBeLessThan(400);
}
