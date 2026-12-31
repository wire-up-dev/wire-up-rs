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
    page.on(
        'console',
        (message) =>
            message.type() === 'error' &&
            !message.location().url.startsWith('https://fonts.googleapis.com/') &&
            keep(message.text()),
    );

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

export async function createContentType(page: Page, name: string, fields: unknown[] = []): Promise<string> {
    const key = `${name.toLowerCase()}${Date.now().toString(36)}`;
    await page.goto('/admin/settings/content-types');
    const { types } = (await pageProps(page)) as { types: { key: string; name: string }[] };
    const older = types.map((type) => (type.name === name ? { ...type, name: `${name} ${type.key}` } : type));
    const token = (await page.context().cookies()).find((cookie) => cookie.name === 'XSRF-TOKEN');
    const type = { key, name, slug_prefix: key, has_detail_page: true, fields };
    const saved = await page.request.put('/admin/settings/content-types', {
        headers: { 'X-XSRF-TOKEN': decodeURIComponent(token!.value) },
        data: { types: [...older, type] },
        maxRedirects: 0,
    });
    expect(saved.status()).toBeLessThan(400);
    const stored = (await pageProps(page)) as { types: { key: string }[] };
    expect(stored.types.map((type) => type.key)).toContain(key);

    return key;
}

export function blockCards(page: Page): Locator {
    return page.locator('xpath=//div[./div/div[@data-block-handle]]');
}

export async function addBlock(page: Page, label: string): Promise<void> {
    await page.getByRole('button', { name: 'Add block' }).click();

    const dialog = page.getByRole('dialog', { name: 'Add a block' });
    const escaped = label.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    await dialog.getByRole('button', { name: new RegExp(`^${escaped}\\b`) }).click();
    await expect(dialog).toBeHidden();
}

const pageUpdate = /\/admin\/pages\/\d+$/;

async function savedBy(page: Page, button: Locator): Promise<Record<string, unknown>> {
    const request = page.waitForRequest((sent) => sent.method() === 'PUT' && pageUpdate.test(sent.url()));
    const response = page.waitForResponse(
        (received) => received.request().method() === 'PUT' && pageUpdate.test(received.url()),
    );

    await button.click();

    const sent = (await request).postDataJSON() as Record<string, unknown>;
    expect((await response).status()).toBeLessThan(400);
    await expect(page.locator('[data-editor-actions] [type="submit"]')).toBeEnabled();

    return sent;
}

export async function savePage(page: Page): Promise<Record<string, unknown>> {
    const publish = page.getByRole('button', { name: 'Publish changes', exact: true });

    return savedBy(page, (await publish.isVisible()) ? publish : page.locator('[data-editor-actions] [type="submit"]'));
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
    return scope.locator(`xpath=.//div[@data-field][./label[text()[normalize-space(.)="${label}"]]]`);
}

export async function publishPage(page: Page): Promise<string> {
    await savedBy(page, page.getByRole('button', { name: 'Publish', exact: true }));
    await expect(page.getByRole('button', { name: /^Status/ })).toContainText('Published');

    const slug = await translatedField(page, 'Web address').locator('input').inputValue();
    expect(slug).not.toBe('');

    return `/${slug}`;
}

export async function saveSettings(page: Page, path: string, button?: Locator): Promise<void> {
    const response = page.waitForResponse(
        (received) => received.request().method() === 'PUT' && received.url().endsWith(path),
    );

    await (button ?? page.getByRole('button', { name: 'Save', exact: true })).click();
    expect((await response).status()).toBeLessThan(400);
}

export async function addFrench(page: Page): Promise<void> {
    const title = uniqueTitle('Identity home');
    await createPage(page, title);
    await publishPage(page);
    await page.goto('/admin/settings/general');

    const homepage = labelledField(page, 'Homepage').getByRole('button', { name: /^Homepage/ });
    if ((await homepage.textContent())?.includes('Select a page')) {
        await homepage.click();
        await page.locator('[role="option"]:visible').filter({ hasText: title }).click();
        await expect(homepage).toContainText(title);
    }

    await page.getByRole('combobox', { name: 'Languages' }).click();
    await page.getByRole('combobox', { name: 'Languages' }).fill('French');
    await page.locator('[role="option"]:visible').filter({ hasText: 'French (Français)' }).click();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('button', { name: 'French (Français)' })).toBeVisible();
    await saveSettings(page, '/admin/settings/general');
    await page.reload();
    await expect(page.getByRole('button', { name: 'French (Français)' })).toBeVisible();
}

