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

test('the take-down calendar starts after today and after the publish date', async ({ page }) => {
    await createPage(page, uniqueTitle('Calendar'));
    await page.clock.setFixedTime(new Date('2030-01-31T17:00:00Z'));
    await page.reload();
    await page.getByRole('button', { name: /^Status/ }).click();
    const month = page.getByLabel('Month', { exact: true });
    const year = page.getByLabel('Year', { exact: true });
    const day = (number: string) =>
        page
            .locator('[data-reka-calendar-cell-trigger]:not([data-outside-view])')
            .filter({ hasText: new RegExp(`^\\s*${number}\\s*$`) });
    const calendar = (label: string) => labelledField(page, label).getByRole('button').first();

    await page
        .getByRole('region', { name: /^Status/ })
        .getByRole('button', { name: /^Status/ })
        .click();
    await page.getByRole('option', { name: 'Scheduled' }).click();
    await calendar('Take down on').click();
    await expect(month).toHaveValue('2');
    await expect(day('1')).not.toHaveAttribute('data-disabled');
    await page.keyboard.press('Escape');

    await calendar('Publish on').click();
    await year.selectOption('2031');
    await month.selectOption('3');
    await day('10').click();
    await calendar('Take down on').click();
    await expect(year).toHaveValue('2031');
    await expect(month).toHaveValue('3');
    await expect(day('10')).toHaveAttribute('data-disabled');
    await day('11').click();
    await expect(calendar('Take down on')).toContainText('Mar 11, 2031');
});
