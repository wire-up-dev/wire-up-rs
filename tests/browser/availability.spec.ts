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
