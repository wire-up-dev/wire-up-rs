import { usePage } from '@inertiajs/vue3';

const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ['year', 31_536_000],
    ['month', 2_592_000],
    ['week', 604_800],
    ['day', 86_400],
    ['hour', 3_600],
    ['minute', 60],
];

export function relativeTime(iso: string): string {
    const seconds = Math.round((Date.now() - new Date(iso).getTime()) / 1000);
    const format = new Intl.RelativeTimeFormat('en', { numeric: 'auto' });

    for (const [unit, size] of units) {
        if (Math.abs(seconds) >= size) {
            return format.format(-Math.round(seconds / size), unit);
        }
    }

    return format.format(-seconds, 'second');
}

export function dateLocale(): string {
    return usePage<{ day_first?: boolean }>().props.day_first ? 'en-AU' : 'en-US';
}

export function showDay(day: Date, options: Intl.DateTimeFormatOptions = {}): string {
    return day
        .toLocaleDateString(dateLocale(), { day: 'numeric', month: 'short', year: 'numeric', ...options })
        .replace(/Sept\b/, 'Sep');
}

export function localDay(iso: string | null): string | null {
    if (!iso) {
        return null;
    }

    const date = new Date(iso);
    const pad = (value: number) => String(value).padStart(2, '0');

    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

export function instantOf(day: string): string {
    const [year, month, date] = day.split('-').map(Number);

    return new Date(year, month - 1, date).toISOString();
}

export function firstTakeDownDay(publishedAt: string | null): string | undefined {
    const after = new Date(Math.max(Date.now(), publishedAt ? Date.parse(publishedAt) : 0));

    after.setDate(after.getDate() + 1);

    return localDay(after.toISOString()) ?? undefined;
}

export function shortDay(iso: string): string {
    const date = new Date(iso);
    const year = date.getFullYear() === new Date().getFullYear() ? undefined : 'numeric';

    return showDay(date, { year });
}
