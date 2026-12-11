export interface RecentItem {
    label: string;
    url: string;
}

const STORAGE_KEY = 'admin-recent';
const LIMIT = 5;
const APP_NAME = 'Wire Up';
const EDIT_SCREEN = /^\/admin\/(?!settings\/).+\/\d+(?:\/edit)?$/;

export function recentItems(): RecentItem[] {
    try {
        const stored: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]');

        return Array.isArray(stored) ? (stored as RecentItem[]).slice(0, LIMIT) : [];
    } catch {
        return [];
    }
}

export function rememberVisit(url: string, title: string): void {
    const label = title
        .replace(/\s+[-–|]\s+[^-–|]+$/, '')
        .replace(/^Edit\s+/, '')
        .trim();
    if (!EDIT_SCREEN.test(url) || label === '' || label === APP_NAME) {
        return;
    }

    const items = [{ label, url }, ...recentItems().filter((item) => item.url !== url)].slice(0, LIMIT);
    localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
}

export function forgetRecent(): void {
    localStorage.removeItem(STORAGE_KEY);
}
