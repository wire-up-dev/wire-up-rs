import { onBeforeUnmount, onMounted } from 'vue';

const checks = new Set<() => boolean>();

export const UNSAVED_CHANGES = 'You have unsaved changes. Leave anyway?';

export function hasUnsavedChanges(): boolean {
    return [...checks].some((check) => check());
}

export function warnWhenDirty(isDirty: () => boolean): void {
    onMounted(() => checks.add(isDirty));
    onBeforeUnmount(() => checks.delete(isDirty));
}
