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

export function errorSummary(errors: Record<string, string>): string {
    const messages = [...new Set(Object.values(errors))];
    const more = messages.length - 1;

    return more > 0 ? `${messages[0]} ${more} more to fix.` : (messages[0] ?? 'This couldn’t be saved. Try again.');
}
