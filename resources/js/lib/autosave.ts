import { usePage } from '@inertiajs/vue3';
import { onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue';
import { RequestFailed, sendJson } from './http';

export interface KeptChanges {
    saved_at: string;
    shown: boolean;
}

export type AutosaveStatus = 'idle' | 'kept' | 'failed' | 'signed-out' | 'off';

const PAUSE_MS = 3_000;
const LONGEST_WAIT_MS = 30_000;
const RETRY_MS = 30_000;
const KEEPALIVE_BYTES = 60_000;

export const AUTOSAVED =
    'Your changes are autosaved, but not saved yet. They’ll be here when you come back. Leave anyway?';

export function useKeptChanges(sent: () => KeptChanges | null): Ref<KeptChanges | null> {
    const page = usePage();
    const kept = ref(sent());

    watch(sent, (next) => {
        if (Object.keys(page.props.errors ?? {}).length === 0) {
            kept.value = next;
        }
    });

    return kept;
}

export function useAutosave(options: {
    url: () => string;
    body: () => Record<string, unknown>;
    dirty: () => boolean;
    blocked: () => boolean;
    onChanged: (by: string) => void;
}) {
    const status = ref<AutosaveStatus>('idle');
    let timer: ReturnType<typeof setTimeout> | undefined;
    let waitingSince: number | null = null;
    let sending: Promise<void> | null = null;
    let gone = false;

    const content = () => JSON.stringify({ ...options.body(), version: undefined, locale: undefined });

    function schedule(delay?: number): void {
        if (gone || options.blocked()) {
            return;
        }

        waitingSince ??= Date.now();
        clearTimeout(timer);
        timer = setTimeout(
            () => void keep(),
            delay ?? Math.max(0, Math.min(PAUSE_MS, waitingSince + LONGEST_WAIT_MS - Date.now())),
        );
    }

    function track(): void {
        if (options.dirty() || status.value !== 'idle') {
            schedule();
        }
    }

    async function send(leaving: boolean): Promise<void> {
        const body = options.body();
        const small = new Blob([JSON.stringify(body)]).size < KEEPALIVE_BYTES;

        try {
            const answer = await sendJson<{ kept?: boolean; changed?: string | null }>(
                'PUT',
                options.url(),
                body,
                leaving && small,
            );

            if (answer.kept === undefined) {
                status.value = 'signed-out';
                schedule(RETRY_MS);

                return;
            }

            status.value = answer.kept ? 'kept' : 'idle';

            if (answer.changed) {
                options.onChanged(answer.changed);
            }
        } catch (error) {
            const signedOut = error instanceof RequestFailed && [401, 419].includes(error.status);

            status.value = signedOut ? 'signed-out' : 'failed';
            schedule(RETRY_MS);
        }
    }

    async function keep(leaving = false): Promise<void> {
        if (sending) {
            await sending;
        }

        if (waitingSince === null || options.blocked()) {
            return;
        }

        clearTimeout(timer);
        waitingSince = null;
        sending = send(leaving).finally(() => (sending = null));
        await sending;
    }

    async function settle(): Promise<void> {
        clearTimeout(timer);
        waitingSince = null;
        await sending;
        clearTimeout(timer);
        waitingSince = null;
    }

    function reset(): void {
        status.value = 'idle';
    }

    const leave = () => void keep(true);
    const hide = () => document.visibilityState === 'hidden' && leave();

    watch(content, track);

    onMounted(() => {
        document.addEventListener('visibilitychange', hide);
        window.addEventListener('pagehide', leave);

        const url = new URL(window.location.href);

        if (url.searchParams.has('kept')) {
            url.searchParams.delete('kept');
            window.history.replaceState(window.history.state, '', url);
        }
    });

    onBeforeUnmount(() => {
        document.removeEventListener('visibilitychange', hide);
        window.removeEventListener('pagehide', leave);
        gone = true;
        leave();
    });

    return { status, track, flush: () => keep(), settle, reset };
}
