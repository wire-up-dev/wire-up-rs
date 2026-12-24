export type SaveMode = 'changes' | 'publish' | 'schedule' | 'save';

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
