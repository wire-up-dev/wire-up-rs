import { expect, test } from '@playwright/test';
import type { Locator, Page } from '@playwright/test';
import { labelledField } from './support';

async function pickDay(page: Page, dialog: Locator): Promise<void> {
    await labelledField(dialog, 'Day').getByRole('button').first().click();
    await page.getByRole('button', { name: 'Next month' }).click();
    await page.getByRole('button', { name: / 18, \d{4}$/ }).click();
}

async function openTimes(dialog: Locator): Promise<void> {
    await labelledField(dialog, 'Time').getByRole('button').click();
}

test('times that overlap another booking are marked as taken', async ({ page }) => {
    await page.goto('/admin/bookings');
    const dialog = page.getByRole('dialog', { name: 'Add booking' });
    const option = (name: string) => page.getByRole('option', { name, exact: true });

    await page.getByRole('button', { name: 'Add', exact: true }).click();
    await pickDay(page, dialog);
    await openTimes(dialog);
    await option('2:00 PM').click();
    await dialog.getByRole('button', { name: 'Block time' }).click();
    await expect(dialog).toBeHidden();

    await page.getByRole('button', { name: 'Add', exact: true }).click();
    await expect(labelledField(dialog, 'Time').getByRole('button')).toHaveText('Select a time');
    await pickDay(page, dialog);
    await openTimes(dialog);
    await expect(option('2:00 PM Taken')).toBeDisabled();
    await expect(option('1:15 PM Taken')).toBeDisabled();
    await expect(option('1:00 PM')).toBeEnabled();
    await expect(option('3:00 PM')).toBeEnabled();
    await option('1:00 PM').click();
    await expect(dialog.getByText('That time is taken. Pick another one.')).toHaveCount(0);

    await dialog.getByLabel('Length in minutes').fill('90');
    await expect(dialog.getByText('That time is taken. Pick another one.')).toBeVisible();
    await openTimes(dialog);
    await page.keyboard.press('Escape');
    await dialog.getByLabel('Length in minutes').fill('60');
    await dialog.getByRole('button', { name: 'Block time' }).click();
    await expect(dialog).toBeHidden();

    await page
        .getByRole('link', { name: / 18, \d{4}, 2:00 PM$/ })
        .first()
        .click();
    await page.getByRole('button', { name: 'Move', exact: false }).first().click();
    const move = page.getByRole('dialog', { name: 'Move booking' });
    await openTimes(move);
    await expect(option('1:00 PM Taken')).toBeDisabled();
    await expect(option('2:00 PM')).toBeEnabled();
    await expect(option('2:15 PM')).toBeEnabled();
});
