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

export function commandKey(key: string): string {
    return /Mac|iPhone|iPad/.test(navigator.platform) ? `⌘${key}` : `Ctrl ${key}`;
}

const DESTINATIONS: [string, string, string][] = [
    ['d', '/admin', 'Go to the dashboard'],
    ['a', '/admin/analytics', 'Go to Analytics'],
    ['i', '/admin/inbox', 'Go to the inbox'],
    ['o', '/admin/orders', 'Go to Orders'],
    ['b', '/admin/bookings', 'Go to Bookings'],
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

function save(): void {
    const button = document.querySelector<HTMLButtonElement>('main [data-save]:not(:disabled, [aria-disabled])');
    const active = document.activeElement;

    if (active instanceof HTMLInputElement) {
        active.blur();
        active.focus();
    }

    button?.click();
}

export function useShortcuts(admin: Ref<AdminShell | null | undefined>) {
    const singleKeys = computed(() => admin.value?.user.single_key_shortcuts ?? true);
    const search = () => modal('admin-search').show();
    const shortcuts = computed<Shortcut[]>(() => {
        const always: Shortcut[] = [
            { keys: [commandKey('S')], label: 'Save', run: save },
            { keys: [commandKey('K')], label: 'Search', run: search },
        ];

        if (!singleKeys.value) {
            return always;
        }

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

        (admin.value?.items ?? [])
            .filter((item) => item.href?.startsWith('/admin/records/'))
            .slice(0, 9)
            .forEach((item, index) =>
                list.push({
                    keys: ['g', String(index + 1)],
                    label: `Go to ${item.label}`,
                    run: () => router.visit(item.href!),
                }),
            );

        return [
            ...always,
            { keys: ['/'], label: 'Search', run: search },
            ...list,
            { keys: ['g', 'm'], label: 'Open the media library', run: openMediaGallery },
            {
                keys: ['n'],
                label: 'Add new on this page',
                run: () =>
                    document
                        .querySelector<HTMLElement>('main [data-modal-trigger="add-new"], main [data-add-new]')
                        ?.click(),
            },
            { keys: ['?'], label: 'Show keyboard shortcuts', run: () => modal('shortcuts').show() },
        ];
    });

    let pending: string | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;

    function onKeydown(event: KeyboardEvent) {
        if ((event.metaKey || event.ctrlKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 's') {
            event.preventDefault();

            if (!event.repeat && !document.querySelector('[role="dialog"]')) {
                save();
            }

            return;
        }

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
