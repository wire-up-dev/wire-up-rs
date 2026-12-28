import { showDay } from '@/lib/time';

export type ChartPoint = { x: number; y: number };

export function niceMax(max: number): number {
    if (max <= 4) {
        return 4;
    }

    const magnitude = 10 ** Math.floor(Math.log10(max));
    const scaled = max / magnitude;
    const step = scaled <= 1 ? 1 : scaled <= 2 ? 2 : scaled <= 5 ? 5 : 10;

    return step * magnitude;
}

export function linePath(points: ChartPoint[], curve: 'smooth' | 'linear'): string {
    if (points.length === 0) {
        return '';
    }

    if (points.length === 1 || curve === 'linear') {
        return points.map((point, index) => `${index === 0 ? 'M' : 'L'}${point.x},${point.y}`).join(' ');
    }

    const slopes = points
        .slice(1)
        .map((point, index) => (point.y - points[index]!.y) / (point.x - points[index]!.x || 1));
    const tangents = points.map((_, index) => {
        const before = slopes[index - 1];
        const after = slopes[index];

        if (before === undefined || after === undefined) {
            return before ?? after ?? 0;
        }

        return before * after <= 0 ? 0 : (2 * before * after) / (before + after);
    });

    let path = `M${points[0]!.x},${points[0]!.y}`;

    for (let index = 0; index < points.length - 1; index++) {
        const current = points[index]!;
        const next = points[index + 1]!;
        const third = (next.x - current.x) / 3;

        path += ` C${current.x + third},${current.y + tangents[index]! * third} ${next.x - third},${next.y - tangents[index + 1]! * third} ${next.x},${next.y}`;
    }

    return path;
}

export function areaPath(points: ChartPoint[], baseline: number, curve: 'smooth' | 'linear'): string {
    if (points.length === 0) {
        return '';
    }

    const last = points[points.length - 1]!;
    const first = points[0]!;

    return `${linePath(points, curve)} L${last.x},${baseline} L${first.x},${baseline} Z`;
}

export function tickIndexes(count: number, wanted: number): number[] {
    if (count <= wanted) {
        return Array.from({ length: count }, (_, index) => index);
    }

    const step = (count - 1) / (wanted - 1);

    return Array.from({ length: wanted }, (_, index) => Math.round(index * step));
}

export function formatDateLike(value: unknown, options: Intl.DateTimeFormatOptions): string {
    if (typeof value === 'string' && /^\d{4}-\d{2}-\d{2}/.test(value)) {
        return showDay(new Date(`${value.slice(0, 10)}T00:00:00`), options);
    }

    return String(value);
}
