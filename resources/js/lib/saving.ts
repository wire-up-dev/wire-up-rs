import { watch } from 'vue';
import { clearFailures } from './toast';

export type SaveMode = 'changes' | 'publish' | 'schedule' | 'save';

export interface StatusLabel {
    value: string;
    label: string;
    color: string;
}

export const ENDED: StatusLabel = { value: 'ended', label: 'Ended', color: 'zinc' };

export const statusColors: Record<string, string> = {
    green: 'text-green-600 dark:text-green-400',
    orange: 'text-orange-600 dark:text-orange-400',
    red: 'text-red-600 dark:text-red-400',
    zinc: 'text-zinc-500 dark:text-zinc-400',
};

export function savedStatus(statuses: StatusLabel[], value: string, live: boolean): StatusLabel | undefined {
    return value === 'published' && !live ? ENDED : statuses.find((option) => option.value === value);
}

export function saveMode(options: {
    hasStatus: boolean;
    live: boolean;
    status: string;
    savedStatus: string;
}): SaveMode {
    if (!options.hasStatus) {
        return 'save';
    }

    if (options.live) {
        return options.status === 'published' ? 'changes' : 'save';
    }

    if (options.status === 'draft' || options.status === 'published') {
        return 'publish';
    }

    return options.status === 'scheduled' && options.savedStatus !== 'scheduled' ? 'schedule' : 'save';
}

export function showStatus(): void {
    const section = document.querySelector<HTMLElement>('[data-status-section]');
    const heading = section?.querySelector('button');

    if (heading?.getAttribute('aria-expanded') === 'false') {
        heading.click();
    }

    section?.scrollIntoView({ block: 'start' });
    heading?.focus({ preventScroll: true });
}

export function errorSummary(errors: Record<string, string>): string {
    const messages = [...new Set(Object.values(errors))];
    const more = messages.length - 1;

    return more > 0 ? `${messages[0]} ${more} more to fix.` : (messages[0] ?? 'This couldn’t be saved. Try again.');
}

interface FormErrors {
    errors: Partial<Record<string, string>>;
    clearErrors: (...fields: never[]) => unknown;
}

function valueAt(values: unknown, path: string): unknown {
    return path
        .split('.')
        .reduce<unknown>((value, key) => (value as Record<string, unknown> | null | undefined)?.[key], values);
}

export function clearErrorsOnChange(form: FormErrors, values: () => object): void {
    watch(
        () => {
            const failed = Object.keys(form.errors);
            const current = failed.length > 0 ? values() : {};

            return new Map(failed.map((key) => [key, JSON.stringify(valueAt(current, key))]));
        },
        (now, before) => {
            const changed = [...now.keys()].filter((key) => before.has(key) && before.get(key) !== now.get(key));

            if (changed.length > 0) {
                form.clearErrors(...(changed as never[]));

                if (changed.length === now.size) {
                    clearFailures();
                }
            }
        },
    );
}
