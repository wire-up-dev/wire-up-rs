import { computed, ref, watch } from 'vue';

export function useSelection(ids: () => number[]) {
    const selected = ref<number[]>([]);

    const all = computed<boolean>({
        get: () => ids().length > 0 && ids().every((id) => selected.value.includes(id)),
        set: (value) => {
            selected.value = value ? [...ids()] : [];
        },
    });
    const some = computed(() => selected.value.length > 0 && !all.value);

    function clear(): void {
        selected.value = [];
    }

    function toggleRow(event: MouseEvent, id: number): void {
        if ((event.target as HTMLElement).closest('a, button, input, label, [role=menu], [role=checkbox]')) {
            return;
        }

        selected.value = selected.value.includes(id)
            ? selected.value.filter((value) => value !== id)
            : [...selected.value, id];
    }

    watch(() => ids().join(','), clear);

    return { selected, all, some, clear, toggleRow };
}
