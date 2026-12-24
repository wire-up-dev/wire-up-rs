import { expect, test } from '@playwright/test';
import { collectErrors, createPage, labelledField, publishPage, savePage, uniqueTitle } from './support';

test.use({ timezoneId: 'America/New_York' });

test('a take-down date starts at midnight where the editor is', async ({ page }) => {
    const errors = collectErrors(page);
    const title = uniqueTitle('Ending');
    await createPage(page, title);
    await publishPage(page);

    await page.getByRole('button', { name: /^Status/ }).click();
    const picker = labelledField(page, 'Take down on').getByRole('button').first();
    await picker.click();
    await page.getByRole('button', { name: 'Next month' }).click();
    await page.locator('[data-reka-calendar-cell-trigger]:not([data-outside-view])').getByText('15').click();
    await expect(picker).toContainText('15');

    const sent = await savePage(page);
    expect(sent.unpublish_at).toMatch(/-15T0[45]:00:00\.000Z$/);

    await page.reload();
    await page.getByRole('button', { name: /^Status/ }).click();
    await expect(picker).toContainText('15');

    await page.goto('/admin/pages?status=ending');
    await expect(page.getByRole('row', { name: title }).locator('[data-publishing-date]:visible')).toHaveText(
        /^Comes down \w{3} 15(, \d{4})?$/,
    );
    expect(errors).toEqual([]);
});
