import { expect, test } from '@playwright/test';
import { saveSettings } from './support';

test('weekly hours are picked from a list and can end at midnight', async ({ page }) => {
    await page.goto('/admin/settings/bookings');
    const sunday = page.locator('[data-weekday="7"]');
    await sunday.getByRole('button', { name: 'Add hours on Sunday' }).click();
    const start = sunday.getByRole('button', { name: /^Sunday, start/ });
    const end = sunday.getByRole('button', { name: /^Sunday, end/ });

    await start.click();
    await expect(page.getByRole('option', { name: 'Midnight' })).toHaveCount(0);
    await page.getByRole('option', { name: '1:15 PM', exact: true }).click();
    await end.click();
    await expect(page.getByRole('listbox').getByRole('option').first()).toHaveText('1:30 PM');
    await page.getByRole('option', { name: 'Midnight' }).click();
    await saveSettings(page, '/admin/settings/bookings');

    await page.reload();
    await expect(start).toHaveAccessibleName('Sunday, start, 1:15 PM');
    await expect(end).toHaveAccessibleName('Sunday, end, Midnight');
    await sunday.getByRole('button', { name: 'Remove hours on Sunday, 1:15 PM to Midnight' }).click();
    await saveSettings(page, '/admin/settings/bookings');
});

test('closed days are picked as one range, in either order', async ({ page }) => {
    await page.goto('/admin/settings/bookings');
    await page.getByRole('button', { name: 'Add closed days' }).click();
    const days = page.getByRole('button', { name: /^Closed days/ });

    await days.click();
    await page.getByRole('button', { name: 'Next month' }).click();
    await page.getByRole('button', { name: / 14, / }).click();
    await page.getByRole('button', { name: / 11, / }).click();
    await expect(days).toHaveAccessibleName(/^Closed days, \w+ 11 – 14, \d{4}$/);
    await saveSettings(page, '/admin/settings/bookings');

    await page.reload();
    await expect(days).toHaveAccessibleName(/^Closed days, \w+ 11 – 14, \d{4}$/);
    await page.getByRole('button', { name: /^Remove closed days, \w+ 11 – 14, \d{4}$/ }).click();
    await saveSettings(page, '/admin/settings/bookings');
});
