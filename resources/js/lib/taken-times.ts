import { computed, ref, watch } from 'vue';
import type { ComputedRef } from 'vue';
import { getJson } from '@/lib/http';

interface Choice {
    day: string | null;
    time: string;
    service?: string | number;
    minutes?: string | number;
    booking?: number;
}

export function useTakenTimes(choice: () => Choice): {
    times: ComputedRef<string[]>;
    clash: ComputedRef<string | undefined>;
} {
    const found = ref<{ query: string; times: string[] }>({ query: '', times: [] });

    const query = computed(() => {
        const { day, service, minutes, booking } = choice();
        if (!day || (!booking && !service)) {
            return '';
        }

        const wanted = Object.entries({ day, service, minutes, booking }).filter(([, value]) => value);

        return new URLSearchParams(wanted.map(([key, value]) => [key, String(value)])).toString();
    });

    async function load(wanted: string): Promise<void> {
        const { times } = await getJson<{ times: string[] }>(`/admin/bookings/taken?${wanted}`).catch(() => ({
            times: [],
        }));

        if (wanted === query.value) {
            found.value = { query: wanted, times };
        }
    }

    let timer: ReturnType<typeof setTimeout> | undefined;
    watch(query, (wanted) => {
        clearTimeout(timer);
        if (wanted) {
            timer = setTimeout(() => void load(wanted), 150);
        }
    });

    const times = computed(() => (found.value.query === query.value ? found.value.times : []));
    const clash = computed(() =>
        times.value.includes(choice().time) ? 'That time is taken. Pick another one.' : undefined,
    );

    return { times, clash };
}
