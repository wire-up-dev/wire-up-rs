import { expect, test } from '@playwright/test';
import { labelledField } from './support';

const row = (id: number, reference: string) => ({
    id,
    reference,
    name: 'Joanna Reyes',
    email: 'joanna@example.com',
    status: { value: 'paid', label: 'Paid', color: 'green' },
    oversold: false,
    total: '$20.00',
    placed: 'Dec 29, 2026, 9:00 AM',
    can_fulfil: true,
    fulfilled: false,
    can_refund: true,
    pending: false,
});

test('several orders are selected and marked as fulfilled at once', async ({ page }) => {
    await page.route('**/admin/orders?*', async (route) => {
        const response = await route.fetch();
        const body = await response.json();
        body.props.orders.data = [row(901, 'SHIP0901'), row(902, 'SHIP0902'), row(903, 'SHIP0903')];
        await route.fulfill({ response, json: body });
    });
    const sent: unknown[] = [];
    await page.route('**/admin/orders/bulk', async (route) => {
        sent.push(route.request().postDataJSON());
        await route.continue();
    });
    await page.goto('/admin/orders');
    await page.getByLabel('Search orders').fill('ship');

    await page.getByRole('checkbox', { name: 'Select order SHIP0901' }).click();
    await expect(page.getByLabel('Search orders')).toBeHidden();
    await page.getByRole('checkbox', { name: 'Select all' }).click();
    await page.getByRole('checkbox', { name: 'Select order SHIP0902' }).click();
    await page.getByRole('button', { name: '2 selected' }).click();
    await page.getByRole('menuitem', { name: 'Mark as fulfilled' }).click();

    await expect.poll(() => sent).toEqual([{ action: 'fulfil', ids: [901, 903] }]);
    await expect(page.getByLabel('Search orders')).toBeVisible();
});

test('a booking links to the email and phone of the customer', async ({ page }) => {
    await page.goto('/admin/bookings');
    const dialog = page.getByRole('dialog', { name: 'Add booking' });
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    await labelledField(dialog, 'Day').getByRole('button').first().click();
    await page.getByRole('button', { name: 'Next month' }).click();
    await page.getByRole('button', { name: / 21, \d{4}$/ }).click();
    await labelledField(dialog, 'Time').getByRole('button').click();
    await page.getByRole('option', { name: '10:00 AM', exact: true }).click();
    await dialog.getByRole('button', { name: 'Block time' }).click();
    await expect(dialog).toBeHidden();

    const customer = { name: 'Joanna Reyes', email: 'joanna+table@example.com', phone: '+1 (604) 555-0143 ext 5' };
    await page.route(/\/admin\/bookings\/\d+$/, async (route) => {
        const response = await route.fetch();
        let body = await response.text();
        for (const [key, value] of Object.entries(customer)) {
            body = body.replace(new RegExp(`("|&quot;)${key}\\1:null`), `$1${key}$1:$1${value}$1`);
        }
        await route.fulfill({ response, body });
    });
    await page
        .getByRole('link', { name: / 21, \d{4}, 10:00 AM$/ })
        .first()
        .click();

    const main = page.locator('main');
    const mail = 'mailto:joanna%2Btable@example.com';
    await expect(main.getByRole('button', { name: 'Move' })).toBeVisible();
    await expect(main.getByRole('link', { name: customer.email })).toHaveAttribute('href', mail);
    await expect(main.getByRole('link', { name: 'Email', exact: true })).toHaveAttribute('href', mail);
    await expect(main.getByRole('link', { name: customer.phone })).toHaveAttribute('href', 'tel:+16045550143');
});

test('adding a booking in the past gives a warning and a link to it', async ({ page }) => {
    await page.goto('/admin/bookings');
    const dialog = page.getByRole('dialog', { name: 'Add booking' });
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    await labelledField(dialog, 'Day').getByRole('button').first().click();
    await page.getByRole('button', { name: 'Previous month' }).click();
    await page.getByRole('button', { name: / 12, \d{4}$/ }).click();
    await expect(dialog.locator('[data-past-booking]')).toContainText('This day has passed.');
    await labelledField(dialog, 'Time').getByRole('button').click();
    await page.getByRole('option', { name: '11:00 AM', exact: true }).click();
    await dialog.getByRole('button', { name: 'Block time' }).click();
    await expect(dialog).toBeHidden();

    await page.locator('[data-toasts]').getByRole('button', { name: 'View booking' }).click();
    await expect(page).toHaveURL(/\/admin\/bookings\/\d+$/);
});

test('past bookings are one click away and required fields are marked', async ({ page }) => {
    await page.goto('/admin/bookings');
    await page.getByRole('radio', { name: 'Past' }).click();
    await expect(page).toHaveURL(/when=past/);
    await page.getByRole('radio', { name: 'Upcoming' }).click();
    await expect(page).toHaveURL(/\/admin\/bookings$/);

    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Add booking' });
    for (const label of ['Service', 'Day', 'Time']) {
        await expect(dialog.locator('label').filter({ hasText: new RegExp(`^${label}`) })).toContainText('Required');
    }
});
