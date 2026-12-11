import { router } from '@inertiajs/vue3';
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { postJson } from './http';

export interface Editor {
    id: number;
    name: string;
    photo_url: string | null;
}

const BEAT_MS = 20_000;
const EDIT_SCREEN = /^\/admin\/(?:[\w-]+\/)+\d+(?:\/[\w-]+)*$/;

export const editors = ref<Editor[]>([]);

export function usePresence() {
    let path: string | null = null;
    let timer: ReturnType<typeof setInterval> | undefined;

    async function beat(leave = false) {
        if (!path) {
            return;
        }

        const current = path;
        try {
            const response = await postJson<{ editors: Editor[] }>('/admin/presence', { path: current, leave }, leave);
            if (!leave && current === path) {
                editors.value = response.editors;
            }
        } catch {
            editors.value = [];
        }
    }

    function follow() {
        const next = EDIT_SCREEN.test(location.pathname) ? location.pathname : null;
        if (next === path) {
            return;
        }

        void beat(true);
        clearInterval(timer);
        editors.value = [];
        path = next;

        if (path) {
            void beat();
            timer = setInterval(() => document.visibilityState === 'visible' && void beat(), BEAT_MS);
        }
    }

    const leave = () => void beat(true);
    let stopListening: (() => void) | undefined;

    onMounted(() => {
        follow();
        stopListening = router.on('navigate', follow);
        window.addEventListener('pagehide', leave);
    });

    onBeforeUnmount(() => {
        stopListening?.();
        window.removeEventListener('pagehide', leave);
        clearInterval(timer);
        leave();
    });
}
