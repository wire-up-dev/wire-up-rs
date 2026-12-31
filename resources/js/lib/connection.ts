import { router } from '@inertiajs/vue3';
import type { PendingVisit } from '@inertiajs/core';
import { ref } from 'vue';
import { whenUnanswered } from './http';
import { clearFailures, dismissToast, toast } from './toast';

const SIGNED_OUT = [401, 419];
const UNREACHABLE = [502, 503, 504];
const CHECK_MS = 5_000;

const REFUSED: Record<number, string> = {
    403: 'Your role doesn’t allow this.',
    404: 'This was deleted or moved in the meantime.',
    413: 'This is too large to send.',
    429: 'Too many tries. Wait a minute and try again.',
};

export const signedOut = ref(false);

let shown: number | null = null;
let unsaved = false;
let timer: ReturnType<typeof setTimeout> | undefined;

async function reachable(): Promise<boolean> {
    if (!navigator.onLine) {
        return false;
    }

    try {
        const { status } = await fetch('/up', {
            method: 'HEAD',
            cache: 'no-store',
            signal: AbortSignal.timeout(CHECK_MS),
        });

        return !UNREACHABLE.includes(status);
    } catch {
        return false;
    }
}

function lost(): void {
    if (shown !== null) {
        dismissToast(shown);
    }

    shown = toast({
        heading: unsaved ? 'This didn’t go through' : 'Connection lost',
        text: unsaved ? 'The connection is lost. Try again when it’s back.' : 'Changes can’t be saved until it’s back.',
        variant: unsaved ? 'danger' : 'warning',
        duration: 0,
    });
    clearTimeout(timer);
    timer = setTimeout(() => void check(), CHECK_MS);
}

async function check(): Promise<void> {
    clearTimeout(timer);

    if (!(await reachable())) {
        if (shown === null) {
            lost();
        } else {
            clearTimeout(timer);
            timer = setTimeout(() => void check(), CHECK_MS);
        }

        return;
    }

    if (shown === null) {
        return;
    }

    dismissToast(shown);
    toast({
        text: unsaved ? 'The connection is back. You can try again now.' : 'The connection is back.',
        variant: 'success',
    });
    shown = null;
    unsaved = false;
}

async function failed(): Promise<void> {
    if (await reachable()) {
        toast({ heading: 'This didn’t go through', text: 'Try again in a moment.', variant: 'danger' });

        return;
    }

    unsaved = true;
    lost();
}

function suspectConnection(): void {
    if (shown === null) {
        void check();
    }
}

export function watchConnection(): () => void {
    const running = new Map<string, PendingVisit>();
    const byHand = () =>
        [...running.values()].find((visit) => !visit.prefetch && (visit.method !== 'get' || !visit.async));

    const stops = [
        router.on('start', ({ detail: { visit } }) => {
            running.set(visit.id, visit);

            if (visit.method !== 'get') {
                clearFailures();
            }
        }),
        router.on('finish', ({ detail: { visit } }) => void running.delete(visit.id)),
        router.on('networkError', (event) => {
            event.preventDefault();

            if (byHand()) {
                void failed();
            } else {
                suspectConnection();
            }
        }),
        router.on('httpException', (event) => {
            const { status } = event.detail.response;
            const visit = byHand();

            if (![...SIGNED_OUT, ...UNREACHABLE].includes(status)) {
                if (visit && visit.method !== 'get') {
                    event.preventDefault();
                    toast({
                        heading: 'This didn’t go through',
                        text: REFUSED[status] ?? 'Something went wrong on the site. Try again in a moment.',
                        variant: 'danger',
                    });
                }

                return;
            }

            event.preventDefault();

            if (UNREACHABLE.includes(status)) {
                if (visit) {
                    void failed();
                } else {
                    suspectConnection();
                }
            } else if (!visit) {
                return;
            } else if (visit.method === 'get') {
                window.location.assign(visit.url.href);
            } else {
                signedOut.value = true;
            }
        }),
    ];

    whenUnanswered(suspectConnection);

    const changed = () => void check();
    window.addEventListener('offline', changed);
    window.addEventListener('online', changed);

    if (!navigator.onLine) {
        changed();
    }

    return () => {
        stops.forEach((stop) => stop());
        window.removeEventListener('offline', changed);
        window.removeEventListener('online', changed);
        clearTimeout(timer);
    };
}
