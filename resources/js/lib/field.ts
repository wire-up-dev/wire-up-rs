import { computed, inject, provide, useId, type InjectionKey } from 'vue';

interface FieldContext {
    id: string;
    error: () => string | undefined;
}

const fieldKey: InjectionKey<FieldContext> = Symbol('field');

export function provideField(error: () => string | undefined) {
    const id = useId();
    provide(fieldKey, { id, error });

    return { id, labelId: `${id}-label`, errorId: `${id}-error` };
}

export function useField(error: () => string | undefined) {
    const ownId = useId();
    const outer = inject(fieldKey, null);
    const id = outer?.id ?? ownId;
    const errorId = `${id}-error`;
    const invalid = computed(() => Boolean(error() || outer?.error()));

    return {
        id,
        labelId: `${id}-label`,
        errorId,
        invalid,
        describedBy: computed(() => (invalid.value ? errorId : undefined)),
    };
}

const controls = 'input:not([type="hidden"]), textarea, select, [contenteditable="true"], button';

export function focusFirstError(): void {
    const mark = document.querySelector<HTMLElement>('main [data-field-error]');

    if (!mark) {
        return;
    }

    const field = mark.closest<HTMLElement>('[data-field]') ?? mark;
    field.scrollIntoView({ block: 'center' });
    (field.querySelector<HTMLElement>('[aria-invalid="true"]') ?? field.querySelector<HTMLElement>(controls))?.focus({
        preventScroll: true,
    });
}
