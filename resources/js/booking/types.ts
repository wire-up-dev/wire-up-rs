export type Labels = Record<string, string>;

export interface BookingTime {
    value: string;
    label: string;
}

export interface BookingDay {
    date: string;
    label: string;
    times: BookingTime[];
}

export interface MonthView {
    month: string;
    label: string;
    can_go_back: boolean;
    can_go_forward: boolean;
    timezone: string;
    days: BookingDay[];
}

export interface BookingService {
    id: number;
    title: string;
    duration: string;
    price: string;
    charges: boolean;
    charge_price: string;
    excerpt: string;
    location: string;
}

export interface BookProps {
    slots_url: string;
    book_url: string;
    services: BookingService[];
    phone: 'off' | 'optional' | 'required';
    submit: string;
    pay: string;
    success: string;
    started: string;
    turnstile: string | null;
    name: string;
    email: string;
    site_timezone: string;
    labels: Labels;
}

export interface MoveProps {
    slots_url: string;
    move_url: string;
    timezone: string;
    site_timezone: string;
    labels: Labels;
}

export const pillClass =
    'w-full cursor-pointer rounded-(--wire-btn-radius) px-4 py-3 text-center font-medium transition';
export const selectedClass = 'bg-(--wire-primary-bg) text-(--wire-primary-text)';
export const idleClass = 'bg-(--wire-card-bg) text-(--wire-card-text) hover:opacity-80';
export const errorClass =
    'inline-block rounded-(--wire-radius) bg-red-100 px-2 py-0.5 text-sm font-medium text-red-700';
export const primaryClass =
    'wire-btn inline-flex cursor-pointer items-center justify-center rounded-(--wire-btn-radius) bg-(--wire-primary-bg) px-6 py-3 text-base font-medium text-(--wire-primary-text) transition [--wire-btn-border:var(--wire-primary-border)] hover:opacity-90 disabled:opacity-50';
export const secondaryClass =
    'wire-btn inline-flex cursor-pointer items-center justify-center rounded-(--wire-btn-radius) bg-(--wire-secondary-bg) px-6 py-3 text-base font-medium text-(--wire-secondary-text) transition [--wire-btn-border:var(--wire-secondary-border)] hover:opacity-90';

export function browserTimezone(fallback: string): string {
    try {
        return Intl.DateTimeFormat().resolvedOptions().timeZone || fallback;
    } catch {
        return fallback;
    }
}
