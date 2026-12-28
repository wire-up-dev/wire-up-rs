import {
    CalendarDate,
    type DateValue,
    endOfMonth,
    getLocalTimeZone,
    parseDate,
    startOfMonth,
    startOfWeek,
    startOfYear,
    today,
} from '@internationalized/date';
import { dateLocale } from '@/lib/time';

export type DateString = string;

export interface DateRangeStrings {
    start: DateString;
    end: DateString;
}

export function toDateValue(value: DateString | null | undefined): CalendarDate | undefined {
    if (!value) {
        return undefined;
    }

    try {
        return parseDate(value.slice(0, 10));
    } catch {
        return undefined;
    }
}

export function toDateString(value: DateValue | null | undefined): DateString | null {
    return value ? value.toString().slice(0, 10) : null;
}

export function formatDays(from: DateValue, to: DateValue): string {
    return new Intl.DateTimeFormat(dateLocale(), { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })
        .formatRange(from.toDate('UTC'), to.toDate('UTC'))
        .replaceAll(' ', ' ')
        .replace(/Sept\b/g, 'Sep');
}

export function todayValue(): CalendarDate {
    return today(getLocalTimeZone());
}

export type PresetName =
    | 'today'
    | 'yesterday'
    | 'thisWeek'
    | 'lastWeek'
    | 'last7Days'
    | 'thisMonth'
    | 'lastMonth'
    | 'last30Days'
    | 'last3Months'
    | 'last6Months'
    | 'yearToDate'
    | 'lastYear'
    | 'allTime';

export interface Preset {
    name: PresetName;
    label: string;
    range: () => DateRangeStrings;
}

const labels: Record<PresetName, string> = {
    today: 'Today',
    yesterday: 'Yesterday',
    thisWeek: 'This week',
    lastWeek: 'Last week',
    last7Days: 'Last 7 days',
    thisMonth: 'This month',
    lastMonth: 'Last month',
    last30Days: 'Last 30 days',
    last3Months: 'Last 3 months',
    last6Months: 'Last 6 months',
    yearToDate: 'Year to date',
    lastYear: 'Last year',
    allTime: 'All time',
};

function range(start: DateValue, end: DateValue): DateRangeStrings {
    return { start: start.toString(), end: end.toString() };
}

function compute(name: PresetName, locale: string): DateRangeStrings {
    const now = todayValue();

    switch (name) {
        case 'today':
            return range(now, now);
        case 'yesterday':
            return range(now.subtract({ days: 1 }), now.subtract({ days: 1 }));
        case 'thisWeek':
            return range(startOfWeek(now, locale), now);
        case 'lastWeek': {
            const start = startOfWeek(now, locale).subtract({ weeks: 1 });
            return range(start, start.add({ days: 6 }));
        }
        case 'last7Days':
            return range(now.subtract({ days: 6 }), now);
        case 'thisMonth':
            return range(startOfMonth(now), now);
        case 'lastMonth': {
            const start = startOfMonth(now).subtract({ months: 1 });
            return range(start, endOfMonth(start));
        }
        case 'last30Days':
            return range(now.subtract({ days: 29 }), now);
        case 'last3Months':
            return range(now.subtract({ months: 3 }), now);
        case 'last6Months':
            return range(now.subtract({ months: 6 }), now);
        case 'yearToDate':
            return range(startOfYear(now), now);
        case 'lastYear': {
            const start = startOfYear(now).subtract({ years: 1 });
            return range(start, start.add({ years: 1 }).subtract({ days: 1 }));
        }
        case 'allTime':
            return range(new CalendarDate(2000, 1, 1), now);
    }
}

export function presets(names: string, locale: string): Preset[] {
    return names
        .split(/\s+/)
        .filter((name): name is PresetName => name in labels)
        .map((name) => ({ name, label: labels[name], range: () => compute(name, locale) }));
}

export const monthNames = Array.from({ length: 12 }, (_, index) =>
    new Date(2000, index, 1).toLocaleDateString('en', { month: 'long' }),
);
