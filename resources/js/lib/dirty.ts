import { onBeforeUnmount, onMounted } from 'vue';

type Check = { isDirty: () => boolean; message: () => string };

const checks = new Set<Check>();

export const UNSAVED_CHANGES = 'You have unsaved changes. Leave anyway?';

export function hasUnsavedChanges(): boolean {
    return [...checks].some((check) => check.isDirty());
}

export function unsavedChangesMessage(): string {
    return [...checks].find((check) => check.isDirty())?.message() ?? UNSAVED_CHANGES;
}

export function warnWhenDirty(isDirty: () => boolean, message = () => UNSAVED_CHANGES): void {
    const check = { isDirty, message };

    onMounted(() => checks.add(check));
    onBeforeUnmount(() => checks.delete(check));
}
