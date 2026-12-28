import { expect, test, type Locator, type Page } from '@playwright/test';
import { addBlock, blockCards, collectErrors, createPage, publishPage, translatedField, uniqueTitle } from './support';

async function accordionPage(page: Page, indicator: 'Chevron' | 'Plus / minus'): Promise<string> {
    await createPage(page, uniqueTitle(`Accordion ${indicator}`));
    await addBlock(page, 'Accordion');
    const block = blockCards(page).first();
    const items = block.locator('xpath=.//div[./div/button[@data-item-handle]]');

    for (const [title, body] of [
        ['Shipping', 'We ship within two days.'],
        ['Returns', 'Return anything within a month.'],
    ]) {
        await block.getByRole('button', { name: 'Add item' }).click();
        const item = items.last();
        await translatedField(item, 'Title').getByRole('textbox').fill(title);
        await translatedField(item, 'Content').locator('[contenteditable="true"]').fill(body);
    }
    await block.getByRole('radio', { name: indicator }).click();

    return publishPage(page);
}

const indicator = (summary: Locator, property: string) =>
    summary.evaluate((element, name) => getComputedStyle(element, '::after').getPropertyValue(name), property);

test('accordion items open on click, one at a time, with a plus that turns into a minus', async ({ page }) => {
    const errors = collectErrors(page);
    const path = await accordionPage(page, 'Plus / minus');

    await page.goto(path);
    const items = page.locator('.site-accordion [data-accordion-item]');
    await expect(page.locator('.site-accordion')).toHaveAttribute('data-icon', 'plus-minus');
    await expect(items.nth(0)).toHaveAttribute('open', '');
    await expect(items.nth(1)).not.toHaveAttribute('open');
    await expect(items.nth(1).getByText('Return anything within a month.')).toBeHidden();

    const second = items.nth(1).locator('summary');
    expect(await indicator(second, 'content')).toBe('"+"');
    expect(await indicator(second, 'border-right-width')).toBe('0px');

    await second.click();
    await expect(items.nth(1)).toHaveAttribute('open', '');
    await expect(items.nth(1).getByText('Return anything within a month.')).toBeVisible();
    await expect(items.nth(0)).not.toHaveAttribute('open');
    expect(await indicator(second, 'content')).toBe('"−"');

    expect(errors).toEqual([]);
});

test('the chevron indicator follows the text colour and turns when its item opens', async ({ page }) => {
    const errors = collectErrors(page);
    const path = await accordionPage(page, 'Chevron');

    await page.goto(path);
    const items = page.locator('.site-accordion [data-accordion-item]');
    const first = items.nth(0).locator('summary');
    const second = items.nth(1).locator('summary');

    const textColour = await first.evaluate((element) => getComputedStyle(element).color);
    expect(await indicator(first, 'border-right-color')).toBe(textColour);
    expect(await indicator(first, 'border-right-width')).toBe('2px');

    const closed = await indicator(second, 'transform');
    const open = await indicator(first, 'transform');
    expect(open).not.toBe(closed);

    await second.click();
    await expect.poll(() => indicator(second, 'transform')).toBe(open);

    expect(errors).toEqual([]);
});
