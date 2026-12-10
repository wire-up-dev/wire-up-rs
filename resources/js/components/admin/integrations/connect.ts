import { router } from '@inertiajs/vue3';
import type { InertiaForm } from '@inertiajs/vue3';
import { ref } from 'vue';

export function useIntegration<T extends Record<string, unknown>>(
    key: string,
    form: InertiaForm<T>,
    blanks: (keyof T)[],
) {
    const open = ref(false);
    const testing = ref(false);
    const url = `/admin/settings/integrations/${key}`;

    function clearSecrets(): void {
        for (const field of blanks) {
            (form as Record<keyof T, unknown>)[field] = '';
        }
    }

    function save(): void {
        form.put(url, {
            preserveScroll: true,
            onSuccess: () => {
                clearSecrets();
                open.value = false;
            },
        });
    }

    function test(): void {
        testing.value = true;
        form.post(`${url}/test`, {
            preserveScroll: true,
            preserveState: true,
            onFinish: () => {
                testing.value = false;
            },
        });
    }

    function disconnect(): void {
        router.delete(url, {
            preserveScroll: true,
            onSuccess: () => {
                clearSecrets();
                open.value = false;
            },
        });
    }

    return { open, testing, save, test, disconnect };
}
