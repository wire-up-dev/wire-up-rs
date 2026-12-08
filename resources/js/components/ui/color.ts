export type Swatch = { value: string; label: string };

export const defaultSwatches: Swatch[] = [
    { value: '#ef4444', label: 'Red' },
    { value: '#f97316', label: 'Orange' },
    { value: '#f59e0b', label: 'Amber' },
    { value: '#eab308', label: 'Yellow' },
    { value: '#22c55e', label: 'Green' },
    { value: '#14b8a6', label: 'Teal' },
    { value: '#0ea5e9', label: 'Sky' },
    { value: '#6366f1', label: 'Indigo' },
    { value: '#a855f7', label: 'Purple' },
    { value: '#ec4899', label: 'Pink' },
    { value: '#f43f5e', label: 'Rose' },
    { value: '#fb923c', label: 'Orange light' },
    { value: '#fbbf24', label: 'Amber light' },
    { value: '#a3e635', label: 'Lime' },
    { value: '#34d399', label: 'Emerald' },
    { value: '#22d3ee', label: 'Cyan' },
    { value: '#818cf8', label: 'Indigo light' },
    { value: '#c084fc', label: 'Violet light' },
    { value: '#f472b6', label: 'Pink light' },
    { value: '#fda4af', label: 'Rose light' },
    { value: '#78716c', label: 'Stone' },
    { value: '#64748b', label: 'Slate' },
    { value: '#000000', label: 'Black' },
    { value: '#ffffff', label: 'White' },
];

export function normalizeHex(input: string): string | null {
    const raw = input.trim().replace(/^#/, '').toLowerCase();

    if (/^[0-9a-f]{3}$/.test(raw)) {
        return `#${raw
            .split('')
            .map((char) => char + char)
            .join('')}`;
    }

    return /^[0-9a-f]{6}$/.test(raw) ? `#${raw}` : null;
}

export function toSwatches(input: Array<string | Swatch>): Swatch[] {
    return input.map((swatch) => (typeof swatch === 'string' ? { value: swatch, label: swatch } : swatch));
}
