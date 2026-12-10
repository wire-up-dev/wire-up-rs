import { ref } from 'vue';

import { getJson } from '@/lib/http';

import type { MonthView } from './types';

export function useMonth(url: string, extra: () => Record<string, string>) {
    const view = ref<MonthView | null>(null);
    const loading = ref(false);
    const failed = ref(false);
    let ticket = 0;

    async function load(month: string | null, timezone: string): Promise<void> {
        const current = ++ticket;
        const query = new URLSearchParams({ ...extra(), timezone });
        if (month) {
            query.set('month', month);
        }
        loading.value = true;
        failed.value = false;

        try {
            const result = await getJson<MonthView>(`${url}?${query.toString()}`);
            if (current === ticket) {
                view.value = result;
            }
        } catch {
            if (current === ticket) {
                failed.value = true;
            }
        } finally {
            if (current === ticket) {
                loading.value = false;
            }
        }
    }

    return { view, loading, failed, load };
}

export function shiftMonth(month: string, step: number): string {
    const [year, number] = month.split('-').map(Number);
    const date = new Date(Date.UTC(year ?? 1970, (number ?? 1) - 1 + step, 1));

    return `${date.getUTCFullYear()}-${String(date.getUTCMonth() + 1).padStart(2, '0')}`;
}
