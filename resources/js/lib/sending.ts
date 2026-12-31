import type { VisitOptions } from '@inertiajs/core';
import { ref } from 'vue';

export function useSending<Action extends string>() {
    const sending = ref<Action | null>(null);

    function during(action: Action, options: VisitOptions = {}): VisitOptions {
        sending.value = action;

        return {
            preserveScroll: true,
            ...options,
            onFinish: (visit) => {
                sending.value = null;
                options.onFinish?.(visit);
            },
        };
    }

    return { sending, during };
}
