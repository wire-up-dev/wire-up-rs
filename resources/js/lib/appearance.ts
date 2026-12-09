export type Appearance = 'light' | 'dark' | 'system';

const STORAGE_KEY = 'appearance';
const query = window.matchMedia('(prefers-color-scheme: dark)');

let current: Appearance = 'system';

function paint(): void {
    document.documentElement.classList.toggle('dark', current === 'dark' || (current === 'system' && query.matches));
}

query.addEventListener('change', paint);

export function applyAppearance(value: Appearance): void {
    current = value;
    localStorage.setItem(STORAGE_KEY, value);
    paint();
}
