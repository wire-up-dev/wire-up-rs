import { router, usePage } from '@inertiajs/vue3';
import type { InertiaForm } from '@inertiajs/vue3';
import { computed, nextTick, onMounted, ref, type ComputedRef, type Ref } from 'vue';

export function useLinkedDialog(key: string, open: Ref<boolean>): void {
    onMounted(async () => {
        const { pathname, search } = window.location;
        if (new URLSearchParams(search).get('connect') !== key) {
            return;
        }

        router.replace({ url: pathname, preserveScroll: true, preserveState: true });
        await nextTick();
        document.querySelector<HTMLElement>(`#integration-${key} button`)?.focus();
        open.value = true;
    });
}

export function useUnreadable(key: string): ComputedRef<boolean> {
    const page = usePage<{ unreadable?: string[] }>();

    return computed(() => page.props.unreadable?.includes(key) ?? false);
}

export function useIntegration<T extends Record<string, unknown>>(
    key: string,
    form: InertiaForm<T>,
    blanks: (keyof T)[],
) {
    const open = ref(false);
    const testing = ref(false);
    const unreadable = useUnreadable(key);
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

    return { open, testing, unreadable, save, test, disconnect };
}
