import { expect, test, type Locator, type Page } from '@playwright/test';
import { createPage, uniqueTitle } from './support';

async function outline(field: Locator) {
    return field.evaluate((element) => {
        const { outlineStyle, outlineWidth } = getComputedStyle(element);

        return `${outlineStyle} ${outlineWidth}`;
    });
}

async function collapseSidebar(page: Page) {
    await page.goto('/admin');
    await page.getByRole('button', { name: 'Toggle sidebar' }).click();
}

test('the collapsed sidebar keeps its names and opens Settings from the keyboard', async ({ page }) => {
    await collapseSidebar(page);
    await expect(page.getByRole('link', { name: 'Pages', exact: true })).toBeVisible();

    const settings = page.getByRole('button', { name: 'Settings', exact: true });
    await settings.focus();
    await expect(settings).toHaveAttribute('aria-expanded', 'false');
    await page.keyboard.press('Enter');

    const flyout = page.getByRole('dialog', { name: 'Settings' });
    await expect(flyout.getByRole('link').first()).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(flyout.getByRole('link').nth(1)).toBeFocused();

    await page.keyboard.press('Escape');
    await expect(flyout).toBeHidden();
    await expect(settings).toBeFocused();

    await page.keyboard.press('Enter');
    await expect(flyout.getByRole('link').first()).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(/\/admin\/settings\//);
});

test('the collapsed Settings menu still opens on hover and stays open when clicked', async ({ page }) => {
    await collapseSidebar(page);
    const settings = page.getByRole('button', { name: 'Settings', exact: true });
    const flyout = page.getByRole('dialog', { name: 'Settings' });

    await settings.hover();
    await expect(flyout).toBeVisible();
    await page.mouse.move(700, 500);
    await expect(flyout).toBeHidden();

    await settings.hover();
    await settings.click();
    await page.mouse.move(700, 500);
    await page.waitForTimeout(400);
    await expect(flyout).toBeVisible();
    await settings.click();
    await expect(flyout).toBeHidden();
});

test('opening another page moves the focus to its content', async ({ page }) => {
    await page.goto('/admin');
    const link = page.getByRole('link', { name: 'Pages', exact: true });
    await link.focus();
    await page.keyboard.press('Enter');

    await expect(page).toHaveURL(/\/admin\/pages$/);
    await expect(page.getByRole('main', { name: 'Pages' })).toBeFocused();
});

test('pickers are named by their label and value', async ({ page }) => {
    await createPage(page, uniqueTitle('Named'));
    await page.getByRole('button', { name: /^Categories/ }).click();
    await expect(page.getByRole('combobox', { name: 'Categories' })).toBeVisible();

    await page.goto('/admin/settings/bookings');
    await expect(page.getByRole('button', { name: /^Your time zone \S/ })).toBeVisible();

    await page.goto('/admin/bookings');
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Add booking' });
    await expect(dialog.getByRole('button', { name: 'Day, Select a date' })).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Time, Select a time' })).toBeVisible();
});

test('a dialog that is sent back moves to the field with the error', async ({ page }) => {
    await page.goto('/admin/pages');
    await page.getByRole('button', { name: 'Add', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.locator('button[type="submit"]').click();

    const title = dialog.getByLabel('Title');
    await expect(title).toHaveAttribute('aria-invalid', 'true');
    await expect(title).toBeFocused();
    await expect(title).toHaveAccessibleDescription(/title/i);
});

test('an empty title and wrong opening hours are tied to their errors', async ({ page }) => {
    await createPage(page, uniqueTitle('Nameless'));
    const title = page.locator('[data-field]').filter({ hasText: 'Title' }).first().getByRole('textbox');
    await title.fill('');
    await page.getByRole('button', { name: 'Publish', exact: true }).click();
    await expect(title).toHaveAttribute('aria-invalid', 'true');
    await expect(title).toHaveAccessibleDescription(/title/i);
    await expect(title).toBeFocused();

    page.on('dialog', (dialog) => void dialog.accept());
    await page.goto('/admin/settings/bookings');
    await page.getByRole('button', { name: 'Add hours on Monday' }).click();
    await page
        .getByRole('button', { name: /^Monday, start/ })
        .last()
        .click();
    await page.getByRole('option', { name: '6:00 PM' }).click();
    const end = page.getByRole('button', { name: /^Monday, end/ }).last();
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(end).toHaveAttribute('aria-invalid', 'true');
    await expect(end).toHaveAccessibleDescription(/\S/);
    await expect(end).toBeFocused();
});

test('the Redirects panel is not a stop for the Tab key', async ({ page }) => {
    await page.goto('/admin/redirects');
    await expect(page.getByRole('tabpanel')).toHaveAttribute('tabindex', '-1');
});

test.describe('signed out', () => {
    test.use({ storageState: { cookies: [], origins: [] } });

    test('the sign-in fields show which one is focused', async ({ page }) => {
        await page.goto('/login');
        const email = page.getByLabel('Email address');
        await email.focus();
        expect(await outline(email)).toBe('solid 2px');
        await page.keyboard.press('Tab');
        expect(await outline(email)).not.toBe('solid 2px');
    });
});

test.describe('on a phone', () => {
    test.use({ viewport: { width: 390, height: 844 } });

    test('the menu takes the focus, keeps it and gives it back', async ({ page }) => {
        await page.goto('/admin/pages');
        const toggle = page.getByRole('button', { name: 'Open navigation' });
        await expect(toggle).toHaveAttribute('aria-expanded', 'false');
        await toggle.focus();
        await page.keyboard.press('Enter');

        const menu = page.getByRole('dialog', { name: 'Navigation' });
        await expect(menu.getByRole('link', { name: 'Pages', exact: true })).toBeFocused();
        await expect(page.locator('[inert] main')).toHaveCount(1);

        await page.keyboard.press('Escape');
        await expect(menu).toHaveCount(0);
        await expect(toggle).toBeFocused();

        await page.keyboard.press('Enter');
        await expect(menu).toBeVisible();
        await page.setViewportSize({ width: 1280, height: 800 });
        await expect(menu).toHaveCount(0);
        await expect(page.locator('[inert] main')).toHaveCount(0);
    });
});
