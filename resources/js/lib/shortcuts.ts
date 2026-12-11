import { router } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted, type Ref } from 'vue';
import type { AdminShell } from './admin';
import { openMediaGallery } from './media';
import { modal } from './modals';

export interface Shortcut {
    keys: string[];
    label: string;
    run: () => void;
}

const DESTINATIONS: [string, string, string][] = [
    ['d', '/admin', 'Go to the dashboard'],
    ['a', '/admin/analytics', 'Go to Analytics'],
    ['i', '/admin/inbox', 'Go to the inbox'],
    ['p', '/admin/pages', 'Go to Pages'],
    ['u', '/admin/users', 'Go to Users'],
    ['c', '/admin/categories', 'Go to Categories'],
    ['r', '/admin/redirects', 'Go to Redirects'],
];

function typing(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) {
        return false;
    }

    return target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
}

export function useShortcuts(admin: Ref<AdminShell | null | undefined>) {
    const shortcuts = computed<Shortcut[]>(() => {
        const hrefs = new Set((admin.value?.items ?? []).map((item) => item.href));
        const list: Shortcut[] = DESTINATIONS.filter(([, href]) => hrefs.has(href)).map(([key, href, label]) => ({
            keys: ['g', key],
            label,
            run: () => router.visit(href),
        }));

        const settings = admin.value?.settings[0];
        if (settings) {
            list.push({ keys: ['g', 's'], label: 'Go to Settings', run: () => router.visit(settings.href) });
        }

        return [
            ...list,
            { keys: ['g', 'm'], label: 'Open the media library', run: openMediaGallery },
            { keys: ['/'], label: 'Search', run: () => modal('admin-search').show() },
            {
                keys: ['n'],
                label: 'Add new on this page',
                run: () => {
                    if (document.querySelector('[data-modal-trigger="add-new"]')) {
                        modal('add-new').show();
                    }
                },
            },
            { keys: ['?'], label: 'Show keyboard shortcuts', run: () => modal('shortcuts').show() },
        ];
    });

    let pending: string | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;

    function onKeydown(event: KeyboardEvent) {
        if (
            event.metaKey ||
            event.ctrlKey ||
            event.altKey ||
            typing(event.target) ||
            document.querySelector('[role="dialog"]')
        ) {
            return;
        }

        const keys = pending ? [pending, event.key] : [event.key];
        const match = shortcuts.value.find((shortcut) => shortcut.keys.join(' ') === keys.join(' '));
        clearTimeout(timer);
        pending = null;

        if (match) {
            event.preventDefault();
            match.run();
        } else if (keys.length === 1 && shortcuts.value.some((shortcut) => shortcut.keys[0] === event.key)) {
            pending = event.key;
            timer = setTimeout(() => (pending = null), 1000);
        }
    }

    onMounted(() => window.addEventListener('keydown', onKeydown));
    onBeforeUnmount(() => {
        window.removeEventListener('keydown', onKeydown);
        clearTimeout(timer);
    });

    return shortcuts;
}
