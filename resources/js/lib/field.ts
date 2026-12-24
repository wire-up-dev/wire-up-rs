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
        outerLabel: outer !== null,
    };
}

export const fields = 'input:not([type="hidden"]), textarea, select, [role="combobox"], [contenteditable="true"]';

const controls = 'input:not([type="hidden"]), textarea, select, [contenteditable="true"], button';

function around(mark: HTMLElement): HTMLElement {
    let field = mark.closest<HTMLElement>('[data-field]') ?? mark;

    while (!field.querySelector(controls) && field.parentElement && !field.matches('main, form, [role="dialog"]')) {
        field = field.parentElement;
    }

    return field;
}

export function focusFirstError(): void {
    const dialog = [...document.querySelectorAll<HTMLElement>('[role="dialog"]')].at(-1);
    const mark = (dialog ?? document.querySelector('main'))?.querySelector<HTMLElement>('[data-field-error]');

    if (!mark) {
        return;
    }

    const field = around(mark);
    field.scrollIntoView({ block: dialog ? 'nearest' : 'center' });
    (field.querySelector<HTMLElement>('[aria-invalid="true"]') ?? field.querySelector<HTMLElement>(controls))?.focus({
        preventScroll: true,
    });
}