export async function removeFrench(page: Page): Promise<void> {
    await page.goto('/admin/settings/general');
    const tag = page.getByRole('button', { name: 'French (Français)' });

    if ((await tag.count()) === 0) {
        return;
    }

    await tag.click();
    await expect(tag).toHaveCount(0);
    await saveSettings(page, '/admin/settings/general');
}

export async function lowContrast(page: Page): Promise<string[]> {
    return page.evaluate(() => {
        type Color = [number, number, number, number];

        const context = document
            .createElement('canvas')
            .getContext('2d', { willReadFrequently: true }) as CanvasRenderingContext2D;

        const parse = (value: string): Color => {
            context.clearRect(0, 0, 1, 1);
            context.fillStyle = value;
            context.fillRect(0, 0, 1, 1);
            const [red, green, blue, alpha] = context.getImageData(0, 0, 1, 1).data;

            return [red, green, blue, alpha / 255];
        };

        const over = (top: Color, below: Color): Color => [
            top[0] * top[3] + below[0] * (1 - top[3]),
            top[1] * top[3] + below[1] * (1 - top[3]),
            top[2] * top[3] + below[2] * (1 - top[3]),
            1,
        ];

        const luminance = (color: Color): number => {
            const [red, green, blue] = color.slice(0, 3).map((channel) => {
                const value = channel / 255;

                return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
            });

            return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
        };

        const ancestors = (element: Element): Element[] =>
            element.parentElement ? [element, ...ancestors(element.parentElement)] : [element];

        const ratio = (element: Element, color: string): number => {
            const chain = ancestors(element);
            const background = chain
                .map((ancestor) => {
                    const { backgroundImage, backgroundColor } = getComputedStyle(ancestor);

                    return parse(
                        backgroundImage.match(/(?:rgba?|ok(?:lch|lab)|color)\([^)]*\)/)?.[0] ?? backgroundColor,
                    );
                })
                .reverse()
                .reduce((below, top) => over(top, below), [255, 255, 255, 1]);
            const opacity = chain.reduce((total, ancestor) => total * Number(getComputedStyle(ancestor).opacity), 1);
            const text = parse(color);
            const shown = over([text[0], text[1], text[2], text[3] * opacity], background);
            const [lighter, darker] = [luminance(shown), luminance(background)].sort((a, b) => b - a);

            return (lighter + 0.05) / (darker + 0.05);
        };

        const skipped = '[disabled], [data-disabled], [aria-disabled="true"], [aria-hidden="true"], script, style';

        const visible = [...document.body.querySelectorAll('*')]
            .filter((element) => element.checkVisibility({ opacityProperty: true, visibilityProperty: true }))
            .filter((element) => !element.closest(skipped) && element.getBoundingClientRect().width > 1);

        const controls = visible
            .filter((element) =>
                element.matches(':is([role=checkbox], [role=radio], [role=switch])[data-state=unchecked]'),
            )
            .flatMap((element) => {
                const { borderTopWidth, borderTopColor, backgroundColor } = getComputedStyle(element);
                const edge = parseFloat(borderTopWidth) > 0 ? borderTopColor : backgroundColor;
                const found = ratio(element.parentElement!, edge);

                return parse(edge)[3] > 0 && found < 3 ? [`${element.role} edge (${found.toFixed(2)})`] : [];
            });

        const texts = visible.flatMap((element) => {
            const style = getComputedStyle(element);
            const text = [...element.childNodes]
                .filter((node) => node.nodeType === Node.TEXT_NODE)
                .map((node) => node.textContent!.trim())
                .join('');
            const placeholder =
                element instanceof HTMLInputElement && element.value === '' ? element.placeholder.trim() : '';
            const color = placeholder
                ? getComputedStyle(element, '::placeholder').color
                : element instanceof SVGElement
                  ? style.fill
                  : style.color;
            const size = parseFloat(style.fontSize);
            const large = size >= 24 || (size >= 18.66 && Number(style.fontWeight) >= 700);
            const found = ratio(element, color);

            return (text || placeholder) && found < (large ? 3 : 4.5)
                ? [`${text || placeholder} (${found.toFixed(2)})`]
                : [];
        });

        return [...controls, ...texts];
    });
}
